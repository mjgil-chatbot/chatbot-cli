//! Client-side rate limiting for OpenRouter free (`:free`) models.
//!
//! Per OpenRouter's limits docs (https://openrouter.ai/docs/api-reference/limits):
//! free models allow 20 requests/minute and 50 requests/UTC-day (1000 once
//! >= ~$10 of credits were ever purchased). `GET /api/v1/key` reports the daily
//! counter as `data.free_model_daily_requests {used, limit}`; the per-minute
//! counter is not reported. Failed requests count against the daily cap, so
//! every attempt is recorded.
//!
//! The CLI runs as one process per prompt, so attempt timestamps are persisted
//! to a small JSON file and combined with the server-reported daily counter.

use chatbot_provider_api::ProviderError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FREE_PER_MINUTE: usize = 20;
pub const FREE_PER_DAY_DEFAULT: u64 = 50;
const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 86_400_000;
const MAX_HEADER_WAIT_MS: i64 = 120_000;

/// Returns `true` for model IDs subject to the free-model quota.
pub fn is_free_model(id: &str) -> bool {
    id.ends_with(":free") || id == "openrouter/free"
}

/// Daily quota snapshot from `GET /api/v1/key`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DailyQuota {
    pub used: u64,
    pub limit: u64,
}

/// Parse `data.free_model_daily_requests` from a `/api/v1/key` body.
pub fn parse_key_quota(body: &str) -> Option<DailyQuota> {
    let v: Value = serde_json::from_str(body).ok()?;
    let f = v.get("data")?.get("free_model_daily_requests")?;
    Some(DailyQuota {
        used: f.get("used")?.as_u64()?,
        limit: f.get("limit")?.as_u64()?,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitKind {
    PerMinute,
    PerDay,
    /// Upstream provider congestion rather than an account cap.
    Upstream,
}

/// Classify a 429 error body.
pub fn classify_429(body: &str) -> RateLimitKind {
    if body.contains("free-models-per-day") {
        RateLimitKind::PerDay
    } else if body.contains("free-models-per-min") {
        RateLimitKind::PerMinute
    } else {
        RateLimitKind::Upstream
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    Retry,
    DailyExhausted,
    Fail,
}

/// Decide whether an OpenRouter error should be retried, treated as daily exhaustion, or failed.
pub fn classify_openrouter_error(err: &ProviderError) -> ErrorAction {
    match err {
        ProviderError::Auth(_) | ProviderError::Capability(_) | ProviderError::Resume(_) => {
            ErrorAction::Fail
        }
        ProviderError::Transport(msg) => {
            if classify_429(msg) == RateLimitKind::PerDay {
                return ErrorAction::DailyExhausted;
            }
            let lower = msg.to_ascii_lowercase();
            // Permanent client/billing errors won't resolve by retrying.
            if lower.starts_with("http error: 400 ")
                || lower.starts_with("http error: 402 ")
                || lower.starts_with("http error: 403 ")
                || lower.starts_with("http error: 404 ")
                || lower.starts_with("http error: 422 ")
            {
                return ErrorAction::Fail;
            }
            ErrorAction::Retry
        }
        ProviderError::Adapter(msg) => {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("timed out")
                || lower.contains("connection reset")
                || lower.contains("connection closed")
                || lower.contains("unexpected eof")
                || lower.contains("incomplete message")
                || lower.contains("broken pipe")
            {
                ErrorAction::Retry
            } else {
                ErrorAction::Fail
            }
        }
    }
}

/// Parse `[retry_after_ms=...]` or a short `[reset_ms=...]` hint from an error message.
pub fn parse_retry_delay(msg: &str, now_ms: i64) -> Option<Duration> {
    if let Some(ms) = extract_bracket_number(msg, "[retry_after_ms=") {
        if ms > 0 {
            return Some(Duration::from_millis(
                (ms as u64).min(MAX_HEADER_WAIT_MS as u64),
            ));
        }
    }
    if let Some(reset_ms) = extract_bracket_number(msg, "[reset_ms=") {
        let delta = reset_ms - now_ms;
        if (1..=MAX_HEADER_WAIT_MS).contains(&delta) {
            return Some(Duration::from_millis(delta as u64));
        }
    }
    None
}

fn extract_bracket_number(text: &str, prefix: &str) -> Option<i64> {
    let start = text.find(prefix)? + prefix.len();
    let rest = &text[start..];
    let end = rest.find(']')?;
    rest[..end].trim().parse::<i64>().ok()
}

/// Exponential backoff delay capped at `max`.
pub fn backoff_for_attempt(attempt: u32, base: Duration, max: Duration) -> Duration {
    let shift = attempt.min(16);
    let factor = 1u32.checked_shl(shift).unwrap_or(u32::MAX);
    base.saturating_mul(factor).min(max)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Wait(Duration),
    /// Daily cap reached; resets at this epoch-ms (00:00 UTC).
    DailyExhausted {
        resets_at_ms: i64,
    },
}

/// Persisted attempt log (epoch ms), pruned to the current UTC day.
#[derive(Debug, Default, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct AttemptLog {
    pub attempts: Vec<i64>,
    #[serde(default)]
    pub known_daily_limit: Option<u64>,
}

pub fn day_start(now_ms: i64) -> i64 {
    now_ms - now_ms.rem_euclid(DAY_MS)
}

pub fn next_day_reset_ms(now_ms: i64) -> i64 {
    day_start(now_ms) + DAY_MS
}

impl AttemptLog {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string(self) {
            let _ = std::fs::write(path, s);
        }
    }

    fn prune(&mut self, now_ms: i64) {
        let start = day_start(now_ms);
        self.attempts.retain(|t| *t >= start);
    }

    /// Decide whether a free request may be sent now. When `server_quota` is known,
    /// its `used` and `limit` are authoritative and `known_daily_limit` is cached.
    pub fn check(&mut self, now_ms: i64, server_quota: Option<DailyQuota>) -> Decision {
        self.prune(now_ms);
        if let Some(q) = server_quota {
            self.known_daily_limit = Some(q.limit);
        }
        let limit = server_quota
            .map(|q| q.limit)
            .or(self.known_daily_limit)
            .unwrap_or(FREE_PER_DAY_DEFAULT);
        let used = server_quota.map_or(self.attempts.len() as u64, |q| q.used);
        if used >= limit {
            return Decision::DailyExhausted {
                resets_at_ms: next_day_reset_ms(now_ms),
            };
        }
        let recent: Vec<i64> = self
            .attempts
            .iter()
            .copied()
            .filter(|t| *t <= now_ms && now_ms - *t < MINUTE_MS)
            .collect();
        if recent.len() >= FREE_PER_MINUTE {
            let oldest = *recent.iter().min().expect("non-empty");
            return Decision::Wait(Duration::from_millis(
                (oldest + MINUTE_MS - now_ms).max(0) as u64
            ));
        }
        Decision::Allow
    }

    pub fn record(&mut self, now_ms: i64) {
        self.prune(now_ms);
        self.attempts.push(now_ms);
    }
}

/// Default state file: `$CHATBOT_OPENROUTER_RATE_FILE` or
/// `~/.chatbot/openrouter_free_rate.json`.
pub fn default_state_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CHATBOT_OPENROUTER_RATE_FILE") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".chatbot/openrouter_free_rate.json"))
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_800_000_000_000 - (1_800_000_000_000 % DAY_MS) + 1000;

    #[test]
    fn detects_free_models() {
        assert!(is_free_model("google/gemma-4-31b-it:free"));
        assert!(is_free_model("openrouter/free"));
        assert!(!is_free_model("openai/gpt-5"));
    }

    #[test]
    fn parses_documented_key_shape() {
        let body =
            r#"{"data":{"label":"x","free_model_daily_requests":{"used":1004,"limit":1000}}}"#;
        assert_eq!(
            parse_key_quota(body),
            Some(DailyQuota {
                used: 1004,
                limit: 1000
            })
        );
        assert_eq!(parse_key_quota("{}"), None);
        assert_eq!(parse_key_quota("not json"), None);
    }

    #[test]
    fn classifies_429() {
        assert_eq!(
            classify_429("Rate limit exceeded: free-models-per-day"),
            RateLimitKind::PerDay
        );
        assert_eq!(
            classify_429("Rate limit exceeded: free-models-per-min"),
            RateLimitKind::PerMinute
        );
        assert_eq!(
            classify_429("Provider returned error"),
            RateLimitKind::Upstream
        );
    }

    #[test]
    fn future_timestamps_do_not_count_toward_the_minute_window() {
        let mut log = AttemptLog::default();
        for i in 0..FREE_PER_MINUTE as i64 {
            log.record(T0 + 60_000 + i * 100);
        }
        assert_eq!(log.check(T0 + 1_000, None), Decision::Allow);
    }

    #[test]
    fn minute_window_waits_then_allows() {
        let mut log = AttemptLog::default();
        for i in 0..FREE_PER_MINUTE as i64 {
            log.record(T0 + i * 100);
        }
        assert_eq!(
            log.check(T0 + 5_000, None),
            Decision::Wait(Duration::from_millis(55_000))
        );
        assert_eq!(log.check(T0 + 60_000, None), Decision::Allow);
    }

    #[test]
    fn daily_cap_uses_local_default_and_rolls_over() {
        let mut log = AttemptLog::default();
        for i in 0..FREE_PER_DAY_DEFAULT as i64 {
            log.record(T0 + i * 61_000 / 10);
        }
        let reset = T0 - 1000 + DAY_MS;
        let now = T0 + 400_000;
        assert_eq!(
            log.check(now, None),
            Decision::DailyExhausted {
                resets_at_ms: reset
            }
        );
        assert_eq!(log.check(reset, None), Decision::Allow);
    }

    #[test]
    fn server_quota_overrides_local_count() {
        let mut log = AttemptLog::default();
        let q = DailyQuota {
            used: 1000,
            limit: 1000,
        };
        assert!(matches!(
            log.check(T0, Some(q)),
            Decision::DailyExhausted { .. }
        ));
        let q = DailyQuota {
            used: 60,
            limit: 1000,
        };
        assert_eq!(log.check(T0, Some(q)), Decision::Allow);
    }

    #[test]
    fn log_roundtrips_through_file() {
        let path = std::env::temp_dir().join(format!("or-rate-{}.json", std::process::id()));
        let mut log = AttemptLog::default();
        log.record(T0);
        log.save(&path);
        assert_eq!(AttemptLog::load(&path), log);
        let _ = std::fs::remove_file(&path);
        assert_eq!(AttemptLog::load(&path), AttemptLog::default());
    }

    #[test]
    fn cached_daily_limit_survives_missing_server_quota() {
        let mut log = AttemptLog::default();
        for i in 0..60 {
            log.record(T0 + i * 3_500);
        }
        let q = DailyQuota {
            used: 60,
            limit: 1000,
        };
        assert_eq!(log.check(T0 + 250_000, Some(q)), Decision::Allow);
        // If /key temporarily fails afterward, the learned 1000/day ceiling stays in effect.
        assert_eq!(log.check(T0 + 250_000, None), Decision::Allow);
    }

    #[test]
    fn parses_retry_delay_hints() {
        assert_eq!(
            parse_retry_delay("Rate limit exceeded [retry_after_ms=3000]", T0),
            Some(Duration::from_millis(3000))
        );
        assert_eq!(
            parse_retry_delay(
                "Rate limit exceeded [reset_ms=1800000006000]",
                1_800_000_001_000
            ),
            Some(Duration::from_millis(5000))
        );
        // Ignore multi-hour midnight resets when parsing per-minute hints.
        assert_eq!(
            parse_retry_delay(
                "Rate limit exceeded [reset_ms=1800040000000]",
                1_800_000_001_000
            ),
            None
        );
    }

    #[test]
    fn classifies_retryable_vs_terminal_errors() {
        assert_eq!(
            classify_openrouter_error(&ProviderError::Transport(
                "Rate limit exceeded: free-models-per-min".into()
            )),
            ErrorAction::Retry
        );
        assert_eq!(
            classify_openrouter_error(&ProviderError::Transport(
                "Rate limit exceeded: free-models-per-day".into()
            )),
            ErrorAction::DailyExhausted
        );
        assert_eq!(
            classify_openrouter_error(&ProviderError::Transport(
                "HTTP error: 400 Bad Request - body: bad".into()
            )),
            ErrorAction::Fail
        );
        assert_eq!(
            classify_openrouter_error(&ProviderError::Auth("Invalid API key".into())),
            ErrorAction::Fail
        );
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let base = Duration::from_secs(2);
        let max = Duration::from_secs(60);
        assert_eq!(backoff_for_attempt(0, base, max), Duration::from_secs(2));
        assert_eq!(backoff_for_attempt(1, base, max), Duration::from_secs(4));
        assert_eq!(backoff_for_attempt(4, base, max), Duration::from_secs(32));
        assert_eq!(backoff_for_attempt(5, base, max), Duration::from_secs(60));
        assert_eq!(backoff_for_attempt(20, base, max), Duration::from_secs(60));
    }
}
