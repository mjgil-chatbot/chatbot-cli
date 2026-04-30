use async_trait::async_trait;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::provider::ModelProvider;
use chatbot_provider_api::{ChatRequest, ChatResponse, ProviderError, StreamingResponse};

use super::openai_compatible::OpenAiCompatibleProvider;
use super::openrouter_rate_limit::{
    backoff_for_attempt, classify_openrouter_error, default_state_path, is_free_model,
    next_day_reset_ms, now_ms, parse_key_quota, parse_retry_delay, AttemptLog, DailyQuota,
    Decision, ErrorAction,
};

const DEFAULT_RETRY_BASE: Duration = Duration::from_secs(2);
const DEFAULT_RETRY_MAX: Duration = Duration::from_secs(60);

pub struct OpenRouterProvider {
    inner: OpenAiCompatibleProvider,
    /// Attempt-log file; `None` disables free-model rate limiting.
    rate_state: Option<PathBuf>,
    /// Whether to consult `GET /key` for the server-side daily counter.
    sync_quota: bool,
    retry_base_delay: Duration,
    retry_max_delay: Duration,
}

impl OpenRouterProvider {
    pub fn new(api_key: String) -> Self {
        let base_url = "https://openrouter.ai/api/v1".to_string();
        let mut headers = HashMap::new();
        headers.insert(
            "HTTP-Referer".to_string(),
            "https://chatbot-cli.github.io".to_string(),
        );
        headers.insert("X-Title".to_string(), "chatbot-cli".to_string());

        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url).with_headers(headers),
            rate_state: default_state_path(),
            sync_quota: true,
            retry_base_delay: DEFAULT_RETRY_BASE,
            retry_max_delay: DEFAULT_RETRY_MAX,
        }
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            inner: OpenAiCompatibleProvider::new(api_key, base_url),
            rate_state: default_state_path(),
            sync_quota: true,
            retry_base_delay: DEFAULT_RETRY_BASE,
            retry_max_delay: DEFAULT_RETRY_MAX,
        }
    }

    /// Use a specific attempt-log file for free-model rate limiting.
    pub fn with_rate_state_path(mut self, path: PathBuf) -> Self {
        self.rate_state = Some(path);
        self
    }

    /// Enable or disable the `GET /key` daily-counter sync.
    pub fn with_quota_sync(mut self, enabled: bool) -> Self {
        self.sync_quota = enabled;
        self
    }

    /// Override retry backoff bounds (primarily for tests).
    pub fn with_retry_delays(mut self, base: Duration, max: Duration) -> Self {
        self.retry_base_delay = base;
        self.retry_max_delay = max;
        self
    }

    /// Fetch `free_model_daily_requests` from `GET {base}/key`; failures are ignored.
    async fn fetch_quota(&self) -> Option<DailyQuota> {
        let url = format!("{}/key", self.inner.base_url().trim_end_matches('/'));
        let resp = reqwest::Client::new()
            .get(url)
            .bearer_auth(self.inner.api_key())
            .timeout(Duration::from_secs(5))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        parse_key_quota(&resp.text().await.ok()?)
    }

    fn daily_exhausted_error(resets_at_ms: i64) -> ProviderError {
        ProviderError::Capability(format!(
            "OpenRouter free-model daily request limit reached; resets at 00:00 UTC (epoch ms {resets_at_ms})"
        ))
    }

    /// Enforce free-model limits before dispatch and record the attempt.
    async fn gate(&self, model: &str) -> Result<(), ProviderError> {
        let Some(path) = self.rate_state.as_ref().filter(|_| is_free_model(model)) else {
            return Ok(());
        };
        loop {
            let quota = if self.sync_quota {
                self.fetch_quota().await
            } else {
                None
            };
            let now = now_ms();
            let mut log = AttemptLog::load(path);
            match log.check(now, quota) {
                Decision::Allow => {
                    // Failed attempts also count toward OpenRouter's daily allowance.
                    log.record(now_ms());
                    log.save(path);
                    return Ok(());
                }
                Decision::Wait(wait) => {
                    // Persist any newly learned `known_daily_limit` before sleeping.
                    log.save(path);
                    let capped = wait.min(self.retry_max_delay.max(wait));
                    tracing::warn!("OpenRouter free-model per-minute limit; waiting {capped:?}");
                    tokio::time::sleep(capped).await;
                }
                Decision::DailyExhausted { resets_at_ms } => {
                    log.save(path);
                    return Err(Self::daily_exhausted_error(resets_at_ms));
                }
            }
        }
    }

    /// Run `op` with OpenRouter rate-limit/transport retries until daily quota runs out.
    async fn execute_with_retry<T, F, Fut>(
        &self,
        model: &str,
        mut op: F,
    ) -> Result<T, ProviderError>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<T, ProviderError>>,
    {
        let mut attempt = 0u32;
        loop {
            self.gate(model).await?;
            match op().await {
                Ok(value) => return Ok(value),
                Err(err) => match classify_openrouter_error(&err) {
                    ErrorAction::DailyExhausted => {
                        return Err(Self::daily_exhausted_error(next_day_reset_ms(now_ms())));
                    }
                    ErrorAction::Fail => return Err(err),
                    ErrorAction::Retry => {
                        if is_free_model(model) && self.sync_quota {
                            if let Some(quota) = self.fetch_quota().await {
                                if let Some(path) = &self.rate_state {
                                    let mut log = AttemptLog::load(path);
                                    log.known_daily_limit = Some(quota.limit);
                                    log.save(path);
                                }
                                if quota.used >= quota.limit {
                                    return Err(Self::daily_exhausted_error(next_day_reset_ms(
                                        now_ms(),
                                    )));
                                }
                            }
                        }
                        let now = now_ms();
                        let delay = parse_retry_delay(&err.to_string(), now)
                            .map(|d| d.min(self.retry_max_delay))
                            .unwrap_or_else(|| {
                                backoff_for_attempt(
                                    attempt,
                                    self.retry_base_delay,
                                    self.retry_max_delay,
                                )
                            });
                        attempt = attempt.saturating_add(1);
                        tracing::warn!(
                            "OpenRouter attempt {} failed ({}); retrying in {:?}",
                            attempt,
                            err,
                            delay
                        );
                        tokio::time::sleep(delay).await;
                    }
                },
            }
        }
    }
}

