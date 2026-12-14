//! Bot コンテナ内で待ち受け中の TCP ポート自動検知と localhost 自動転送。
//!
//! Docker 隔離されたコンテナ内で開発サーバー（`npm run dev`, `cargo run` など）が立ち上がったとき、
//! `/proc/net/tcp`・`/proc/net/tcp6` から `TCP_LISTEN (0A)` ポートを検出し、ホスト側の `127.0.0.1` に軽量プロキシを張る。
//! コンテナ内で `0.0.0.0` にバインドしていればブリッジ IP へ直結し、`127.0.0.1` 限定バインドでも
//! `docker exec -i <container> /usr/local/bin/botness-runner tcp-proxy`（または bash `/dev/tcp`）経由で透過転送する。

use botness_core::runner::container_cli;
use botness_protocol::ForwardedPort;
use std::collections::{BTreeSet, HashMap};
use std::process::Stdio;
use std::sync::Mutex;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

const MAX_FORWARDED_PER_BOT: usize = 6;

struct ActiveForward {
    host_port: u16,
    task: JoinHandle<()>,
}

#[derive(Default)]
pub struct PortForwarder {
    /// bot_id -> (container_port -> ActiveForward)
    inner: Mutex<HashMap<String, HashMap<u16, ActiveForward>>>,
}

/// `/proc/net/tcp` および `/proc/net/tcp6` のテキストから LISTEN (`0A`) 状態のユーザーポート一覧を抽出する
pub fn parse_proc_net_tcp(raw: &str) -> Vec<u16> {
    let mut ports = BTreeSet::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        // sl local_address rem_address st ...
        if cols.len() < 4 || cols[3] != "0A" {
            continue;
        }
        let Some((_, port_hex)) = cols[1].rsplit_once(':') else { continue };
        let Ok(port) = u16::from_str_radix(port_hex, 16) else { continue };
        // エフェメラルポート帯（49152 以上）や DNS 等の低位システムポート（< 1024、ただし 80 / 443 は許可）を除外
        if (1024..49152).contains(&port) || port == 80 || port == 443 {
            ports.insert(port);
        }
    }
    ports.into_iter().collect()
}

async fn inspect_listening_ports(container: &str) -> (Option<String>, Vec<u16>) {
    let cli = container_cli();
    let ip = tokio::process::Command::new(&cli)
        .args(["inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}", container])
        .output()
        .await
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.split_whitespace().next().map(str::to_string));

    let proc_out = tokio::process::Command::new(&cli)
        .args(["exec", container, "sh", "-c", "cat /proc/net/tcp /proc/net/tcp6 2>/dev/null || true"])
        .output()
        .await
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let mut ports = parse_proc_net_tcp(&proc_out);
    ports.truncate(MAX_FORWARDED_PER_BOT);
    (ip, ports)
}

async fn bind_host_port(preferred: u16, used: &[u16]) -> Option<(u16, TcpListener)> {
    for offset in 0..50u16 {
        let cand = preferred.saturating_add(offset);
        if cand < 1024 || used.contains(&cand) {
            continue;
        }
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", cand)).await {
            return Some((cand, listener));
        }
    }
    None
}

