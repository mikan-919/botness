//! 薄層自作 LLM 層（仕様 10 章）。reqwest + 自前 SSE パーサで OpenAI 互換 / Anthropic Messages / Gemini を扱う。

use crate::config::Provider;
use anyhow::{bail, Result};
use botness_protocol::DeltaKind;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    /// プロバイダ固有の付帯情報（Gemini の thought_signature など）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<Value>,
}

/// プロバイダ非依存のメッセージ
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    User(String),
    Assistant { text: String, calls: Vec<ToolCall> },
    Tool { call_id: String, name: String, content: String },
    /// 直後の Assistant の前に置く、署名付きの思考（Anthropic の拡張思考。ツールを呼んだ続きでは送り返す必要がある）。ほかのプロバイダには送らない
    Thinking { text: String, signature: String },
    /// 画像（view_image の結果）。直前のツールの結果に続けて、人の側の発言として送る
    Image { mime: String, data: String },
}

#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

pub struct LlmRequest<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub messages: &'a [Msg],
    pub tools: &'a [ToolDef],
    /// messages[..prefix_cache_until] を Prefix Zone としてキャッシュ指定する（対応プロバイダのみ）
    pub prefix_cache_until: usize,
    /// ツールを必ず 1 つ呼ばせる（tool_choice）。shared task で、ツールを呼ばずに止まったあとに使う
    pub require_tool: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Usage {
    /// キャッシュ分も含めた入力トークン総数
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LlmResponse {
    pub text: String,
    pub thinking: String,
    /// 思考の署名（Anthropic の拡張思考）。次の要求で思考を送り返すときに要る
    pub signature: String,
    pub calls: Vec<ToolCall>,
    pub usage: Usage,
    pub ttft_ms: Option<u64>,
    pub latency_ms: u64,
    /// 出力トークンの上限で打ち切られたか、終わりの合図の前にストリームが切れた（ツール呼び出しを書く前に終わることがある）
    pub truncated: bool,
    /// プロバイダが返した終わりの理由。調べるときのためにタイムラインに残す
    pub finish_reason: Option<String>,
}

/// キャンセルで中断したことを示すエラー
#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}
impl std::error::Error for Cancelled {}

pub fn is_cancelled(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Cancelled>().is_some()
}

/// ストリームの途中のエラーを送り直す回数（10, 20, 40, 80, 80 秒空ける）
const STREAM_ERROR_RETRIES: u32 = 5;
/// プロバイダの障害中に確かめの要求を送る間隔の上限（outage_pause から倍々にして、ここで止める）
const OUTAGE_PAUSE_MAX: Duration = Duration::from_secs(600);

/// プロバイダ（base_url）とモデルの組ごとの障害の状態。同じ組を使う Bot 全員で共有する。
/// モデルも鍵に入れるのは、上流の障害がモデル単位で起きるため（crowllm で thinking 版だけが "failed upstream" を返し続け、
/// 同じ base_url で別のモデルを使う Bot まで何時間も待たされた）
#[derive(Debug)]
struct Outage {
    /// 続けて空振りした回数
    tries: u32,
    /// 次に確かめの要求を送ってよい時刻
    next_try: Instant,
    /// 誰かが確かめの要求を送っている最中か（送るのは 1 台だけ）
    probing: bool,
}

static OUTAGES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, Outage>>> = std::sync::LazyLock::new(Default::default);

/// 障害中のプロバイダに対して、今この要求を送ってよいか
enum Turn {
    /// 障害中ではない
    Go,
    /// 障害中で、自分が確かめの番（終わったら probing を下ろす）
    Probe,
    /// 障害中で、待つ（空振りの回数、次の確かめまでの時間）
    Wait(u32, Duration),
}
/// ストリームが黙り込んだまま進まないときに打ち切る既定の待ち時間（ハング監視）
pub const DEFAULT_STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(180);

/// ストリームの途中でプロバイダが返したエラー（HTTP は 200 のまま、SSE の中に error が来る）。
/// 上流の一時的な失敗であることが多いので、complete で送り直す
#[derive(Debug)]
pub struct StreamError(pub String);
impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LLM error: {}", self.0)
    }
}
impl std::error::Error for StreamError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    OpenAi,
    Anthropic,
    Gemini,
}

#[derive(Clone)]
pub struct Llm {
    pub kind: Kind,
    pub base_url: String,
    pub api_key: Option<String>,
    /// Provider::tool_history_as_text（openai_compat のみ）
    pub tool_history_as_text: bool,
    /// Provider::max_tokens
    pub max_tokens: Option<u64>,
    /// BOTNESS_LLM_DUMP（環境変数か ~/.botness/.env）。送った本文と受け取った生のストリームをここに残す（調査用）
    pub dump_dir: Option<std::path::PathBuf>,
    /// Provider::requests_per_minute（同じ base_url の Llm 全体で分け合う）
    pub requests_per_minute: Option<u32>,
    /// Provider::thinking_budget（anthropic のみ。拡張思考に使うトークン数）
    pub thinking_budget: Option<u32>,
    /// ストリームの次のチャンクが来ないまま打ち切るまでの時間（ハング監視）
    pub stream_idle_timeout: Duration,
    /// 空の応答（プロバイダの障害）のあと、最初に送り直すまでの間隔。続くたびに倍にする
    pub outage_pause: Duration,
    http: reqwest::Client,
}

pub type OnDelta<'a> = &'a mut (dyn FnMut(DeltaKind, &str) + Send);

