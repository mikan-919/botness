//! daemon との通信を別スレッドの tokio ランタイムで行い、GPUI 側とはチャネルでつなぐ。
//! つなぐ先（環境）は画面から Control::Switch で受け取る。切断されたら 2 秒ごとに再接続し、接続のたびに Subscribe し直す。

use botness_client::envs::{At, Env};
use botness_client::pairing::Pairing;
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
    /// Control::Pair（と botness:// のリンク）のペアリングの結果
    Paired(Result<Pairing, String>),
    Event(Box<DaemonToTui>),
}

pub enum Control {
    /// つなぐ先を替える。None は環境変数 BOTNESS_DAEMON の接続先。前の daemon に送るはずだった要求は捨てる
    Switch(Option<Env>),
    /// ペアリングのリンクで、リレーの環境を作る。結果は Incoming::Paired
    Pair(String),
}

/// 次の Switch を待つ。Pair は別のタスクで始める。画面が閉じたら None
async fn next_switch(ctl_rx: &mut mpsc::UnboundedReceiver<Control>, pair: &impl Fn(String)) -> Option<Option<Env>> {
    loop {
        match ctl_rx.recv().await? {
            Control::Switch(e) => return Some(e),
            Control::Pair(link) => pair(link),
        }
    }
}

/// 最初の Control::Switch でつなぐ先が決まってからつなぐ。pair_link があれば、そのリンクでペアリングする（botness:// のリンクから起動されたとき）
pub fn start(
    pair_link: Option<String>,
    distro_rx: std::sync::mpsc::Receiver<String>,
) -> (mpsc::UnboundedSender<TuiToDaemon>, mpsc::UnboundedSender<Control>, fmpsc::UnboundedReceiver<Incoming>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<TuiToDaemon>();
    let (ctl_tx, mut ctl_rx) = mpsc::unbounded_channel::<Control>();
    let (ev_tx, ev_rx) = fmpsc::unbounded::<Incoming>();
    std::thread::Builder::new()
        .name("botness-bridge".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("tokio runtime");
            rt.block_on(async move {
                // ペアリングは数秒かかるので、つないでいる接続を止めずに別のタスクで行う
                let pair = |link: String| {
                    let ev_tx = ev_tx.clone();
                    tokio::spawn(async move {
                        let r = botness_client::pairing::handshake(&link, &botness_client::pairing::device_name()).await.map_err(|e| format!("{e:#}"));
                        let _ = ev_tx.unbounded_send(Incoming::Paired(r));
                    });
                };
                if let Some(link) = pair_link {
                    pair(link);
                }
                let Some(mut current) = next_switch(&mut ctl_rx, &pair).await else { return };
                let mut fresh = true;
                loop {
                    // Windows でこの PC か WSL のディストリビューションを選んだら、そこに botnessd を置いて起動する
                    // （時間がかかるので画面の下に進み具合を出す）
                    let wsl = match current.as_ref().map(|e| &e.at) {
                        Some(At::Local) => Some((None, botness_client::DEFAULT_TCP.to_string())),
                        Some(At::Wsl { distro, port }) => Some((Some(distro.clone()), format!("127.0.0.1:{port}"))),
                        _ => None,
                    };
                    if let Some((distro, addr)) = wsl.filter(|_| fresh) {
                        crate::local::ensure(
                            distro.as_deref(),
                            &addr,
                            &|m| {
                                let _ = ev_tx.unbounded_send(Incoming::Notice(m));
                            },
                            &|list| {
                                let _ = ev_tx.unbounded_send(Incoming::ChooseDistro(list));
                                distro_rx.recv().ok()
                            },
                        );
                    }
                    fresh = false;
                    // トークンは daemon の起動後に作られるので、接続のたびに解決し直す
                    let ep = match &current {
                        Some(e) => e.endpoint(),
                        None => Endpoint::from_env(),
                    };
                    let conn = match &ep {
                        Ok(ep) => Client::connect(ep).await,
                        Err(e) => Err(anyhow::anyhow!("{e:#}")),
                    };
                    // None は、つなぐ先を替えた
                    let reason: Option<String> = match conn {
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
                                        Ok(None) => break Some("daemon closed the connection".to_string()),
                                        Err(e) => break Some(e.to_string()),
                                    },
                                    cmd = cmd_rx.recv() => match cmd {
                                        Some(m) => {
                                            let line = serde_json::to_string(&m).unwrap() + "\n";
                                            if let Err(e) = w.write_all(line.as_bytes()).await {
                                                break Some(e.to_string());
                                            }
                                        }
                                        None => return,
                                    },
                                    sw = next_switch(&mut ctl_rx, &pair) => match sw {
                                        Some(e) => {
                                            current = e;
                                            break None;
                                        }
                                        None => return,
                                    },
                                }
                            }
                        }
                        Err(e) => Some(format!("{e:#}")),
                    };
                    if let Some(reason) = reason {
                        if ev_tx.unbounded_send(Incoming::Disconnected(reason)).is_err() {
                            return;
                        }
                        // 2 秒待ってつなぎ直す。待つ間につなぐ先を替えたら、すぐつなぐ
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                            sw = next_switch(&mut ctl_rx, &pair) => match sw {
                                Some(e) => current = e,
                                None => return,
                            },
                        }
                    }
                    // つなぐ先を替えた
                    fresh = true;
                    while cmd_rx.try_recv().is_ok() {}
                }
            });
        })
        .expect("spawn bridge thread");
    (cmd_tx, ctl_tx, ev_rx)
}