async fn pump_connection(mut client: TcpStream, container: String, container_ip: Option<String>, port: u16) {
    let _ = client.set_nodelay(true);
    // 1. コンテナが 0.0.0.0 / [::] で待ち受けている場合はブリッジ IP へゼロオーバーヘッド直結
    if let Some(ref ip) = container_ip {
        if let Ok(Ok(mut upstream)) = tokio::time::timeout(std::time::Duration::from_millis(250), TcpStream::connect((ip.as_str(), port))).await {
            let _ = upstream.set_nodelay(true);
            let _ = tokio::io::copy_bidirectional(&mut client, &mut upstream).await;
            return;
        }
    }
    // 2. コンテナ内 127.0.0.1 限定バインド時は docker exec 標準入出力トンネルへフォールバック
    let cli = container_cli();
    let script = format!(
        "if /usr/local/bin/botness-runner tcp-proxy 127.0.0.1:{port} 2>/dev/null; then exit 0; fi; exec bash -c 'exec 3<>/dev/tcp/127.0.0.1/{port}; cat <&3 & p=$!; cat >&3; kill $p 2>/dev/null'"
    );
    let Ok(mut child) = tokio::process::Command::new(&cli)
        .args(["exec", "-i", &container, "sh", "-c", &script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let (Some(mut c_in), Some(mut c_out)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill().await;
        return;
    };
    let (mut r_cli, mut w_cli) = client.into_split();
    let a = tokio::io::copy(&mut r_cli, &mut c_in);
    let b = tokio::io::copy(&mut c_out, &mut w_cli);
    let _ = tokio::join!(a, b);
    let _ = child.kill().await;
    let _ = child.wait().await;
}

impl PortForwarder {
    /// コンテナ内で現在 LISTEN しているポートを調べ、ホスト側転送ポートと同期して一覧を返す
    pub async fn sync_bot(&self, bot_id: &str, container: &str, running: bool) -> Vec<ForwardedPort> {
        if !running {
            self.close_for_bot(bot_id);
            return vec![];
        }
        let (container_ip, live_ports) = inspect_listening_ports(container).await;
        let live_set: BTreeSet<u16> = live_ports.iter().copied().collect();

        // 閉じられたポートのプロキシを停止し、既に動いているホストポート一覧を集める
        let (mut used_host_ports, to_open): (Vec<u16>, Vec<u16>) = {
            let mut g = self.inner.lock().unwrap();
            if let Some(bot_map) = g.get_mut(bot_id) {
                bot_map.retain(|cp, fwd| {
                    let keep = live_set.contains(cp);
                    if !keep {
                        fwd.task.abort();
                    }
                    keep
                });
            }
            let all_used: Vec<u16> = g.values().flat_map(|m| m.values().map(|f| f.host_port)).collect();
            let existing: BTreeSet<u16> = g.get(bot_id).map(|m| m.keys().copied().collect()).unwrap_or_default();
            let missing: Vec<u16> = live_ports.iter().copied().filter(|p| !existing.contains(p)).collect();
            (all_used, missing)
        };

        let mut newly_bound = Vec::new();
        for cp in to_open {
            if let Some((hp, listener)) = bind_host_port(cp, &used_host_ports).await {
                used_host_ports.push(hp);
                let c_name = container.to_string();
                let c_ip = container_ip.clone();
                let task = tokio::spawn(async move {
                    while let Ok((stream, _)) = listener.accept().await {
                        let c_name2 = c_name.clone();
                        let c_ip2 = c_ip.clone();
                        tokio::spawn(async move {
                            pump_connection(stream, c_name2, c_ip2, cp).await;
                        });
                    }
                });
                newly_bound.push((cp, ActiveForward { host_port: hp, task }));
            }
        }

        let mut g = self.inner.lock().unwrap();
        let bot_map = g.entry(bot_id.to_string()).or_default();
        for (cp, fwd) in newly_bound {
            bot_map.entry(cp).or_insert_with(|| fwd);
        }
        let mut out: Vec<ForwardedPort> = bot_map.iter().map(|(&cp, fwd)| ForwardedPort { container_port: cp, host_port: fwd.host_port }).collect();
        out.sort_by_key(|p| p.container_port);
        out
    }

    pub fn close_for_bot(&self, bot_id: &str) {
        if let Some(bot_map) = self.inner.lock().unwrap().remove(bot_id) {
            for (_, fwd) in bot_map {
                fwd.task.abort();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse_proc_net_tcp;

    #[test]
    fn parses_ipv4_and_ipv6_listening_ports_only() {
        let sample = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000 10002        0 12345 1 0000000000000000 100 0 0 10 0
   1: 00000000:1435 00000000:0000 0A 00000000:00000000 00:00000000 00000000 10002        0 12346 1 0000000000000000 100 0 0 10 0
   2: 0100007F:1F90 0100007F:C350 01 00000000:00000000 00:00000000 00000000 10002        0 12347 1 0000000000000000 20 4 30 10 -1
   3: 00000000:0016 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 12348 1 0000000000000000 100 0 0 10 0
   4: 00000000000000000000000000000000:1F40 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000 10002 0 12349 1 00000000 100 0 0 10 0
";
        // 0x0BB8 = 3000 (LISTEN), 0x1435 = 5173 (LISTEN), 0x1F90 = 8080 (ESTABLISHED 01 -> skip), 0x0016 = 22 (<1024 -> skip), 0x1F40 = 8000 (IPv6 LISTEN)
        assert_eq!(parse_proc_net_tcp(sample), vec![3000, 5173, 8000]);
    }
}
