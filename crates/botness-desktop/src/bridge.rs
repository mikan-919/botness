//! daemon.sock との通信を別スレッドの tokio ランタイムで行い、GPUI 側とはチャネルでつなぐ。
//! 切断されたら 2 秒ごとに再接続し、接続のたびに Subscribe し直す。

use botness_client::{Client, Endpoint};
use botness_protocol::{DaemonToTui, TuiToDaemon};
use futures::channel::mpsc as fmpsc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

pub enum Incoming {
    Connected,
    Disconnected(String),
    Event(DaemonToTui),
}

pub fn start() -> (mpsc::UnboundedSender<TuiToDaemon>, fmpsc::UnboundedReceiver<Incoming>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<TuiToDaemon>();
    let (ev_tx, ev_rx) = fmpsc::unbounded::<Incoming>();
    std::thread::Builder::new()
        .name("botness-bridge".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
            rt.block_on(async move {
                loop {
                    // トークンは daemon の起動後に作られるので、接続のたびに解決し直す
                    let ep = Endpoint::from_env();
                    let conn = match &ep {
                        Ok(ep) => Client::connect(ep).await,
                        Err(e) => Err(anyhow::anyhow!("{e:#}")),
                    };
                    let reason = match conn {
                        Ok(c) => {
                            let _ = ev_tx.unbounded_send(Incoming::Connected);
                            let (mut w, mut lines) = c.split();
                            let sub = serde_json::to_string(&TuiToDaemon::Subscribe { bot_id: None }).unwrap() + "\n";
                            if w.write_all(sub.as_bytes()).await.is_err() {
                                continue;
                            }
                            loop {
                                tokio::select! {
                                    line = lines.next_line() => match line {
                                        Ok(Some(l)) => {
                                            if let Ok(ev) = serde_json::from_str(&l) {
                                                if ev_tx.unbounded_send(Incoming::Event(ev)).is_err() {
                                                    return; // 画面側が終了した
                                                }
                                            }
                                        }
                                        Ok(None) => break "daemon closed the connection".to_string(),
                                        Err(e) => break e.to_string(),
                                    },
                                    cmd = cmd_rx.recv() => match cmd {
                                        Some(m) => {
                                            let line = serde_json::to_string(&m).unwrap() + "\n";
                                            if let Err(e) = w.write_all(line.as_bytes()).await {
                                                break e.to_string();
                                            }
                                        }
                                        None => return,
                                    },
                                }
                            }
                        }
                        Err(e) => format!("{e:#}"),
                    };
                    if ev_tx.unbounded_send(Incoming::Disconnected(reason)).is_err() {
                        return;
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            });
        })
        .expect("spawn bridge thread");
    (cmd_tx, ev_rx)
}
