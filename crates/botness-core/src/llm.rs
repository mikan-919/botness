//! OpenAI 互換 Chat Completions（非ストリーミング）。
// ponytail: SSE 未対応のため TTFT は計測できず、latency_ms は応答全体の時間。TTFT が必要になったら SSE パーサを足す。

use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub struct Llm {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
}

pub struct Reply {
    pub message: Value,
    pub usage: Usage,
    pub latency_ms: u128,
}

impl Llm {
    pub fn chat(&self, messages: &[Value], tools: &Value) -> Result<Reply, String> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let body = json!({ "model": self.model, "messages": messages, "tools": tools });
        let started = Instant::now();
        let mut wait = Duration::from_secs(2);
        let resp: Value = loop {
            let mut req = ureq::post(&url).timeout(Duration::from_secs(600));
            if let Some(k) = &self.api_key {
                req = req.set("Authorization", &format!("Bearer {k}"));
            }
            match req.send_json(&body) {
                Ok(r) => break r.into_json().map_err(|e| format!("llm: bad json: {e}"))?,
                Err(ureq::Error::Status(code, r)) if (code == 429 || code >= 500) && wait < Duration::from_secs(60) => {
                    eprintln!("llm: HTTP {code}, retrying in {wait:?}: {}", r.into_string().unwrap_or_default());
                    std::thread::sleep(wait);
                    wait *= 2;
                }
                Err(ureq::Error::Status(code, r)) => {
                    return Err(format!("llm: HTTP {code}: {}", r.into_string().unwrap_or_default()))
                }
                Err(e) => return Err(format!("llm: {e}")),
            }
        };
        let latency_ms = started.elapsed().as_millis();
        let message = resp["choices"][0]["message"].clone();
        if message.is_null() {
            return Err(format!("llm: no choices in response: {resp}"));
        }
        let u = &resp["usage"];
        let usage = Usage {
            input_tokens: u["prompt_tokens"].as_u64().unwrap_or(0),
            output_tokens: u["completion_tokens"].as_u64().unwrap_or(0),
            cached_tokens: u["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0),
        };
        Ok(Reply { message, usage, latency_ms })
    }
}
