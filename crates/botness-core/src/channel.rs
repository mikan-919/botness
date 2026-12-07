//! 外部への通知口（仕様 2 章）。外部チャット連携は未実装で、TUI とヘッドレスの 2 実装だけを持つ。

use botness_protocol::{DaemonToTui, DeltaKind};
use std::io::Write;
use std::sync::Arc;

/// 受信と通知の口。外部チャット（Slack 等）を足すときはこれを実装する
pub trait ExternalChannel: Send + Sync {
    fn name(&self) -> &str;
    fn notify(&self, ev: &DaemonToTui);
    /// 外部からの受信。現状のチャネルはどれも daemon.sock 経由なので空
    fn poll_incoming(&self) -> Vec<(String, String)> {
        vec![]
    }
}

/// daemon.sock に繋いだ TUI / CLI へ配る
pub struct TuiChannel {
    pub tx: tokio::sync::broadcast::Sender<DaemonToTui>,
}

impl ExternalChannel for TuiChannel {
    fn name(&self) -> &str {
        "tui"
    }
    fn notify(&self, ev: &DaemonToTui) {
        let _ = self.tx.send(ev.clone());
    }
}

/// ヘッドレス実行: ストリームを stderr に流す
pub struct HeadlessChannel {
    pub verbose: bool,
}

impl ExternalChannel for HeadlessChannel {
    fn name(&self) -> &str {
        "headless"
    }
    fn notify(&self, ev: &DaemonToTui) {
        if !self.verbose {
            return;
        }
        let mut err = std::io::stderr().lock();
        match ev {
            DaemonToTui::StreamDelta { kind: DeltaKind::Text | DeltaKind::ToolOutput, chunk, .. } => {
                let _ = err.write_all(chunk.as_bytes());
            }
            DaemonToTui::StreamDelta { kind: DeltaKind::ToolCall, chunk, .. } => {
                let _ = write!(err, "\x1b[2m{chunk}\x1b[0m");
            }
            DaemonToTui::ItemCreated { item } => {
                let _ = writeln!(err, "\n[item {} {}: {}]", item.kind, item.item_id, item.title);
            }
            _ => {}
        }
    }
}

/// エンジンから daemon / ヘッドレスへの呼び戻し
pub trait Host: Send + Sync {
    fn event(&self, ev: DaemonToTui);
    /// bot_id 宛の pending_messages が増えた
    fn mail(&self, _bot_id: &str) {}
    /// shared_tasks が増えた（ディスパッチャを起こす）
    fn shared_tasks_changed(&self) {}
    /// Webhook の URL の頭（`<relay>/h/<room>`）。リレーを使っていなければ None
    fn webhook_base(&self) -> Option<String> {
        None
    }
    /// ACP エージェントに渡す、この Bot 用の MCP ブリッジの URL（botness の協調ツールを使わせる）。無ければ None
    fn mcp_url(&self, _bot_id: &str) -> Option<String> {
        None
    }
}

/// チャネル群へ配るだけの Host（ヘッドレス用。daemon は独自に実装する）
pub struct ChannelHost {
    pub channels: Vec<Arc<dyn ExternalChannel>>,
}

impl Host for ChannelHost {
    fn event(&self, ev: DaemonToTui) {
        for c in &self.channels {
            c.notify(&ev);
        }
    }
}