#[async_trait]
impl ModelProvider for OpenRouterProvider {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.execute_with_retry(&request.model, || self.inner.chat(request.clone()))
            .await
    }

    async fn streaming_chat(
        &self,
        request: ChatRequest,
    ) -> Result<StreamingResponse, ProviderError> {
        self.execute_with_retry(&request.model, || {
            self.inner.streaming_chat(request.clone())
        })
        .await
    }

    async fn count_tokens(&self, text: &str) -> Result<usize, ProviderError> {
        self.inner.count_tokens(text).await
    }

    fn provider_name(&self) -> &str {
        "openrouter"
    }

    fn supports_structured_output(&self) -> bool {
        true
    }

    fn supports_streaming(&self) -> bool {
        false
    }

    fn supports_tool_calls(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openrouter_provider_name() {
        let provider = OpenRouterProvider::new("sk-test".to_string());
        assert_eq!(provider.provider_name(), "openrouter");
    }

    #[test]
    fn test_openrouter_supports_structured_output() {
        let provider = OpenRouterProvider::new("sk-test".to_string());
        assert!(provider.supports_structured_output());
    }

    #[test]
    fn test_openrouter_supports_tool_calls() {
        let provider = OpenRouterProvider::new("sk-test".to_string());
        assert!(provider.supports_tool_calls());
    }

    #[test]
    fn test_openrouter_with_custom_base_url() {
        let provider = OpenRouterProvider::with_base_url(
            "sk-test".to_string(),
            "https://custom.openrouter.ai/api/v1".to_string(),
        );
        assert_eq!(provider.provider_name(), "openrouter");
    }

    fn request_for(model: &str) -> ChatRequest {
        ChatRequest {
            model: model.to_string(),
            messages: vec![],
            temperature: None,
            max_tokens: None,
            tools: None,
        }
    }

    fn temp_state(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("or-gate-{name}-{}.json", std::process::id()))
    }

    #[tokio::test]
    async fn free_model_blocked_locally_when_daily_cap_reached() {
        let path = temp_state("daily");
        let mut log = AttemptLog::default();
        // Spread over >1 minute-windows is unnecessary: daily is checked first.
        for _ in 0..50 {
            log.record(now_ms());
        }
        log.save(&path);
        let provider = OpenRouterProvider::with_base_url(
            "sk-test".to_string(),
            "http://127.0.0.1:1/api/v1".to_string(),
        )
        .with_rate_state_path(path.clone())
        .with_quota_sync(false);
        let err = provider
            .chat(request_for("google/gemma:free"))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("daily request limit"), "{err}");
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn paid_model_is_not_gated_and_attempts_not_recorded() {
        let path = temp_state("paid");
        let provider = OpenRouterProvider::with_base_url(
            "sk-test".to_string(),
            "http://127.0.0.1:1/api/v1".to_string(),
        )
        .with_rate_state_path(path.clone())
        .with_quota_sync(false);
        let _ = provider.chat(request_for("openai/gpt-5")).await; // network error expected
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn free_model_attempt_recorded_even_when_request_fails() {
        let path = temp_state("record");
        let _ = std::fs::remove_file(&path);
        let provider = OpenRouterProvider::with_base_url(
            "sk-test".to_string(),
            "http://127.0.0.1:1/api/v1".to_string(),
        )
        .with_rate_state_path(path.clone())
        .with_quota_sync(false);
        assert!(provider.chat(request_for("a/b:free")).await.is_err());
        assert_eq!(AttemptLog::load(&path).attempts.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    async fn spawn_mock_openrouter(
        responses: Vec<(&'static str, String)>,
        key_body: String,
    ) -> (String, tokio::task::JoinHandle<usize>) {
        use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}/api/v1", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move {
            let mut chat_calls = 0usize;
            let mut idx = 0usize;
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let mut stream = BufReader::new(stream);
                let mut lines = (&mut stream).lines();
                let Some(request_line) = lines.next_line().await.unwrap() else {
                    continue;
                };
                let mut content_length = 0usize;
                while let Some(header) = lines.next_line().await.unwrap() {
                    if header.is_empty() {
                        break;
                    }
                    let lower = header.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        content_length = value.trim().parse().unwrap_or(0);
                    }
                }
                if content_length > 0 {
                    let mut buf = vec![0u8; content_length];
                    lines.into_inner().read_exact(&mut buf).await.unwrap();
                }

                if request_line.starts_with("GET /api/v1/key ") {
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        key_body.len(),
                        key_body
                    );
                    stream.write_all(resp.as_bytes()).await.unwrap();
                } else {
                    chat_calls += 1;
                    let (status, body) = responses
                        .get(idx)
                        .cloned()
                        .unwrap_or_else(|| responses.last().cloned().unwrap());
                    idx += 1;
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    stream.write_all(resp.as_bytes()).await.unwrap();
                    if status.starts_with("200")
                        || body.contains("free-models-per-day")
                        || chat_calls >= responses.len()
                    {
                        if status.starts_with("200") && !body.contains("\"error\"") {
                            break;
                        }
                    }
                }
            }
            chat_calls
        });
        (base_url, handle)
    }

    #[tokio::test]
    async fn retries_429_rate_limits_beyond_normal_caps_until_success() {
        let path = temp_state("retry-429-until-ok");
        let _ = std::fs::remove_file(&path);
        let mut responses = vec![
            (
                "429 Too Many Requests",
                r#"{"error":{"code":429,"message":"Rate limit exceeded: free-models-per-min"}}"#
                    .to_string(),
            );
            6
        ];
        responses.push((
            "429 Too Many Requests",
            r#"{"error":{"code":429,"message":"Provider returned error"}}"#.to_string(),
        ));
        responses.push((
            "200 OK",
            r#"{"choices":[{"message":{"content":"ok"}}]}"#.to_string(),
        ));
        let key_body =
            r#"{"data":{"free_model_daily_requests":{"used":94,"limit":1000}}}"#.to_string();
        let (base_url, server) = spawn_mock_openrouter(responses, key_body).await;

        let provider = OpenRouterProvider::with_base_url("sk-test".to_string(), base_url)
            .with_rate_state_path(path.clone())
            .with_retry_delays(Duration::from_millis(5), Duration::from_millis(10));

        let resp = tokio::time::timeout(
            Duration::from_secs(5),
            provider.chat(request_for("particle-ai/particle-1:free")),
        )
        .await
        .expect("should finish")
        .expect("should keep retrying 429s until 200 OK");
        assert_eq!(resp.choices[0].message.content, "ok");
        assert_eq!(server.await.unwrap(), 8);
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn stops_immediately_when_429_reports_daily_quota_exhausted() {
        let path = temp_state("daily-429-stop");
        let _ = std::fs::remove_file(&path);
        let responses = vec![
            (
                "429 Too Many Requests",
                r#"{"error":{"code":429,"message":"Rate limit exceeded: free-models-per-day"}}"#
                    .to_string(),
            ),
            (
                "200 OK",
                r#"{"choices":[{"message":{"content":"should not retry"}}]}"#.to_string(),
            ),
        ];
        let key_body =
            r#"{"data":{"free_model_daily_requests":{"used":999,"limit":1000}}}"#.to_string();
        let (base_url, server) = spawn_mock_openrouter(responses, key_body).await;

        let provider = OpenRouterProvider::with_base_url("sk-test".to_string(), base_url)
            .with_rate_state_path(path.clone())
            .with_retry_delays(Duration::from_millis(5), Duration::from_millis(10));

        let err = provider
            .chat(request_for("particle-ai/particle-1:free"))
            .await
            .unwrap_err();
        let msg = err.to_string().to_ascii_lowercase();
        assert!(
            msg.contains("daily") || msg.contains("free-models-per-day"),
            "{err}"
        );
        server.abort();
        let _ = std::fs::remove_file(&path);
    }
}
