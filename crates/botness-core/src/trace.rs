//! ターンごとの計測トレース（仕様 10 章）。JSONL で 1 行 1 ターン。

use crate::context::CHARS_PER_TOKEN;
use crate::llm::Usage;
use crate::prefix::Mode;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct TurnStats {
    pub turn: u64,
    pub model: String,
    pub usage: Usage,
    pub ttft_ms: Option<u64>,
    pub latency_ms: u64,
    pub tools: Vec<Value>,
    pub tool_ms: u64,
    pub superseded_bytes: usize,
    pub edit_retries: u64,
    pub ok: bool,
    pub supersede: bool,
    pub condense: bool,
    pub edit_mode: &'static str,
}

pub struct Tracer {
    out: Mutex<Box<dyn Write + Send>>,
    /// ベンチマークのタスク ID など、全行に付ける値
    pub label: Mutex<Option<String>>,
}

impl Tracer {
    pub fn new(w: Box<dyn Write + Send>) -> Tracer {
        Tracer { out: Mutex::new(w), label: Mutex::new(None) }
    }

    pub fn append_file(path: &std::path::Path) -> std::io::Result<Tracer> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        Ok(Tracer::new(Box::new(std::fs::OpenOptions::new().create(true).append(true).open(path)?)))
    }

    pub fn write(&self, bot_id: &str, mode: Mode, s: TurnStats) {
        let line = json!({
            "ts": chrono::Local::now().to_rfc3339(),
            "label": *self.label.lock().unwrap(),
            "bot": bot_id,
            "mode": mode.as_str(),
            "turn": s.turn,
            "model": s.model,
            "input_tokens": s.usage.input_tokens,
            "output_tokens": s.usage.output_tokens,
            "cache_read_tokens": s.usage.cache_read_tokens,
            "cache_write_tokens": s.usage.cache_write_tokens,
            "ttft_ms": s.ttft_ms,
            "latency_ms": s.latency_ms,
            "superseded_bytes": s.superseded_bytes,
            "superseded_tokens": (s.superseded_bytes as f64 / CHARS_PER_TOKEN).round() as u64,
            "edit_retries": s.edit_retries,
            "tools": s.tools,
            "tool_ms": s.tool_ms,
            "success": s.ok,
            "supersede": s.supersede,
            "condense": s.condense,
            "edit_mode": s.edit_mode,
        });
        let mut o = self.out.lock().unwrap();
        let _ = writeln!(o, "{line}");
        let _ = o.flush();
    }
}
