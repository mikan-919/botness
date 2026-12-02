//! ヘッドレスのエージェントループと Supersede（仕様 5 章の ReRead / Mutated / TtlExpired）。
// ponytail: 履歴はメモリ上の Vec のみ。SQLite（Append-Only ログ、read_history、Compaction）は Durable 化の段階で足す。

use crate::anchor::{self, AnchorEdit, Doc};
use crate::container::Container;
use crate::llm::Llm;
use serde_json::{json, Value};
use std::io::Write;
use std::time::Instant;

pub struct Options {
    pub max_steps: usize,
    pub supersede: bool,
    pub ttl_turns: usize,
    pub exec_timeout_ms: u64,
}

pub enum Outcome {
    Done(String),
    MaxSteps,
}

const SYSTEM: &str = "You are an autonomous coding agent working inside a Linux container. \
The working directory is /workspace. Use the tools to inspect and change files and run commands. \
fs_read returns lines as `LINE:HASH| content`; fs_edit addresses lines by those `LINE:HASH` anchors, \
all taken from the file as it was before the edit. After an edit, old anchors of that file are invalid. \
When the task is complete, reply with a short summary and no tool calls.";

const READ_LIMIT: usize = 2000;
const LONG_BYTES: usize = 8 * 1024;
const LONG_LINES: usize = 120;
const OUTPUT_CAP: usize = 32 * 1024;
/// fs_edit 後にこの行数以下なら新しいアンカー付き全文を返し、再読込を省かせる
const ECHO_LINES: usize = 200;

