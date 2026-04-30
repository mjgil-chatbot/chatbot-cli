use std::{
    fs::{self, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use anyhow::Context;
use chatbot_provider_api::ProviderError;
use reqwest::{header, Response, Url};
use serde::{Deserialize, Serialize};

use crate::openrouter_rate_limit::{backoff_for_attempt, now_ms};

const MAX_WAIT: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub(crate) struct NvidiaRateLimit {
    path: Option<PathBuf>,
    requests_per_minute: u32,
    max_retries: u32,
}

impl NvidiaRateLimit {
    pub(crate) fn for_base_url(base_url: &str) -> Option<Self> {
        if Url::parse(base_url).ok()?.host_str()? != "integrate.api.nvidia.com" {
            return None;
        }
        let path = std::env::var_os("CHATBOT_NVIDIA_RATE_FILE")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("RUST_CHATBOT_DATA_DIR")
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME")
                            .map(|home| PathBuf::from(home).join(".rust-chatbot"))
                    })
                    .map(|root| root.join(".nvidia/rate-limit.json"))
            });
        Some(Self {
            path,
            requests_per_minute: env_number("CHATBOT_NVIDIA_REQUESTS_PER_MINUTE", 40),
            max_retries: env_number("CHATBOT_NVIDIA_MAX_RATE_LIMIT_RETRIES", 3),
        })
    }

    pub(crate) async fn wait_for_request(&self) -> Result<(), ProviderError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let interval = u64::from(self.requests_per_minute);
        let spacing_ms = if interval == 0 {
            0
        } else {
            60_000_u64.div_ceil(interval)
        };
        loop {
            let path = path.clone();
            let wait = tokio::task::spawn_blocking(move || reserve(&path, spacing_ms))
                .await
                .context("read NVIDIA rate state")
                .and_then(|result| result)
                .map_err(rate_state_error)?;
            if wait.is_zero() {
                return Ok(());
            }
            if wait > MAX_WAIT {
                return Err(ProviderError::Transport(format!(
                    "NVIDIA rate limit exceeded. Retry in {} seconds.",
                    wait.as_millis().div_ceil(1000)
                )));
            }
            tracing::debug!(?wait, "Waiting for the NVIDIA request limit");
            tokio::time::sleep(wait).await;
        }
    }

    pub(crate) async fn record_throttle(
        &self,
        response: &Response,
        retries: u32,
    ) -> Result<Option<Duration>, ProviderError> {
        let delay = response
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_after(value, SystemTime::now()))
            .unwrap_or_else(|| {
                backoff_for_attempt(retries, Duration::from_secs(2), Duration::from_secs(30))
            });
        if let Some(path) = self.path.clone() {
            tokio::task::spawn_blocking(move || {
                update_state(&path, |state, now| {
                    let until =
                        now.saturating_add(delay.as_millis().min(u128::from(u64::MAX)) as u64);
                    state.cooldown_until_ms = state.cooldown_until_ms.max(until);
                    ((), true)
                })
            })
            .await
            .context("save NVIDIA cooldown")
            .and_then(|result| result)
            .map_err(rate_state_error)?;
        }
        Ok((retries < self.max_retries && delay <= MAX_WAIT).then_some(delay))
    }

    #[cfg(test)]
    pub(crate) fn for_test(path: PathBuf, requests_per_minute: u32, max_retries: u32) -> Self {
        Self {
            path: Some(path),
            requests_per_minute,
            max_retries,
        }
    }
}

fn env_number(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let timestamp = httpdate::parse_http_date(value).ok()?;
    Some(timestamp.duration_since(now).unwrap_or_default())
}

fn rate_state_error(error: anyhow::Error) -> ProviderError {
    ProviderError::Transport(format!(
        "NVIDIA request limits could not be enforced: {error:#}"
    ))
}

#[derive(Default, Serialize, Deserialize)]
struct RateState {
    last_request_ms: u64,
    cooldown_until_ms: u64,
}

fn reserve(path: &Path, spacing_ms: u64) -> anyhow::Result<Duration> {
    update_state(path, |state, now| {
        let next = state
            .cooldown_until_ms
            .max(state.last_request_ms.saturating_add(spacing_ms));
        if next > now {
            return (Duration::from_millis(next - now), false);
        }
        state.last_request_ms = now;
        (Duration::ZERO, true)
    })
}

fn update_state<T>(
    path: &Path,
    update: impl FnOnce(&mut RateState, u64) -> (T, bool),
) -> anyhow::Result<T> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_added_extension("lock"))?;
    lock.lock()?;
    let mut state = match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("decode NVIDIA rate state")?,
        Err(error) if error.kind() == ErrorKind::NotFound => RateState::default(),
        Err(error) => return Err(error.into()),
    };
    let (outcome, changed) = update(&mut state, now_ms() as u64);
    if changed {
        let temporary = path.with_added_extension("tmp");
        fs::write(&temporary, serde_json::to_vec(&state)?)?;
        fs::rename(temporary, path)?;
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_rate_state_spaces_concurrent_requests() {
        let path = std::env::temp_dir().join(format!(
            "chatbot-nvidia-spacing-{}.json",
            std::process::id()
        ));
        let waits = std::thread::scope(|scope| {
            let requests: Vec<_> = (0..4)
                .map(|_| scope.spawn(|| reserve(&path, 60_000).unwrap()))
                .collect();
            requests
                .into_iter()
                .map(|request| request.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(waits.iter().filter(|wait| wait.is_zero()).count(), 1);
        assert!(waits
            .into_iter()
            .all(|wait| wait <= Duration::from_secs(60)));
        fs::remove_file(&path).unwrap();
        fs::remove_file(path.with_added_extension("lock")).unwrap();
    }

    #[test]
    fn retry_after_accepts_seconds_and_http_dates() {
        let now = httpdate::parse_http_date("Fri, 31 Dec 1999 23:59:50 GMT").unwrap();
        assert_eq!(retry_after(" 3 ", now), Some(Duration::from_secs(3)));
        assert_eq!(
            retry_after("Fri, 31 Dec 1999 23:59:59 GMT", now),
            Some(Duration::from_secs(9))
        );
    }

    #[test]
    fn nvidia_limit_is_only_enabled_for_the_hosted_endpoint() {
        assert!(NvidiaRateLimit::for_base_url("https://integrate.api.nvidia.com/v1").is_some());
        assert!(
            NvidiaRateLimit::for_base_url("https://example.com/integrate.api.nvidia.com").is_none()
        );
    }
}