impl Llm {
    pub fn new(kind: Kind, base_url: impl Into<String>, api_key: Option<String>) -> Llm {
        let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(30)).build().expect("http client");
        Llm { kind, base_url: base_url.into().trim_end_matches('/').to_string(), api_key, tool_history_as_text: false, max_tokens: None, dump_dir: None, requests_per_minute: None, thinking_budget: None, stream_idle_timeout: DEFAULT_STREAM_IDLE_TIMEOUT, outage_pause: Duration::from_secs(30), http }
    }

    pub fn from_provider(p: &Provider, env: &HashMap<String, String>) -> Llm {
        let kind = match p.kind.as_str() {
            "anthropic" => Kind::Anthropic,
            "gemini" => Kind::Gemini,
            _ => Kind::OpenAi,
        };
        let default_url = match kind {
            Kind::OpenAi => "https://api.openai.com/v1",
            Kind::Anthropic => "https://api.anthropic.com/v1",
            Kind::Gemini => "https://generativelanguage.googleapis.com/v1beta",
        };
        let key_env = p.api_key_env.clone().unwrap_or_else(|| {
            match kind {
                Kind::OpenAi => "OPENAI_API_KEY",
                Kind::Anthropic => "ANTHROPIC_API_KEY",
                Kind::Gemini => "GEMINI_API_KEY",
            }
            .into()
        });
        let mut llm = Llm::new(kind, p.base_url.clone().unwrap_or_else(|| default_url.into()), env.get(&key_env).cloned());
        llm.tool_history_as_text = p.tool_history_as_text;
        llm.max_tokens = p.max_tokens;
        llm.dump_dir = env.get("BOTNESS_LLM_DUMP").filter(|d| !d.is_empty()).map(std::path::PathBuf::from);
        llm.requests_per_minute = p.requests_per_minute.filter(|n| *n > 0);
        llm.thinking_budget = p.thinking_budget.filter(|n| *n >= 1024);
        if let Some(secs) = p.stream_idle_timeout_secs.filter(|&s| s > 0) {
            llm.stream_idle_timeout = Duration::from_secs(secs);
        }
        llm
    }

    fn build(&self, req: &LlmRequest) -> reqwest::RequestBuilder {
        let (url, body) = match self.kind {
            Kind::OpenAi => {
                let mut b = openai_body(req, self.tool_history_as_text);
                if let Some(m) = self.max_tokens {
                    b["max_tokens"] = json!(m);
                }
                (format!("{}/chat/completions", self.base_url), b)
            }
            Kind::Anthropic => {
                // tool_choice で必ず呼ばせる要求は拡張思考と併用できないので、そのときだけ思考を切る
                let budget = self.thinking_budget.filter(|_| !req.require_tool);
                let mut b = anthropic_body(req, budget.is_some());
                if let Some(m) = self.max_tokens {
                    b["max_tokens"] = json!(m);
                }
                if let Some(n) = budget {
                    b["thinking"] = json!({"type": "enabled", "budget_tokens": n});
                    // 出力の上限は思考の予算より大きくなければならない
                    let max = b["max_tokens"].as_u64().unwrap_or(16000).max(n as u64 + 4096);
                    b["max_tokens"] = json!(max);
                }
                (format!("{}/messages", self.base_url), b)
            }
            Kind::Gemini => (format!("{}/models/{}:streamGenerateContent?alt=sse", self.base_url, req.model), gemini_body(req)),
        };
        let mut rb = self.http.post(url).json(&body);
        if let Some(k) = &self.api_key {
            rb = match self.kind {
                Kind::OpenAi => rb.bearer_auth(k),
                Kind::Anthropic => rb.header("x-api-key", k),
                Kind::Gemini => rb.header("x-goog-api-key", k),
            };
        }
        if self.kind == Kind::Anthropic {
            rb = rb.header("anthropic-version", "2023-06-01");
        }
        rb
    }

    /// プロバイダのモデル一覧 API で、使えるモデルの id を新しい世代順に返す
    pub async fn list_models(&self) -> Result<Vec<String>> {
        self.list_models_with_timeout(Duration::from_secs(20)).await
    }

    /// タイムアウト指定付きのモデル一覧取得（設定画面・ピッカーのバックグラウンドプローブ用）
    pub async fn list_models_with_timeout(&self, timeout: Duration) -> Result<Vec<String>> {
        let url = match self.kind {
            Kind::OpenAi => format!("{}/models", self.base_url),
            Kind::Anthropic => format!("{}/models?limit=1000", self.base_url),
            Kind::Gemini => format!("{}/models?pageSize=1000", self.base_url),
        };
        let mut rb = self.http.get(url).timeout(timeout);
        if let Some(k) = &self.api_key {
            rb = match self.kind {
                Kind::OpenAi => rb.bearer_auth(k),
                Kind::Anthropic => rb.header("x-api-key", k),
                Kind::Gemini => rb.header("x-goog-api-key", k),
            };
        }
        if self.kind == Kind::Anthropic {
            rb = rb.header("anthropic-version", "2023-06-01");
        }
        let res = rb.send().await?;
        let status = res.status();
        let body: Value = res.json().await.unwrap_or_default();
        if !status.is_success() {
            let msg = body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or("");
            bail!("listing models failed: {status} {msg}");
        }
        Ok(model_ids(self.kind, &body))
    }

    /// ストリーミングで 1 回呼び出す。429 / 5xx / 接続エラーは指数バックオフで再試行し、その間も cancel を監視する
    /// 終わりの合図（finish_reason / [DONE] など）が来る前にストリームが切れたら、最大 3 回まで送り直す。
    /// それでも切れるなら truncated として返す（engine が続けるよう促す）
    pub async fn complete(&self, req: &LlmRequest<'_>, on_delta: OnDelta<'_>, cancel: &CancellationToken) -> Result<LlmResponse> {
        let mut round = 0;
        let mut stream_errors = 0;
        let mut shown_wait: Option<u32> = None;
        loop {
            // プロバイダが障害中なら、作業を持ったまま待つ。確かめの要求を送るのは同じプロバイダで 1 台だけ
            let key = format!("{} {}", self.base_url, req.model);
            let probe = match self.outage_turn(&key) {
                Turn::Go => false,
                Turn::Probe => true,
                Turn::Wait(tries, left) => {
                    if shown_wait != Some(tries) {
                        shown_wait = Some(tries);
                        on_delta(DeltaKind::Status, &format!("provider_down:{tries}:{}", left.as_secs()));
                    }
                    tokio::select! {
                        _ = tokio::time::sleep(left.min(Duration::from_secs(5))) => {}
                        _ = cancel.cancelled() => return Err(Cancelled.into()),
                    }
                    continue;
                }
            };
            round += 1;
            let once = self.complete_once(req, on_delta, cancel).await;
            if probe {
                self.outage_probe_done(&key);
            }
            let (mut r, ended) = match once {
                Ok(x) => x,
                // ストリームの途中のエラー（"failed upstream; retry shortly" など）は、間を空けて送り直す。
                // 続くならプロバイダの障害として、空の応答と同じく全員で待つ（エラーにすると作業とタスクを失う）
                Err(e) if e.downcast_ref::<StreamError>().is_some() => {
                    round -= 1;
                    if stream_errors < STREAM_ERROR_RETRIES {
                        stream_errors += 1;
                        let pause = Duration::from_secs(5 << stream_errors.min(4));
                        tracing_warn(&format!("{e} (retry {stream_errors}/{STREAM_ERROR_RETRIES} in {pause:?})"));
                        tokio::select! {
                            _ = tokio::time::sleep(pause) => {}
                            _ = cancel.cancelled() => return Err(Cancelled.into()),
                        }
                    } else {
                        let (tries, pause) = self.outage_failed(&key);
                        tracing_warn(&format!("{e}; {} looks down ({tries} in a row), next try in {pause:?}", key));
                    }
                    continue;
                }
                Err(e) => return Err(e),
            };
            // 本文も思考もツール呼び出しも無い応答は、プロバイダの障害として扱う。上流が断った要求を、ストリームでは
            // エラーにせず「出力 0 の正常な応答」の形で返すプロバイダがある（crowllm の無料枠）。すぐ送り直すと失敗する要求で
            // 1 分あたりの枠と課金を使い切るので、会話には何も足さず、プロバイダ単位で障害中にして全員で待つ。
            // 回数の上限は持たない（作業とタスクは持ったまま。止めたいときは人がキャンセルする）
            if r.text.trim().is_empty() && r.calls.is_empty() && r.thinking.trim().is_empty() {
                round -= 1;
                let (tries, pause) = self.outage_failed(&key);
                tracing_warn(&format!("LLM returned an empty reply; {} looks down ({tries} in a row), next try in {pause:?}", key));
                continue;
            }
            // 返事が来たので、障害中なら解く（待っていたほかの Bot も続きから動き出す）
            if OUTAGES.lock().unwrap().remove(&key).is_some() {
                tracing_warn(&format!("{key} is answering again"));
            }
            // 思考だけが届いて終わりの合図（finish_reason）が無い応答は、考えている途中でプロバイダに切られたもの
            // （crowllm は応答を約 30 秒で打ち切り、[DONE] だけ送ってくる）。同じ要求を送り直しても同じだけ考えてまた切られるので、
            // 送り直さずに切れたとして返し、engine に「短く考えてすぐツールを呼ぶ」よう促させる
            if r.finish_reason.is_none() && r.text.trim().is_empty() && r.calls.is_empty() {
                tracing_warn("LLM reply was cut off while the model was still thinking");
                r.truncated = true;
                return Ok(r);
            }
            if ended || round >= 3 {
                r.truncated |= !ended;
                // 引数の途中で切れた呼び出しは JSON として読めず文字列のまま残る。実行すると壊れた引数でツールが失敗し、
                // Bot が「長い引数は切れる」と思い込むので、捨てて続きを促す（engine が truncated を見て注記を入れる）
                if !ended {
                    r.calls.retain(|c| !c.arguments.is_string());
                }
                return Ok(r);
            }
            tracing_warn(&format!("LLM stream ended before its finish signal (round {round}); sending the request again"));
        }
    }

    /// このプロバイダとモデルの組が障害中なら、今送ってよいか（確かめの番か、待つか）
    fn outage_turn(&self, key: &str) -> Turn {
        let mut m = OUTAGES.lock().unwrap();
        let Some(o) = m.get_mut(key) else { return Turn::Go };
        let now = Instant::now();
        if !o.probing && now >= o.next_try {
            o.probing = true;
            return Turn::Probe;
        }
        // 誰かが確かめている最中なら、その結果が出るまで少しずつ待つ
        Turn::Wait(o.tries, o.next_try.saturating_duration_since(now).max(Duration::from_secs(1)))
    }

    fn outage_probe_done(&self, key: &str) {
        if let Some(o) = OUTAGES.lock().unwrap().get_mut(key) {
            o.probing = false;
        }
    }

    /// 空振りを記録し、次に確かめるまでの間隔を倍にする。戻り値は（続けて空振りした回数、次までの間隔）
    fn outage_failed(&self, key: &str) -> (u32, Duration) {
        let mut m = OUTAGES.lock().unwrap();
        let o = m.entry(key.to_string()).or_insert(Outage { tries: 0, next_try: Instant::now(), probing: false });
        o.tries += 1;
        let pause = (self.outage_pause * (1u32 << (o.tries - 1).min(10))).min(OUTAGE_PAUSE_MAX.max(self.outage_pause));
        o.next_try = Instant::now() + pause;
        o.probing = false;
        (o.tries, pause)
    }

    async fn complete_once(&self, req: &LlmRequest<'_>, on_delta: OnDelta<'_>, cancel: &CancellationToken) -> Result<(LlmResponse, bool)> {
        let started = Instant::now();
        let dump = self.dump_dir.as_ref().map(|d| {
            let _ = std::fs::create_dir_all(d);
            d.join(format!("{}-{}", crate::store::now_ms(), req.model.replace(['/', ':'], "_")))
        });
        if let Some(p) = &dump {
            let body = self.build(req).build().ok().and_then(|r| r.body().and_then(|b| b.as_bytes()).map(|b| b.to_vec())).unwrap_or_default();
            let _ = std::fs::write(p.with_extension("req.json"), body);
        }
        let mut raw: Vec<u8> = vec![];
        let mut wait = Duration::from_secs(1);
        // 429（混雑・上限）は待てば通るので、ほかの失敗とは別に数え、長めに待ち続ける
        let (mut attempt, mut limited) = (0, 0);
        let resp = loop {
            self.wait_for_slot(cancel).await?;
            attempt += 1;
            let sent = tokio::select! {
                r = tokio::time::timeout(self.stream_idle_timeout, self.build(req).send()) => match r {
                    Ok(res) => res,
                    Err(_) => {
                        if attempt >= 6 {
                            bail!("LLM request timed out waiting for response headers ({:?})", self.stream_idle_timeout);
                        }
                        tracing_warn(&format!("LLM response headers stalled for {:?}; retrying in {wait:?}", self.stream_idle_timeout));
                        tokio::select! {
                            _ = tokio::time::sleep(wait) => {}
                            _ = cancel.cancelled() => return Err(Cancelled.into()),
                        }
                        wait = (wait * 2).min(Duration::from_secs(60));
                        continue;
                    }
                },
                _ = cancel.cancelled() => return Err(Cancelled.into()),
            };
            let (retryable, retry_after) = match sent {
                Ok(r) if r.status().is_success() => break r,
                Ok(r) => {
                    let st = r.status();
                    let retry_after = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|s| s.trim().parse::<u64>().ok());
                    let body = r.text().await.unwrap_or_default();
                    if st.as_u16() != 429 && !st.is_server_error() {
                        bail!("LLM HTTP {st}: {body}");
                    }
                    if st.as_u16() == 429 {
                        limited += 1;
                        attempt -= 1;
                    }
                    (format!("HTTP {st}: {body}"), retry_after)
                }
                Err(e) => (format!("{e}"), None),
            };
            if attempt >= 6 || limited > 30 {
                bail!("LLM request failed after {} attempts: {retryable}", attempt + limited);
            }
            // 429 は 1 分の枠が空くまでかかることがあるので、最低でも 10 秒は空ける
            let pause = match retry_after {
                Some(s) => Duration::from_secs(s.min(120)),
                None if limited > 0 => wait.max(Duration::from_secs(10)),
                None => wait,
            };
            tracing_warn(&format!("LLM request failed ({}); retrying in {pause:?}", retryable.chars().take(200).collect::<String>()));
            tokio::select! {
                _ = tokio::time::sleep(pause) => {}
                _ = cancel.cancelled() => return Err(Cancelled.into()),
            }
            wait = (wait * 2).min(Duration::from_secs(60));
        };

        let mut acc = Acc::default();
        let mut sse = Sse::default();
        let mut stream = resp.bytes_stream();
        let mut ttft = None;
        let mut done = false;
        loop {
            let chunk = tokio::select! {
                c = tokio::time::timeout(self.stream_idle_timeout, stream.next()) => match c {
                    Ok(item) => item,
                    Err(_) => {
                        return Err(StreamError(format!("stream stalled (no data for {:?})", self.stream_idle_timeout)).into());
                    }
                },
                _ = cancel.cancelled() => return Err(Cancelled.into()),
            };
            let Some(chunk) = chunk else { break };
            // 途中で接続が切れたものも、そこまでの内容で 1 回分として扱う（呼び出し側が送り直す）
            let chunk = match chunk {
                Ok(c) => c,
                Err(e) => {
                    tracing_warn(&format!("LLM stream: {e}"));
                    break;
                }
            };
            if dump.is_some() {
                raw.extend_from_slice(&chunk);
            }
            for (event, data) in sse.push(&chunk) {
                if data == "[DONE]" {
                    done = true;
                    continue;
                }
                let v: Value = match serde_json::from_str(&data) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                let mut emit = |k: DeltaKind, s: &str| {
                    if ttft.is_none() {
                        ttft = Some(started.elapsed().as_millis() as u64);
                    }
                    on_delta(k, s);
                };
                match self.kind {
                    Kind::OpenAi => acc.openai(&v, &mut emit)?,
                    Kind::Anthropic => acc.anthropic(&event, &v, &mut emit)?,
                    Kind::Gemini => acc.gemini(&v, &mut emit)?,
                }
            }
        }
        if let Some(p) = &dump {
            let _ = std::fs::write(p.with_extension("sse"), &raw);
        }
        // Anthropic は message_stop、Gemini は finishReason、OpenAI 互換は finish_reason か [DONE] で終わりが分かる
        let ended = done || acc.finish_reason.is_some();
        let mut r = acc.finish();
        r.ttft_ms = ttft;
        r.latency_ms = started.elapsed().as_millis() as u64;
        Ok((r, ended))
    }
}