fn tools() -> Value {
    json!([
        {"type":"function","function":{"name":"bash","description":"Run a shell command (bash -lc) in /workspace.",
          "parameters":{"type":"object","properties":{"cmd":{"type":"string"},"timeout_ms":{"type":"integer"}},"required":["cmd"]}}},
        {"type":"function","function":{"name":"fs_read","description":"Read a text file with LINE:HASH anchors. offset is the 1-indexed first line.",
          "parameters":{"type":"object","properties":{"path":{"type":"string"},"offset":{"type":"integer"},"limit":{"type":"integer"}},"required":["path"]}}},
        {"type":"function","function":{"name":"fs_edit","description":"Edit a file by anchors from fs_read. Each edit: start anchor, optional end anchor (inclusive, not allowed for inserts), op, content.",
          "parameters":{"type":"object","properties":{"path":{"type":"string"},"edits":{"type":"array","items":{"type":"object","properties":{
            "start":{"type":"string","description":"LINE:HASH"},"end":{"type":"string","description":"LINE:HASH"},
            "op":{"type":"string","enum":["replace","insert_before","insert_after","delete"]},"content":{"type":"string"}},"required":["start","op"]}}},
            "required":["path","edits"]}}},
        {"type":"function","function":{"name":"fs_write","description":"Create or overwrite a whole file.",
          "parameters":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"]}}}
    ])
}

enum Res {
    /// tool 結果メッセージに入った FsRead（行範囲付き）
    Read { msg: usize, path: String, start: usize, end: usize },
    /// assistant の tool_call 引数に入った書込本文
    Write { msg: usize, call: usize, path: String },
    /// 長大な bash 出力
    Long { msg: usize, turn: usize },
}

struct Ctx<'a> {
    c: &'a Container,
    opts: &'a Options,
    messages: Vec<Value>,
    tracked: Vec<Res>,
    superseded_bytes: usize,
    edit_failures: usize,
}

fn norm(path: &str) -> String {
    if path.starts_with('/') { path.to_string() } else { format!("/workspace/{path}") }
}

fn stub(seq: usize, reason: &str, size: usize) -> String {
    format!("[superseded seq={seq} reason={reason} size={size}B]")
}

/// 先頭 head バイト＋末尾 tail バイトを残して中を詰める（UTF-8 境界を守る）
fn clip(s: &str, head: usize, tail: usize, marker: &str) -> String {
    if s.len() <= head + tail {
        return s.to_string();
    }
    let h = (0..=head).rev().find(|&i| s.is_char_boundary(i)).unwrap_or(0);
    let t = (s.len() - tail..s.len()).find(|&i| s.is_char_boundary(i)).unwrap_or(s.len());
    format!("{}\n{marker}\n{}", &s[..h], &s[t..])
}

impl Ctx<'_> {
    fn replace_tool_content(&mut self, msg: usize, reason: &str, keep_edges: bool) {
        let old = self.messages[msg]["content"].as_str().unwrap_or("").to_string();
        let s = stub(msg, reason, old.len());
        let new = if keep_edges {
            let lines: Vec<&str> = old.lines().collect();
            if lines.len() > 10 {
                format!("{}\n{s}\n{}", lines[..5].join("\n"), lines[lines.len() - 5..].join("\n"))
            } else {
                clip(&old, 1024, 1024, &s)
            }
        } else {
            s
        };
        self.superseded_bytes += old.len().saturating_sub(new.len());
        self.messages[msg]["content"] = json!(new);
    }

    fn on_read(&mut self, msg: usize, path: &str, start: usize, end: usize) {
        if self.opts.supersede {
            let hits: Vec<usize> = self
                .tracked
                .iter()
                .filter_map(|r| match r {
                    Res::Read { msg: m, path: p, start: s, end: e } if p == path && *s >= start && *e <= end => Some(*m),
                    _ => None,
                })
                .collect();
            for m in hits {
                self.replace_tool_content(m, "re_read", false);
            }
            self.tracked.retain(|r| !matches!(r, Res::Read { path: p, start: s, end: e, .. } if p == path && *s >= start && *e <= end));
        }
        self.tracked.push(Res::Read { msg, path: path.into(), start, end });
    }

    fn on_mutate(&mut self, path: &str) {
        if !self.opts.supersede {
            return;
        }
        let mut keep = Vec::new();
        for r in std::mem::take(&mut self.tracked) {
            match r {
                Res::Read { msg, path: ref p, .. } if p == path => self.replace_tool_content(msg, "mutated", false),
                Res::Write { msg, call, path: ref p } if p == path => {
                    let f = &mut self.messages[msg]["tool_calls"][call]["function"];
                    let old = f["arguments"].as_str().unwrap_or("").to_string();
                    let new = json!({ "path": p, "superseded": stub(msg, "mutated", old.len()) }).to_string();
                    self.superseded_bytes += old.len().saturating_sub(new.len());
                    f["arguments"] = json!(new);
                }
                r => keep.push(r),
            }
        }
        self.tracked = keep;
    }

    fn expire(&mut self, turn: usize) {
        if !self.opts.supersede {
            return;
        }
        let ttl = self.opts.ttl_turns;
        let expired: Vec<usize> = self
            .tracked
            .iter()
            .filter_map(|r| match r {
                Res::Long { msg, turn: t } if turn - t >= ttl => Some(*msg),
                _ => None,
            })
            .collect();
        for m in &expired {
            self.replace_tool_content(*m, "ttl_expired", true);
        }
        self.tracked.retain(|r| !matches!(r, Res::Long { turn: t, .. } if turn - t >= ttl));
    }

    /// ツールを実行し、tool メッセージの本文を返す。Supersede 用の記録は呼び出し後に行う。
    fn run_tool(&mut self, name: &str, args: &Value, msg_idx: usize, call_idx: usize, turn: usize) -> String {
        let r = match name {
            "bash" => self.bash(args, msg_idx, turn),
            "fs_read" => self.fs_read(args, msg_idx),
            "fs_edit" => {
                let r = self.fs_edit(args, msg_idx, call_idx);
                if r.is_err() {
                    self.edit_failures += 1;
                }
                r
            }
            "fs_write" => self.fs_write(args, msg_idx, call_idx),
            _ => Err(format!("unknown tool `{name}`")),
        };
        r.unwrap_or_else(|e| format!("error: {e}"))
    }

    fn bash(&mut self, a: &Value, msg_idx: usize, turn: usize) -> Result<String, String> {
        let cmd = a["cmd"].as_str().ok_or("missing `cmd`")?;
        let r = self.c.exec(cmd, a["timeout_ms"].as_u64().unwrap_or(self.opts.exec_timeout_ms))?;
        let mut out = format!("exit_code={}", r.exit_code.map_or("none".into(), |c| c.to_string()));
        if r.timed_out {
            out.push_str(" timed_out=true");
        }
        for (label, s) in [("stdout", &r.stdout), ("stderr", &r.stderr)] {
            if !s.is_empty() {
                out.push_str(&format!("\n--- {label} ---\n{}", clip(s, OUTPUT_CAP / 4, OUTPUT_CAP * 3 / 4, "[... truncated ...]")));
            }
        }
        // msg_idx は、この結果が push される位置
        if out.len() > LONG_BYTES || out.lines().count() > LONG_LINES {
            self.tracked.push(Res::Long { msg: msg_idx, turn });
        }
        Ok(out)
    }

    fn fs_read(&mut self, a: &Value, msg_idx: usize) -> Result<String, String> {
        let path = norm(a["path"].as_str().ok_or("missing `path`")?);
        let doc = Doc::parse(&self.c.read_file(&path)?)?;
        let total = doc.lines.len();
        let start = a["offset"].as_u64().unwrap_or(1).max(1) as usize;
        let limit = a["limit"].as_u64().map_or(READ_LIMIT, |l| l as usize);
        let end = (start + limit - 1).min(total);
        self.on_read(msg_idx, &path, start, end);
        Ok(format!("{path} lines {start}-{end} of {total}\n{}", doc.anchored(start, limit)))
    }

    fn fs_edit(&mut self, a: &Value, msg_idx: usize, call_idx: usize) -> Result<String, String> {
        let path = norm(a["path"].as_str().ok_or("missing `path`")?);
        let edits: Vec<AnchorEdit> = serde_json::from_value(a["edits"].clone()).map_err(|e| format!("bad `edits`: {e}"))?;
        let mut doc = Doc::parse(&self.c.read_file(&path)?)?;
        anchor::apply(&mut doc, &edits)?;
        self.c.write_file(&path, &doc.render())?;
        self.after_write(&path, msg_idx, call_idx, &doc)
    }

    fn fs_write(&mut self, a: &Value, msg_idx: usize, call_idx: usize) -> Result<String, String> {
        let path = norm(a["path"].as_str().ok_or("missing `path`")?);
        let content = a["content"].as_str().ok_or("missing `content`")?;
        let doc = Doc::parse(content)?;
        self.c.write_file(&path, content)?;
        self.after_write(&path, msg_idx, call_idx, &doc)
    }

    fn after_write(&mut self, path: &str, msg_idx: usize, call_idx: usize, doc: &Doc) -> Result<String, String> {
        // assistant メッセージは tool 結果群の直前にある
        let assistant = msg_idx - 1 - call_idx;
        self.on_mutate(path);
        self.tracked.push(Res::Write { msg: assistant, call: call_idx, path: path.into() });
        let n = doc.lines.len();
        if n <= ECHO_LINES {
            self.on_read(msg_idx, path, 1, n);
            Ok(format!("ok. {path} now has {n} lines with new anchors:\n{}", doc.anchored(1, n)))
        } else {
            Ok(format!("ok. {path} now has {n} lines. Anchors changed; fs_read before editing again."))
        }
    }
}

