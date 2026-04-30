use crate::config::LoggingConfig;
use crate::error::{Error, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use tracing_subscriber::{
    fmt::{self, format::FmtSpan},
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter,
};

static LOGGING_INITIALIZED: AtomicBool = AtomicBool::new(false);

pub fn init_logging(config: &LoggingConfig) -> Result<()> {
    if LOGGING_INITIALIZED.swap(true, Ordering::SeqCst) {
        tracing::warn!("Logging already initialized, skipping");
        return Ok(());
    }

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.level));

    let subscriber = tracing_subscriber::registry().with(filter).with(
        fmt::layer()
            .with_target(true)
            .with_thread_ids(true)
            .with_file(true)
            .with_line_number(true)
            .with_span_events(FmtSpan::CLOSE),
    );

    if let Some(ref file_path) = config.file {
        tracing::warn!("File logging configured for: {}", file_path);
    }

    subscriber
        .try_init()
        .map_err(|e| Error::Logging(e.to_string()))?;

    Ok(())
}

pub fn reset_logging_for_test() {
    LOGGING_INITIALIZED.store(false, Ordering::SeqCst);
}

pub struct LogLevelFilter;

impl LogLevelFilter {
    pub fn is_enabled(level: &str, target_level: &str) -> bool {
        let target = Self::level_to_int(target_level);
        let current = Self::level_to_int(level);
        current <= target
    }

    fn level_to_int(level: &str) -> i32 {
        match level {
            "trace" => 0,
            "debug" => 1,
            "info" => 2,
            "warn" => 3,
            "error" => 4,
            _ => 2,
        }
    }
}

pub struct RedactingFormatter;

impl RedactingFormatter {
    pub fn redact_secret(value: &str) -> String {
        let patterns: &[(&str, &str)] = &[
            (r"sk-[a-zA-Z0-9]{20,}", "sk-[REDACTED]"),
            (r"api[_-]?key[=:]\s*[^\s]+", "api_key=[REDACTED]"),
            (r"token[=:]\s*[^\s]+", "token=[REDACTED]"),
            (r"password[=:]\s*[^\s]+", "password=[REDACTED]"),
            (r"secret[=:]\s*[^\s]+", "secret=[REDACTED]"),
            (r"Bearer\s+[a-zA-Z0-9\-_.]+", "Bearer [REDACTED]"),
            (r"ghp_[a-zA-Z0-9]{36}", "ghp_[REDACTED]"),
            (r"gho_[a-zA-Z0-9]{36}", "ghp_[REDACTED]"),
        ];

        let mut result = value.to_string();
        for (pattern, replacement) in patterns.iter().copied() {
            if let Ok(re) = regex::Regex::new(pattern) {
                result = re.replace_all(&result, replacement).to_string();
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_openai_key() {
        let input = "X-API-Key: sk-1234567890abcdefghijklmnopqrstuvwxyz";
        let redacted = RedactingFormatter::redact_secret(input);
        assert_eq!(redacted, "X-API-Key: sk-[REDACTED]");
    }

    #[test]
    fn test_redact_bearer_token() {
        let input = "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.test";
        let redacted = RedactingFormatter::redact_secret(input);
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn test_redact_github_token() {
        let input = "ghp_abcdefghijklmnopqrstuvwxyz1234567890";
        let redacted = RedactingFormatter::redact_secret(input);
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn test_no_redact_normal_text() {
        let input = "This is just normal text without secrets";
        let redacted = RedactingFormatter::redact_secret(input);
        assert_eq!(redacted, input);
    }

    #[test]
    fn test_log_level_filter_debug_enables_info() {
        assert!(LogLevelFilter::is_enabled("debug", "info"));
    }

    #[test]
    fn test_log_level_filter_error_disables_debug() {
        assert!(!LogLevelFilter::is_enabled("error", "debug"));
    }

    #[test]
    fn test_log_level_filter_same_level() {
        assert!(LogLevelFilter::is_enabled("info", "info"));
    }

    #[test]
    fn test_logging_no_double_init() {
        let config = crate::config::LoggingConfig {
            level: "info".to_string(),
            file: None,
            redact: true,
        };

        // First init should succeed
        let result1 = init_logging(&config);
        assert!(result1.is_ok());

        // Second init should return Ok but not re-initialize
        let result2 = init_logging(&config);
        assert!(result2.is_ok());

        reset_logging_for_test();
    }
}