/// base_url ごとの、直近 1 分に送ったリクエストの時刻。Bot ごとに Llm を作っても、同じプロバイダなら上限を分け合う
static SENT: std::sync::LazyLock<std::sync::Mutex<HashMap<String, std::collections::VecDeque<Instant>>>> = std::sync::LazyLock::new(Default::default);

impl Llm {
    /// requests_per_minute が決まっていれば、直近 1 分の送信数が上限を下回るまで待ってから枠を取る
    async fn wait_for_slot(&self, cancel: &CancellationToken) -> Result<()> {
        let Some(rpm) = self.requests_per_minute else { return Ok(()) };
        let minute = Duration::from_secs(60);
        loop {
            let wait = {
                let mut sent = SENT.lock().unwrap();
                let q = sent.entry(self.base_url.clone()).or_default();
                let now = Instant::now();
                while q.front().is_some_and(|t| now.duration_since(*t) >= minute) {
                    q.pop_front();
                }
                if q.len() < rpm as usize {
                    q.push_back(now);
                    return Ok(());
                }
                // 一番古い送信が 1 分前になるまで
                minute - now.duration_since(q[0]) + Duration::from_millis(50)
            };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = cancel.cancelled() => return Err(Cancelled.into()),
            }
        }
    }
}

fn tracing_warn(s: &str) {
    eprintln!("botness: {s}");
}

// ---------------------------------------------------------------------------
// SSE（バイト単位。UTF-8 の分断はイベント単位で復元する）
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Sse {
    buf: Vec<u8>,
}