pub fn run(llm: &Llm, c: &Container, opts: &Options, prompt: &str, trace: &mut dyn Write) -> Result<Outcome, String> {
    let mut ctx = Ctx {
        c,
        opts,
        messages: vec![json!({"role":"system","content":SYSTEM}), json!({"role":"user","content":prompt})],
        tracked: vec![],
        superseded_bytes: 0,
        edit_failures: 0,
    };
    let tools = tools();
    for turn in 1..=opts.max_steps {
        let before = (ctx.superseded_bytes, ctx.edit_failures);
        ctx.expire(turn);
        let reply = llm.chat(&ctx.messages, &tools)?;
        let m = &reply.message;
        let calls = m["tool_calls"].as_array().cloned().unwrap_or_default();
        let mut assistant = json!({"role":"assistant","content": m["content"].clone()});
        if !calls.is_empty() {
            assistant["tool_calls"] = json!(calls);
        }
        ctx.messages.push(assistant);

        let t0 = Instant::now();
        let mut names = vec![];
        for (i, call) in calls.iter().enumerate() {
            let name = call["function"]["name"].as_str().unwrap_or("");
            let args: Value = serde_json::from_str(call["function"]["arguments"].as_str().unwrap_or("{}")).unwrap_or(Value::Null);
            let msg_idx = ctx.messages.len();
            let content = if args.is_object() {
                ctx.run_tool(name, &args, msg_idx, i, turn)
            } else {
                "error: arguments are not a JSON object".into()
            };
            ctx.messages.push(json!({"role":"tool","tool_call_id": call["id"], "content": content}));
            names.push(name.to_string());
        }

        let ctx_bytes: usize = ctx.messages.iter().map(|m| m.to_string().len()).sum();
        let line = json!({
            "turn": turn,
            "input_tokens": reply.usage.input_tokens,
            "output_tokens": reply.usage.output_tokens,
            "cached_tokens": reply.usage.cached_tokens,
            "latency_ms": reply.latency_ms,
            "tools": names,
            "tool_ms": t0.elapsed().as_millis(),
            "superseded_bytes": ctx.superseded_bytes - before.0,
            "edit_failures": ctx.edit_failures - before.1,
            "context_bytes": ctx_bytes,
        });
        writeln!(trace, "{line}").map_err(|e| e.to_string())?;

        if calls.is_empty() {
            return Ok(Outcome::Done(m["content"].as_str().unwrap_or("").to_string()));
        }
    }
    Ok(Outcome::MaxSteps)
}

#[cfg(test)]
mod tests {
    use super::clip;

    #[test]
    fn clip_respects_char_boundaries() {
        let s = "あ".repeat(100);
        let c = clip(&s, 10, 10, "..");
        assert!(c.contains(".."));
        assert!(c.len() < s.len());
        assert_eq!(clip("short", 10, 10, ".."), "short");
    }
}
