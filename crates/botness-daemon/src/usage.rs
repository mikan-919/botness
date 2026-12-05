//! LLM の使用量と費用（GetUsage）

use anyhow::Result;
use botness_core::config::{self, Home};
use botness_core::store::{now_ms, Store};
use botness_protocol::DaemonToTui;

pub fn report(home: &Home, store: &Store, days: u32, tz_offset_min: i32) -> Result<DaemonToTui> {
    let days = days.clamp(1, 366) as i64;
    // 今日（tz_offset_min の暦日）の 0 時から days - 1 日前まで
    let day_ms = 86_400_000;
    let off = tz_offset_min as i64 * 60_000;
    let today = (now_ms() + off).div_euclid(day_ms) * day_ms - off;
    let mut rows = store.with(|db| db.usage_by_day(today - (days - 1) * day_ms, tz_offset_min))?;
    // 値段は毎回読む（config.toml を書き換えたらすぐ効く）。読めなければトークン数だけ返す
    let prices = config::load_global(home).map(|g| g.prices).unwrap_or_default();
    for r in &mut rows {
        r.cost_usd = prices.get(&r.model).map(|p| p.cost(r.input_tokens, r.output_tokens, r.cache_read_tokens, r.cache_write_tokens));
    }
    Ok(DaemonToTui::Usage { rows })
}