impl Sse {
    /// 完成したイベントを (event, data) で返す
    pub fn push(&mut self, bytes: &[u8]) -> Vec<(String, String)> {
        self.buf.extend(bytes.iter().filter(|&&b| b != b'\r'));
        let mut out = Vec::new();
        while let Some(pos) = self.buf.windows(2).position(|w| w == b"\n\n") {
            let raw: Vec<u8> = self.buf.drain(..pos + 2).collect();
            let text = String::from_utf8_lossy(&raw[..pos]);
            let (mut event, mut data) = (String::new(), Vec::new());
            for line in text.split('\n') {
                if let Some(v) = line.strip_prefix("data:") {
                    data.push(v.strip_prefix(' ').unwrap_or(v).to_string());
                } else if let Some(v) = line.strip_prefix("event:") {
                    event = v.trim().to_string();
                }
            }
            if !data.is_empty() {
                out.push((event, data.join("\n")));
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// 応答の組み立て
// ---------------------------------------------------------------------------

#[derive(Default)]
struct PartialCall {
    id: String,
    name: String,
    args: String,
    extra: Option<Value>,
    /// Gemini は args が JSON オブジェクトで一度に届く
    args_value: Option<Value>,
}

#[derive(Default)]
struct Acc {
    text: String,
    thinking: String,
    signature: String,
    calls: Vec<PartialCall>,
    /// OpenAI の tool_calls[].index / Anthropic の content block index → calls の位置
    index: HashMap<u64, usize>,
    usage: Usage,
    /// プロバイダが返した終わりの理由（finish_reason / stop_reason / finishReason）。来なければ途中で切れた
    finish_reason: Option<String>,
}

impl Acc {
    fn finish(self) -> LlmResponse {
        let calls = self
            .calls
            .into_iter()
            .enumerate()
            .map(|(i, c)| ToolCall {
                id: if c.id.is_empty() { format!("call_{}_{i}", crate::store::now_ms()) } else { c.id },
                name: c.name,
                arguments: c.args_value.unwrap_or_else(|| {
                    if c.args.trim().is_empty() {
                        json!({})
                    } else {
                        serde_json::from_str(&c.args).unwrap_or(Value::String(c.args))
                    }
                }),
                extra: c.extra,
            })
            .collect();
        // 思考と同じ文を本文にも入れて返すプロバイダがある。同じなら本文は空にする
        let text = if !self.thinking.is_empty() && self.text.trim() == self.thinking.trim() { String::new() } else { self.text };
        let truncated = matches!(self.finish_reason.as_deref(), Some("length" | "max_tokens" | "MAX_TOKENS"));
        LlmResponse { text, thinking: self.thinking, signature: self.signature, calls, usage: self.usage, ttft_ms: None, latency_ms: 0, truncated, finish_reason: self.finish_reason }
    }

    fn openai(&mut self, v: &Value, emit: &mut dyn FnMut(DeltaKind, &str)) -> Result<()> {
        if let Some(e) = v.get("error") {
            return Err(StreamError(e.to_string()).into());
        }
        let d = &v["choices"][0]["delta"];
        if let Some(t) = d["content"].as_str().filter(|t| !t.is_empty()) {
            self.text.push_str(t);
            emit(DeltaKind::Text, t);
        }
        // 両方の名前で同じ内容を送るプロバイダがあるので、先に見つかった方だけ使う
        if let Some(t) = ["reasoning_content", "reasoning"].iter().find_map(|k| d[*k].as_str().filter(|t| !t.is_empty())) {
            self.thinking.push_str(t);
            emit(DeltaKind::Thinking, t);
        }
        for tc in d["tool_calls"].as_array().into_iter().flatten() {
            let idx = tc["index"].as_u64().unwrap_or(self.calls.len() as u64);
            let pos = *self.index.entry(idx).or_insert_with(|| {
                self.calls.push(PartialCall::default());
                self.calls.len() - 1
            });
            let c = &mut self.calls[pos];
            if let Some(id) = tc["id"].as_str() {
                c.id = id.to_string();
            }
            if let Some(n) = tc["function"]["name"].as_str() {
                c.name.push_str(n);
                emit(DeltaKind::ToolCall, n);
            }
            if let Some(a) = tc["function"]["arguments"].as_str() {
                c.args.push_str(a);
                emit(DeltaKind::ToolCall, a);
            }
        }
        if let Some(f) = v["choices"][0]["finish_reason"].as_str() {
            self.finish_reason = Some(f.into());
        }
        let u = &v["usage"];
        if u.is_object() {
            self.usage.input_tokens = u["prompt_tokens"].as_u64().unwrap_or(0);
            self.usage.output_tokens = u["completion_tokens"].as_u64().unwrap_or(0);
            self.usage.cache_read_tokens = u["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0);
        }
        Ok(())
    }

    fn anthropic(&mut self, _event: &str, v: &Value, emit: &mut dyn FnMut(DeltaKind, &str)) -> Result<()> {
        match v["type"].as_str().unwrap_or("") {
            "error" => return Err(StreamError(v["error"].to_string()).into()),
            "message_start" => {
                let u = &v["message"]["usage"];
                self.usage.cache_read_tokens = u["cache_read_input_tokens"].as_u64().unwrap_or(0);
                self.usage.cache_write_tokens = u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                self.usage.input_tokens = u["input_tokens"].as_u64().unwrap_or(0) + self.usage.cache_read_tokens + self.usage.cache_write_tokens;
                self.usage.output_tokens = u["output_tokens"].as_u64().unwrap_or(0);
            }
            "content_block_start" => {
                let b = &v["content_block"];
                if b["type"] == "tool_use" {
                    self.calls.push(PartialCall {
                        id: b["id"].as_str().unwrap_or("").into(),
                        name: b["name"].as_str().unwrap_or("").into(),
                        ..Default::default()
                    });
                    self.index.insert(v["index"].as_u64().unwrap_or(0), self.calls.len() - 1);
                    emit(DeltaKind::ToolCall, b["name"].as_str().unwrap_or(""));
                }
            }
            "content_block_delta" => {
                let d = &v["delta"];
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("");
                        self.text.push_str(t);
                        emit(DeltaKind::Text, t);
                    }
                    "thinking_delta" => {
                        let t = d["thinking"].as_str().unwrap_or("");
                        self.thinking.push_str(t);
                        emit(DeltaKind::Thinking, t);
                    }
                    "signature_delta" => self.signature.push_str(d["signature"].as_str().unwrap_or("")),
                    "input_json_delta" => {
                        let t = d["partial_json"].as_str().unwrap_or("");
                        if let Some(&pos) = self.index.get(&v["index"].as_u64().unwrap_or(0)) {
                            self.calls[pos].args.push_str(t);
                        }
                        emit(DeltaKind::ToolCall, t);
                    }
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(o) = v["usage"]["output_tokens"].as_u64() {
                    self.usage.output_tokens = o;
                }
                if let Some(f) = v["delta"]["stop_reason"].as_str() {
                    self.finish_reason = Some(f.into());
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn gemini(&mut self, v: &Value, emit: &mut dyn FnMut(DeltaKind, &str)) -> Result<()> {
        if let Some(e) = v.get("error") {
            return Err(StreamError(e.to_string()).into());
        }
        if let Some(f) = v["candidates"][0]["finishReason"].as_str() {
            self.finish_reason = Some(f.into());
        }
        for p in v["candidates"][0]["content"]["parts"].as_array().into_iter().flatten() {
            if let Some(fc) = p.get("functionCall") {
                let name = fc["name"].as_str().unwrap_or("").to_string();
                emit(DeltaKind::ToolCall, &name);
                self.calls.push(PartialCall {
                    id: fc["id"].as_str().unwrap_or("").into(),
                    name,
                    args_value: Some(if fc["args"].is_object() { fc["args"].clone() } else { json!({}) }),
                    extra: p.get("thoughtSignature").map(|s| json!({ "thought_signature": s })),
                    ..Default::default()
                });
            } else if let Some(t) = p["text"].as_str() {
                if p["thought"].as_bool() == Some(true) {
                    self.thinking.push_str(t);
                    emit(DeltaKind::Thinking, t);
                } else {
                    self.text.push_str(t);
                    emit(DeltaKind::Text, t);
                }
            }
        }
        let u = &v["usageMetadata"];
        if u.is_object() {
            self.usage.input_tokens = u["promptTokenCount"].as_u64().unwrap_or(0);
            self.usage.output_tokens = u["candidatesTokenCount"].as_u64().unwrap_or(0) + u["thoughtsTokenCount"].as_u64().unwrap_or(0);
            self.usage.cache_read_tokens = u["cachedContentTokenCount"].as_u64().unwrap_or(0);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// リクエスト本文
// ---------------------------------------------------------------------------

fn args_object(a: &Value) -> Value {
    if a.is_object() {
        a.clone()
    } else {
        json!({})
    }
}

fn call_args(c: &ToolCall) -> String {
    match &c.arguments {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

/// as_text: ツールの結果を、どの呼び出しへの結果かを添えた user の文にする（tool 履歴を捨てるプロバイダ向け）。
/// assistant 側の tool_calls はそのまま送る。呼び出しを文にすると、モデルがその書式を真似て本当の呼び出しをしなくなる
fn openai_body(req: &LlmRequest, as_text: bool) -> Value {
    let mut msgs = vec![json!({"role": "system", "content": req.system})];
    let mut args_of: HashMap<&str, String> = HashMap::new();
    for m in req.messages {
        msgs.push(match m {
            Msg::Thinking { .. } => continue,
            Msg::Image { mime, data } => json!({"role": "user", "content": [{"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{data}")}}]}),
            Msg::User(t) => json!({"role": "user", "content": t}),
            Msg::Tool { call_id, name, content } if as_text => {
                let args = args_of.get(call_id.as_str()).cloned().unwrap_or_default();
                json!({"role": "user", "content": format!("[tool result] {name} {args} returned:\n{content}")})
            }
            Msg::Assistant { text, calls } => {
                let mut a = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) }});
                for c in calls {
                    args_of.insert(&c.id, call_args(c));
                }
                if !calls.is_empty() {
                    a["tool_calls"] = calls
                        .iter()
                        .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": call_args(c)}}))
                        .collect();
                }
                a
            }
            Msg::Tool { call_id, content, .. } => json!({"role": "tool", "tool_call_id": call_id, "content": content}),
        });
    }
    let mut body = json!({"model": req.model, "messages": msgs, "stream": true, "stream_options": {"include_usage": true}});
    if !req.tools.is_empty() {
        body["tools"] =
            req.tools.iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}})).collect();
        if req.require_tool {
            body["tool_choice"] = json!("required");
        }
    }
    body
}

/// 同じ role が連続したらブロックを結合する（Anthropic / Gemini は交互であることを要求する）
fn push_merged(out: &mut Vec<(String, Vec<Value>)>, role: &str, blocks: Vec<Value>) {
    match out.last_mut() {
        Some((r, b)) if r == role => b.extend(blocks),
        _ => out.push((role.to_string(), blocks)),
    }
}

fn anthropic_body(req: &LlmRequest, thinking: bool) -> Value {
    let mut msgs: Vec<(String, Vec<Value>)> = Vec::new();
    // Prefix Zone の末尾にあたる結合後メッセージの位置
    let mut prefix_end: Option<(usize, usize)> = None;
    for (i, m) in req.messages.iter().enumerate() {
        match m {
            Msg::User(t) => push_merged(&mut msgs, "user", vec![json!({"type": "text", "text": t})]),
            Msg::Thinking { text, signature } if thinking => {
                push_merged(&mut msgs, "assistant", vec![json!({"type": "thinking", "thinking": text, "signature": signature})])
            }
            Msg::Thinking { .. } => {}
            Msg::Image { mime, data } => push_merged(&mut msgs, "user", vec![json!({"type": "image", "source": {"type": "base64", "media_type": mime, "data": data}})]),
            Msg::Assistant { text, calls } => {
                let mut b = Vec::new();
                if !text.is_empty() || calls.is_empty() {
                    b.push(json!({"type": "text", "text": if text.is_empty() { "(no output)" } else { text }}));
                }
                for c in calls {
                    b.push(json!({"type": "tool_use", "id": c.id, "name": c.name, "input": args_object(&c.arguments)}));
                }
                push_merged(&mut msgs, "assistant", b);
            }
            Msg::Tool { call_id, content, .. } => {
                push_merged(&mut msgs, "user", vec![json!({"type": "tool_result", "tool_use_id": call_id, "content": content})])
            }
        }
        if i + 1 == req.prefix_cache_until {
            if let Some((_, b)) = msgs.last() {
                prefix_end = Some((msgs.len() - 1, b.len() - 1));
            }
        }
    }
    let mark = |msgs: &mut Vec<(String, Vec<Value>)>, i: usize, j: Option<usize>| {
        if let Some(b) = msgs.get_mut(i).and_then(|(_, b)| match j {
            Some(j) => b.get_mut(j),
            None => b.last_mut(),
        }) {
            b["cache_control"] = json!({"type": "ephemeral"});
        }
    };
    if let Some((i, j)) = prefix_end {
        mark(&mut msgs, i, Some(j));
    }
    if !msgs.is_empty() {
        let last = msgs.len() - 1;
        mark(&mut msgs, last, None);
    }
    let messages: Vec<Value> = msgs.into_iter().map(|(role, content)| json!({"role": role, "content": content})).collect();
    let mut body = json!({
        "model": req.model,
        "max_tokens": 16000,
        "stream": true,
        "system": [{"type": "text", "text": req.system, "cache_control": {"type": "ephemeral"}}],
        "messages": messages,
    });
    if !req.tools.is_empty() {
        body["tools"] = req.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.schema})).collect();
        if req.require_tool {
            body["tool_choice"] = json!({"type": "any"});
        }
    }
    body
}

