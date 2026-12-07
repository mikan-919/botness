//! daemon.sock との通信を別スレッドの tokio ランタイムで行い、GPUI 側とはチャネルでつなぐ。
//! 切断されたら 2 秒ごとに再接続し、接続のたびに Subscribe し直す。

use botness_client::{Client, Endpoint};
use botness_protocol::{DaemonToTui, TuiToDaemon};
use futures::channel::mpsc as fmpsc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

pub enum Incoming {
    /// 接続の経路（"relay, E2EE" など）
    Connected(String),
    Disconnected(String),
    /// 画面の下の行に出す知らせ
    Notice(String),
    /// botnessd を置く WSL のディストリビューションを選んでもらう。選んだ名前は start に渡した distro_rx に返す
    ChooseDistro(Vec<crate::local::Distro>),
    Event(Box<DaemonToTui>),
}

/// pair_link があれば、接続の前にそのリンクでペアリングする（botness:// のリンクから起動されたとき）
pub fn start(pair_link: Option<String>, distro_rx: std::sync::mpsc::Receiver<String>) -> (mpsc::UnboundedSender<TuiToDaemon>, fmpsc::UnboundedReceiver<Incoming>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<TuiToDaemon>();
    let (ev_tx, ev_rx) = fmpsc::unbounded::<Incoming>();
    std::thread::Builder::new()
        .name("botness-bridge".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
            rt.block_on(async move {
                if let Some(link) = pair_link {
                    let msg = match botness_client::pairing::pair(&link, &botness_client::pairing::device_name()).await {
                        Ok(p) => crate::i18n::tf("paired with the daemon through {relay}", &[("relay", &p.relay)]),
                        Err(e) => crate::i18n::tf("pairing failed: {error}", &[("error", &format!("{e:#}"))]),
                    };
                    let _ = ev_tx.unbounded_send(Incoming::Notice(msg));
                }
                // Windows で接続先が無ければ、WSL に botnessd を置いて起動する（時間がかかるので画面の下に進み具合を出す）
                crate::local::ensure(
                    &|m| {
                        let _ = ev_tx.unbounded_send(Incoming::Notice(m));
                    },
                    &|list| {
                        let _ = ev_tx.unbounded_send(Incoming::ChooseDistro(list));
                        distro_rx.recv().ok()
                    },
                );
                loop {
                    // トークンは daemon の起動後に作られるので、接続のたびに解決し直す
                    let ep = Endpoint::from_env();
                    let conn = match &ep {
                        Ok(ep) => Client::connect(ep).await,
                        Err(e) => Err(anyhow::anyhow!("{e:#}")),
                    };
                    let reason = match conn {
                        Ok(c) => {
                            let route = match &ep {
                                Ok(Endpoint::Relay(_)) => crate::i18n::t("relay, E2EE"),
                                Ok(Endpoint::Tcp { .. }) => "TCP",
                                _ => crate::i18n::t("local"),
                            };
                            let _ = ev_tx.unbounded_send(Incoming::Connected(route.into()));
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
                                                if ev_tx.unbounded_send(Incoming::Event(Box::new(ev))).is_err() {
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