fn gemini_body(req: &LlmRequest) -> Value {
    let mut msgs: Vec<(String, Vec<Value>)> = Vec::new();
    for m in req.messages {
        match m {
            Msg::User(t) => push_merged(&mut msgs, "user", vec![json!({"text": t})]),
            Msg::Thinking { .. } => {}
            Msg::Image { mime, data } => push_merged(&mut msgs, "user", vec![json!({"inlineData": {"mimeType": mime, "data": data}})]),
            Msg::Assistant { text, calls } => {
                let mut b = Vec::new();
                if !text.is_empty() || calls.is_empty() {
                    b.push(json!({"text": if text.is_empty() { "(no output)" } else { text }}));
                }
                for c in calls {
                    let mut fc = json!({"name": c.name, "args": args_object(&c.arguments)});
                    if !c.id.starts_with("call_") {
                        fc["id"] = json!(c.id);
                    }
                    let mut part = json!({"functionCall": fc});
                    if let Some(sig) = c.extra.as_ref().and_then(|e| e.get("thought_signature")) {
                        part["thoughtSignature"] = sig.clone();
                    }
                    b.push(part);
                }
                push_merged(&mut msgs, "model", b);
            }
            Msg::Tool { call_id, name, content } => {
                let mut fr = json!({"name": name, "response": {"result": content}});
                if !call_id.starts_with("call_") {
                    fr["id"] = json!(call_id);
                }
                push_merged(&mut msgs, "user", vec![json!({"functionResponse": fr})])
            }
        }
    }
    let contents: Vec<Value> = msgs.into_iter().map(|(role, parts)| json!({"role": role, "parts": parts})).collect();
    let mut body = json!({"systemInstruction": {"parts": [{"text": req.system}]}, "contents": contents});
    if !req.tools.is_empty() {
        body["tools"] = json!([{"functionDeclarations": req.tools.iter().map(|t| json!({
            "name": t.name, "description": t.description, "parametersJsonSchema": t.schema
        })).collect::<Vec<_>>()}]);
        if req.require_tool {
            body["toolConfig"] = json!({"functionCallingConfig": {"mode": "ANY"}});
        }
    }
    body
}

/// モデル一覧の応答から id を取り出し、新しい世代・上位ティアが先頭に来るよう整列する。
/// Gemini は "models/" を外し、generateContent に対応するものだけ残す
fn model_ids(kind: Kind, body: &Value) -> Vec<String> {
    let gemini = kind == Kind::Gemini;
    let list = body[if gemini { "models" } else { "data" }].as_array().cloned().unwrap_or_default();
    let mut raw: Vec<(usize, String, Option<String>)> = list
        .iter()
        .filter(|m| !gemini || m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent")))
        .filter_map(|m| {
            let id = m[if gemini { "name" } else { "id" }].as_str()?.trim_start_matches("models/").to_string();
            let ts = m["created"]
                .as_i64()
                .filter(|&n| n > 0)
                .map(|n| format!("n:{n:020}"))
                .or_else(|| m["created_at"].as_str().filter(|s| !s.is_empty()).map(|s| format!("s:{s}")));
            Some((id, ts))
        })
        .enumerate()
        .map(|(i, (id, ts))| (i, id, ts))
        .collect();

    let first_ts = raw.first().and_then(|(_, _, t)| t.as_deref());
    let varied_ts = raw.iter().any(|(_, _, t)| t.as_deref() != first_ts);

    let mut fam_order: HashMap<String, usize> = HashMap::new();
    for (_, id, _) in &raw {
        let fam = model_family(id);
        let next = fam_order.len();
        fam_order.entry(fam).or_insert(next);
    }

    raw.sort_by(|(ai, a_id, a_ts), (bi, b_id, b_ts)| {
        if varied_ts {
            let ord = b_ts.cmp(a_ts);
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        let a_fam = model_family(a_id);
        let b_fam = model_family(b_id);
        family_tier(&a_fam)
            .cmp(&family_tier(&b_fam))
            .then_with(|| fam_order.get(&a_fam).cmp(&fam_order.get(&b_fam)))
            .then_with(|| model_version_tuple(b_id).cmp(&model_version_tuple(a_id)))
            .then_with(|| model_subtier_rank(a_id).cmp(&model_subtier_rank(b_id)))
            .then_with(|| ai.cmp(bi))
    });

    raw.into_iter().map(|(_, id, _)| id).collect()
}

fn model_family(id: &str) -> String {
    let base = id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase();
    let fam: String = base.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if fam.is_empty() { base } else { fam }
}

fn family_tier(fam: &str) -> u8 {
    match fam {
        "claude" => 0,
        "gpt" => 1,
        "gemini" => 2,
        "deepseek" => 3,
        "qwen" => 4,
        "grok" => 5,
        "kimi" => 6,
        "glm" => 7,
        "minimax" => 8,
        _ => 99,
    }
}

/// パラメータ数トークン（`27b`, `550b`, `a3b`, `e4b`, `1m` など）かどうか判定する
fn is_param_size_token(tok: &str) -> bool {
    let bytes = tok.as_bytes();
    if bytes.len() < 2 || !matches!(bytes.last(), Some(b'b' | b'm' | b'k')) {
        return false;
    }
    let body = &tok[..tok.len() - 1];
    let digits = body.strip_prefix(['a', 'e']).unwrap_or(body);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// モデル名から `(major, minor, patch, date_stamp)` を抽出し、同一ファミリー内で最新世代が先に来るようにする
fn model_version_tuple(id: &str) -> (u32, u32, u32, u32) {
    #[derive(PartialEq, Eq)]
    enum State {
        Empty,
        SingleMajor,
        Done,
    }
    let base = id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase();
    let mut major = 0u32;
    let mut minor = 0u32;
    let mut patch = 0u32;
    let mut date_stamp = 0u32;
    let mut state = State::Empty;

    for tok in base.split(['-', '_', ':']) {
        if tok.is_empty() || is_param_size_token(tok) {
            continue;
        }
        if (tok.len() == 4 || tok.len() == 8) && tok.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(d) = tok.parse::<u32>() {
                if d >= 100 {
                    date_stamp = date_stamp.max(d);
                    continue;
                }
            }
        }
        if state == State::SingleMajor {
            if tok.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(v) = tok.parse::<u32>() {
                    if v < 100 {
                        minor = v;
                    }
                }
            }
            state = State::Done;
            continue;
        }
        if state == State::Empty {
            let trimmed = tok.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            let num_part: String = trimmed.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let num_part = num_part.trim_matches('.');
            if !num_part.is_empty() {
                let nums: Vec<u32> = num_part.split('.').filter_map(|p| p.parse::<u32>().ok()).collect();
                if let Some(&m0) = nums.first() {
                    if m0 < 100 {
                        major = m0;
                        if nums.len() >= 2 {
                            minor = nums[1];
                            patch = nums.get(2).copied().unwrap_or(0);
                            state = State::Done;
                        } else {
                            state = State::SingleMajor;
                        }
                    }
                }
            }
        }
    }
    (major, minor, patch, date_stamp)
}

/// 同一バージョン内でのサブティア順（上位モデル → 標準 → 軽量、非推奨タグは後ろ）
fn model_subtier_rank(id: &str) -> (u8, u8) {
    let b = id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase();
    let deprecated = u8::from(b.contains("-argon") || b.contains("deprecated"));
    let tier = if b.contains("fable") || b.contains("opus") || b.contains("astra") || b.contains("carbon") || b.contains("-max") || b.contains("-pro") {
        0
    } else if b.contains("sonnet") || b.contains("-sol") || b.contains("neon") || b.contains("-plus") {
        1
    } else if b.contains("terra") || b.contains("hydrogen") || b.contains("flash") {
        2
    } else if b.contains("haiku") || b.contains("luna") || b.contains("lite") || b.contains("mini") {
        3
    } else {
        4
    };
    (deprecated, tier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_model_lists() {
        assert_eq!(model_ids(Kind::OpenAi, &json!({"data": [{"id": "a"}, {"id": "b"}]})), ["a", "b"]);
        assert_eq!(model_ids(Kind::Anthropic, &json!({"data": [{"id": "claude-x", "type": "model"}]})), ["claude-x"]);
        let g = json!({"models": [
            {"name": "models/gemini-x", "supportedGenerationMethods": ["generateContent", "countTokens"]},
            {"name": "models/embed", "supportedGenerationMethods": ["embedContent"]}
        ]});
        assert_eq!(model_ids(Kind::Gemini, &g), ["gemini-x"]);
        assert!(model_ids(Kind::OpenAi, &json!({})).is_empty());

        let gw = json!({"data": [
            {"id": "qwen3.6-27b", "created": 1626777600},
            {"id": "qwen4-max", "created": 1626777600},
            {"id": "claude-opus-4-6", "created": 1626777600},
            {"id": "claude-opus-5", "created": 1626777600},
            {"id": "claude-opus-5-5", "created": 1626777600},
            {"id": "gpt-5.6-sol", "created": 1626777600},
            {"id": "gpt-6.2-sol", "created": 1626777600},
            {"id": "gpt-6.3-astra", "created": 1626777600},
            {"id": "gemini-3.8-flash", "created": 1626777600},
            {"id": "gemini-4-argon", "created": 1626777600},
            {"id": "gemini-4-carbon", "created": 1626777600},
            {"id": "deepseek-v4-pro-0813", "created": 1626777600},
            {"id": "deepseek-v4.1-flash-1017", "created": 1626777600},
            {"id": "deepseek-v4.1-flash-1214", "created": 1626777600},
        ]});
        assert_eq!(
            model_ids(Kind::OpenAi, &gw),
            [
                "claude-opus-5-5",
                "claude-opus-5",
                "claude-opus-4-6",
                "gpt-6.3-astra",
                "gpt-6.2-sol",
                "gpt-5.6-sol",
                "gemini-4-carbon",
                "gemini-4-argon",
                "gemini-3.8-flash",
                "deepseek-v4.1-flash-1214",
                "deepseek-v4.1-flash-1017",
                "deepseek-v4-pro-0813",
                "qwen4-max",
                "qwen3.6-27b",
            ]
        );
    }

    #[test]
    fn in_stream_error_is_a_retryable_stream_error() {
        let mut a = Acc::default();
        let e = a.openai(&json!({"error": {"message": "failed upstream; retry shortly."}}), &mut |_, _| {}).unwrap_err();
        assert!(e.downcast_ref::<StreamError>().is_some(), "{e}");
    }

    #[test]
    fn require_tool_sets_tool_choice_for_each_provider() {
        let tools = [ToolDef { name: "bash".into(), description: "d".into(), schema: json!({"type": "object"}) }];
        let mut req = LlmRequest { model: "m", system: "s", messages: &[], tools: &tools, prefix_cache_until: 0, require_tool: true };
        assert_eq!(openai_body(&req, false)["tool_choice"], "required");
        assert_eq!(anthropic_body(&req, false)["tool_choice"]["type"], "any");
        assert_eq!(gemini_body(&req)["toolConfig"]["functionCallingConfig"]["mode"], "ANY");
        req.require_tool = false;
        assert!(openai_body(&req, false).get("tool_choice").is_none());
    }

    #[test]
    fn tool_history_as_text_and_duplicate_reasoning() {
        let call = ToolCall { id: "c1".into(), name: "bash".into(), arguments: json!({"cmd": "ls"}), extra: None };
        let msgs = [
            Msg::User("go".into()),
            Msg::Assistant { text: String::new(), calls: vec![call] },
            Msg::Tool { call_id: "c1".into(), name: "bash".into(), content: "a.txt".into() },
        ];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let normal = openai_body(&req, false);
        assert_eq!(normal["messages"][3]["role"], "tool");
        assert_eq!(normal["messages"][2]["tool_calls"][0]["function"]["arguments"], r#"{"cmd":"ls"}"#);
        let text = openai_body(&req, true);
        assert_eq!(text["messages"][2], normal["messages"][2], "the model's own calls stay native so it does not imitate a text format");
        assert_eq!(text["messages"][3], json!({"role": "user", "content": "[tool result] bash {\"cmd\":\"ls\"} returned:\na.txt"}));

        // reasoning と reasoning_content の両方で同じ思考が届く。思考を本文にも入れてくる
        let r = run(
            Kind::OpenAi,
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hm\",\"reasoning_content\":\"hm\",\"content\":\"hm\"}}]}\n\ndata: [DONE]\n\n",
        );
        assert_eq!((r.thinking.as_str(), r.text.as_str()), ("hm", ""));
        assert!(!r.truncated);

        // 出力上限で切れた応答（思考の途中で終わり、ツール呼び出しが無い）
        let cut = run(
            Kind::OpenAi,
            "data: {\"choices\":[{\"delta\":{\"content\":\"Let me run the tests:\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
        );
        assert!(cut.truncated && cut.calls.is_empty());
        let mut llm = Llm::new(Kind::OpenAi, "http://x/v1", None);
        llm.max_tokens = Some(16000);
        let body: Value = serde_json::from_slice(llm.build(&req).build().unwrap().body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["max_tokens"], 16000);
    }

    fn run(kind: Kind, sse: &str) -> LlmResponse {
        let mut acc = Acc::default();
        let mut p = Sse::default();
        let mut deltas = String::new();
        // 1 バイトずつ流して分断に強いことを確認する
        for b in sse.as_bytes() {
            for (ev, data) in p.push(&[*b]) {
                if data == "[DONE]" {
                    continue;
                }
                let v: Value = serde_json::from_str(&data).unwrap();
                let mut emit = |_: DeltaKind, s: &str| deltas.push_str(s);
                match kind {
                    Kind::OpenAi => acc.openai(&v, &mut emit).unwrap(),
                    Kind::Anthropic => acc.anthropic(&ev, &v, &mut emit).unwrap(),
                    Kind::Gemini => acc.gemini(&v, &mut emit).unwrap(),
                }
            }
        }
        acc.finish()
    }

    #[test]
    fn openai_stream_with_split_tool_args_and_utf8() {
        let s = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"考\"}}]}\r\n\r\n\
                 data: {\"choices\":[{\"delta\":{\"content\":\"あい\"}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"cmd\\\":\"}}]}}]}\n\n\
                 data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"ls\\\"}\"}}]}}]}\n\n\
                 data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":3,\"prompt_tokens_details\":{\"cached_tokens\":4}}}\n\n\
                 data: [DONE]\n\n";
        let r = run(Kind::OpenAi, s);
        assert_eq!((r.text.as_str(), r.thinking.as_str()), ("あい", "考"));
        assert_eq!(r.calls, vec![ToolCall { id: "c1".into(), name: "bash".into(), arguments: json!({"cmd": "ls"}), extra: None }]);
        assert_eq!((r.usage.input_tokens, r.usage.cache_read_tokens), (10, 4));
    }

    #[test]
    fn thinking_is_replayed_with_its_signature_and_images_follow_tool_results() {
        let call = ToolCall { id: "a".into(), name: "view_image".into(), arguments: json!({"path": "/workspace/x.png"}), extra: None };
        let msgs = [
            Msg::User("look".into()),
            Msg::Thinking { text: "hmm".into(), signature: "sig".into() },
            Msg::Assistant { text: String::new(), calls: vec![call] },
            Msg::Tool { call_id: "a".into(), name: "view_image".into(), content: "shown".into() },
            Msg::Image { mime: "image/png".into(), data: "AAAA".into() },
        ];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let b = anthropic_body(&req, true);
        assert_eq!(b["messages"][1]["content"][0], json!({"type": "thinking", "thinking": "hmm", "signature": "sig"}));
        assert_eq!(b["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(b["messages"][2]["content"][1]["type"], "image");
        // 思考を使わない要求には送らない。OpenAI 互換では画像を data URL で送る
        assert_eq!(anthropic_body(&req, false)["messages"][1]["content"][0]["type"], "tool_use");
        assert!(openai_body(&req, false)["messages"].to_string().contains("data:image/png;base64,AAAA"));
        let sse = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"t\"}}\n\nevent: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"SIG\"}}\n\nevent: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":1}}\n\n";
        let r = run(Kind::Anthropic, sse);
        assert_eq!((r.thinking.as_str(), r.signature.as_str()), ("t", "SIG"));
    }

    #[test]
    fn anthropic_stream() {
        let s = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":5,\"cache_read_input_tokens\":100,\"output_tokens\":1}}}\n\n\
                 event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
                 event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"hi\"}}\n\n\
                 event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"tu1\",\"name\":\"fs_read\",\"input\":{}}}\n\n\
                 event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"a\\\"}\"}}\n\n\
                 event: message_delta\ndata: {\"type\":\"message_delta\",\"usage\":{\"output_tokens\":7}}\n\n";
        let r = run(Kind::Anthropic, s);
        assert_eq!(r.text, "hi");
        assert_eq!(r.calls[0].arguments, json!({"path": "a"}));
        assert_eq!((r.usage.input_tokens, r.usage.cache_read_tokens, r.usage.output_tokens), (105, 100, 7));
    }

    #[test]
    fn gemini_stream_keeps_thought_signature() {
        let s = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"plan\",\"thought\":true},{\"text\":\"ok\"}]}}]}\n\n\
                 data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"bash\",\"args\":{\"cmd\":\"ls\"}},\"thoughtSignature\":\"SIG\"}]}}],\"usageMetadata\":{\"promptTokenCount\":9,\"candidatesTokenCount\":2}}\n\n";
        let r = run(Kind::Gemini, s);
        assert_eq!((r.text.as_str(), r.thinking.as_str()), ("ok", "plan"));
        assert_eq!(r.calls[0].extra, Some(json!({"thought_signature": "SIG"})));
        let msgs = [Msg::User("q".into()), Msg::Assistant { text: String::new(), calls: r.calls.clone() }];
        let body = gemini_body(&LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false });
        assert_eq!(body["contents"][1]["parts"][0]["thoughtSignature"], "SIG");
    }

    #[test]
    fn anthropic_body_merges_tool_results_and_marks_cache() {
        let call = ToolCall { id: "a".into(), name: "bash".into(), arguments: json!({}), extra: None };
        let msgs = [
            Msg::User("pinned".into()),
            Msg::User("q".into()),
            Msg::Assistant { text: String::new(), calls: vec![call.clone(), ToolCall { id: "b".into(), ..call }] },
            Msg::Tool { call_id: "a".into(), name: "bash".into(), content: "1".into() },
            Msg::Tool { call_id: "b".into(), name: "bash".into(), content: "2".into() },
        ];
        let b = anthropic_body(&LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 1, require_tool: false }, false);
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m[2]["content"].as_array().unwrap().len(), 2);
        assert!(m[0]["content"][0].get("cache_control").is_some(), "prefix mark");
        assert!(m[2]["content"][1].get("cache_control").is_some(), "rolling mark");
    }

    #[tokio::test]
    async fn stalled_stream_triggers_hang_watchdog_and_recovers() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let calls_srv = calls.clone();
        let srv = tokio::spawn(async move {
            loop {
                let Ok((mut c, _)) = l.accept().await else { break };
                let n = calls_srv.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = c.read(&mut buf).await;
                    if n == 0 {
                        // ヘッダーと最初のチャンクだけ返してから黙り込ませる（ハング監視の発火を確認）
                        let _ = c.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\nc\r\n: keepalive\n\r\n").await;
                        let _ = c.flush().await;
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    } else {
                        let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"recovered\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
                        let _ = c
                            .write_all(
                                format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{sse}", sse.len())
                                    .as_bytes(),
                            )
                            .await;
                        let _ = c.flush().await;
                    }
                });
            }
        });
        let mut llm = Llm::new(Kind::OpenAi, base, None);
        llm.stream_idle_timeout = Duration::from_millis(150);
        let msgs = [Msg::User("ping".into())];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let cancel = CancellationToken::new();
        // 1 回目の complete_once はハング監視で StreamError を返し、2 回目で回復する
        let first = llm.complete_once(&req, &mut |_, _| {}, &cancel).await;
        assert!(first.is_err() && first.unwrap_err().downcast_ref::<StreamError>().is_some());
        let (second, ended) = llm.complete_once(&req, &mut |_, _| {}, &cancel).await.unwrap();
        assert!(ended && second.text == "recovered");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        srv.abort();
    }

    #[tokio::test]
    async fn reply_cut_while_thinking_is_returned_as_cut_without_resending() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let n = std::sync::Arc::new(AtomicUsize::new(0));
        let count = n.clone();
        // 思考だけを流し、finish_reason なしで [DONE]（crowllm が 30 秒で打ち切ったときの形）
        let srv = tokio::spawn(async move {
            loop {
                let Ok((mut c, _)) = l.accept().await else { break };
                count.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = c.read(&mut buf).await;
                    let sse = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"Let me plan the whole game first...\"}}]}\n\ndata: [DONE]\n\n";
                    let head = format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", sse.len());
                    let _ = c.write_all(format!("{head}{sse}").as_bytes()).await;
                });
            }
        });
        let llm = Llm::new(Kind::OpenAi, base, None);
        let msgs = [Msg::User("build it".into())];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let r = llm.complete(&req, &mut |_, _| {}, &CancellationToken::new()).await.unwrap();
        assert!(r.truncated && r.calls.is_empty() && r.text.is_empty() && !r.thinking.is_empty());
        assert_eq!(n.load(Ordering::SeqCst), 1, "sending the same request again would just think and get cut again");
        srv.abort();
    }

    #[tokio::test]
    async fn stream_cut_inside_tool_arguments_drops_the_broken_call() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        // 毎回、ツール引数の途中で終わりの合図なしに切れる（crowllm の無料枠で実際に起きる形）
        let srv = tokio::spawn(async move {
            loop {
                let Ok((mut c, _)) = l.accept().await else { break };
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = c.read(&mut buf).await;
                    let sse = "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"fs_write\",\"arguments\":\"{\\\"path\\\":\\\"a.html\\\",\\\"content\\\":\\\"<html>\"}}]}}]}\n\n";
                    let head = format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", sse.len());
                    let _ = c.write_all(format!("{head}{sse}").as_bytes()).await;
                    let _ = c.flush().await;
                });
            }
        });
        let llm = Llm::new(Kind::OpenAi, base, None);
        let msgs = [Msg::User("write it".into())];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        let r = llm.complete(&req, &mut |_, _| {}, &CancellationToken::new()).await.unwrap();
        assert!(r.truncated, "a reply that never finished is reported as cut");
        assert!(r.calls.is_empty(), "the call with half-written arguments is not executed: {:?}", r.calls);
        assert_eq!(r.finish_reason, None, "no finish reason, so the engine tells the bot it was a dropped connection, not a length limit");
        srv.abort();
    }

    #[tokio::test]
    async fn empty_replies_wait_and_retry_then_give_up() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        // 上流が断った要求を「出力 0 の正常な応答」で返すプロバイダ。ok_after 回目からは返事をする
        async fn serve(ok_after: usize) -> (String, std::sync::Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", l.local_addr().unwrap());
            let n = std::sync::Arc::new(AtomicUsize::new(0));
            let count = n.clone();
            let srv = tokio::spawn(async move {
                loop {
                    let Ok((mut c, _)) = l.accept().await else { break };
                    let i = count.fetch_add(1, Ordering::SeqCst) + 1;
                    tokio::spawn(async move {
                        let mut buf = [0u8; 4096];
                        let _ = c.read(&mut buf).await;
                        let sse = if i >= ok_after {
                            "data: {\"choices\":[{\"delta\":{\"content\":\"back\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n"
                        } else {
                            "data: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[],\"usage\":{\"prompt_tokens\":7000,\"completion_tokens\":0}}\n\ndata: [DONE]\n\n"
                        };
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", sse.len());
                        let _ = c.write_all(format!("{head}{sse}").as_bytes()).await;
                    });
                }
            });
            (base, n, srv)
        }
        let msgs = [Msg::User("go".into())];
        let req = LlmRequest { model: "m", system: "s", messages: &msgs, tools: &[], prefix_cache_until: 0, require_tool: false };
        // 6 回空のあとに戻れば、諦めずにその返事を受け取る。待っている間は状態の知らせ（Status）を流し、会話には何も足さない
        let (base, n, srv) = serve(7).await;
        let mut llm = Llm::new(Kind::OpenAi, base.clone(), None);
        llm.outage_pause = Duration::from_millis(5);
        let mut notices = vec![];
        let r = llm
            .complete(
                &req,
                &mut |k, s| {
                    if k == DeltaKind::Status {
                        notices.push(s.to_string())
                    }
                },
                &CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!((r.text.as_str(), r.truncated, n.load(Ordering::SeqCst)), ("back", false, 7));
        assert!(notices.iter().any(|s| s.starts_with("provider_down:")), "{notices:?}");
        assert!(!OUTAGES.lock().unwrap().contains_key(&format!("{base} m")), "a reply clears the outage for every bot on this provider");
        srv.abort();

        // 障害中は同じプロバイダを使うほかの Bot（別の Llm）も送らずに待ち、確かめの番を待つ
        let (base, n, srv) = serve(usize::MAX).await;
        let mut a = Llm::new(Kind::OpenAi, base.clone(), None);
        a.outage_pause = Duration::from_secs(60);
        let cancel = CancellationToken::new();
        let first = tokio::time::timeout(Duration::from_millis(300), a.complete(&req, &mut |_, _| {}, &cancel)).await;
        assert!(first.is_err(), "keeps waiting instead of giving up");
        assert_eq!(n.load(Ordering::SeqCst), 1, "one empty reply, then the provider is marked down");
        let b = Llm::new(Kind::OpenAi, base.clone(), None);
        let second = tokio::time::timeout(Duration::from_millis(300), b.complete(&req, &mut |_, _| {}, &cancel)).await;
        assert!(second.is_err());
        assert_eq!(n.load(Ordering::SeqCst), 1, "another bot on the same provider does not send while it is down");
        // 別のモデルは障害の巻き添えにならない（上流の障害はモデル単位で起きる）
        let other = LlmRequest { model: "other", ..req };
        let third = tokio::time::timeout(Duration::from_millis(300), b.complete(&other, &mut |_, _| {}, &cancel)).await;
        assert!(third.is_err());
        assert_eq!(n.load(Ordering::SeqCst), 2, "a bot on another model of the same provider still sends");
        OUTAGES.lock().unwrap().retain(|k, _| !k.starts_with(&base));
        srv.abort();
    }
}
