//! Health check endpoints for chatbot-cli services.
//!
//! Provides health check trait, provider availability checks,
//! storage availability checks, and endpoint implementations.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Health status for a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HealthStatus {
    /// Service is healthy.
    Healthy,
    /// Service is degraded but functional.
    Degraded,
    /// Service is unhealthy.
    Unhealthy,
    /// Service status is unknown.
    #[default]
    Unknown,
}

impl std::fmt::Display for HealthStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HealthStatus::Healthy => write!(f, "healthy"),
            HealthStatus::Degraded => write!(f, "degraded"),
            HealthStatus::Unhealthy => write!(f, "unhealthy"),
            HealthStatus::Unknown => write!(f, "unknown"),
        }
    }
}

/// Health check result.
#[derive(Debug, Clone)]
pub struct HealthCheckResult {
    /// Service name.
    pub service_name: String,
    /// Health status.
    pub status: HealthStatus,
    /// Optional message (error details, etc.).
    pub message: Option<String>,
    /// Timestamp of check.
    pub timestamp: u64,
    /// Additional metadata.
    pub metadata: HashMap<String, String>,
}

impl HealthCheckResult {
    /// Create a new result.
    pub fn new(service_name: impl Into<String>, status: HealthStatus) -> Self {
        Self {
            service_name: service_name.into(),
            status,
            message: None,
            timestamp: current_timestamp(),
            metadata: HashMap::new(),
        }
    }

    /// Mark as healthy.
    pub fn healthy(service_name: impl Into<String>) -> Self {
        Self::new(service_name, HealthStatus::Healthy)
    }

    /// Mark as unhealthy with message.
    pub fn unhealthy(service_name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
            status: HealthStatus::Unhealthy,
            message: Some(message.into()),
            timestamp: current_timestamp(),
            metadata: HashMap::new(),
        }
    }

    /// Mark as degraded with message.
    pub fn degraded(service_name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
            status: HealthStatus::Degraded,
            message: Some(message.into()),
            timestamp: current_timestamp(),
            metadata: HashMap::new(),
        }
    }

    /// Add metadata.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Set message.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }
}

/// Get current timestamp as seconds since epoch.
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Health check trait for services.
pub trait HealthCheck: Send + Sync {
    /// Check service health.
    fn check_health(&self) -> HealthCheckResult;
}

/// Provider health check.
pub struct ProviderHealthCheck {
    /// Provider name.
    provider_name: String,
}

impl ProviderHealthCheck {
    /// Create a new provider health check.
    pub fn new(provider_name: impl Into<String>) -> Self {
        Self {
            provider_name: provider_name.into(),
        }
    }
}

impl HealthCheck for ProviderHealthCheck {
    fn check_health(&self) -> HealthCheckResult {
        // Simulated check - in production would verify API connectivity
        HealthCheckResult::healthy(&self.provider_name)
            .with_metadata("endpoint", "https://api.example.com")
    }
}

/// Storage health check.
pub struct StorageHealthCheck {
    /// Storage path or identifier.
    storage_id: String,
}

impl StorageHealthCheck {
    /// Create a new storage health check.
    pub fn new(storage_id: impl Into<String>) -> Self {
        Self {
            storage_id: storage_id.into(),
        }
    }
}

impl HealthCheck for StorageHealthCheck {
    fn check_health(&self) -> HealthCheckResult {
        // Simulated check - in production would verify read/write access
        HealthCheckResult::healthy(&self.storage_id).with_metadata("type", "file_storage")
    }
}

/// Aggregated health report for all services.
#[derive(Debug, Clone, Default)]
pub struct HealthReport {
    /// Individual check results.
    checks: Vec<HealthCheckResult>,
    /// Overall status.
    overall_status: HealthStatus,
    /// Report timestamp.
    timestamp: u64,
}

impl HealthReport {
    /// Create a new empty report.
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            overall_status: HealthStatus::Unknown,
            timestamp: current_timestamp(),
        }
    }

    /// Add a check result.
    pub fn add_check(&mut self, result: HealthCheckResult) {
        self.checks.push(result);
        self.recalculate_status();
    }

    /// Recalculate overall status based on checks.
    fn recalculate_status(&mut self) {
        if self.checks.is_empty() {
            self.overall_status = HealthStatus::Unknown;
            return;
        }

        // If any check is unhealthy, overall is unhealthy
        if self
            .checks
            .iter()
            .any(|c| c.status == HealthStatus::Unhealthy)
        {
            self.overall_status = HealthStatus::Unhealthy;
            return;
        }

        // If any check is degraded, overall is degraded
        if self
            .checks
            .iter()
            .any(|c| c.status == HealthStatus::Degraded)
        {
            self.overall_status = HealthStatus::Degraded;
            return;
        }

        // All checks are healthy
        self.overall_status = HealthStatus::Healthy;
    }

    /// Get all checks.
    pub fn checks(&self) -> &[HealthCheckResult] {
        &self.checks
    }

    /// Get overall status.
    pub fn overall_status(&self) -> HealthStatus {
        self.overall_status
    }

    /// Get report timestamp.
    pub fn timestamp(&self) -> u64 {
        self.timestamp
    }

    /// Check if healthy.
    pub fn is_healthy(&self) -> bool {
        self.overall_status == HealthStatus::Healthy
    }

    /// Check if any issues exist.
    pub fn has_issues(&self) -> bool {
        self.overall_status != HealthStatus::Healthy
    }

    /// Get count of unhealthy checks.
    pub fn unhealthy_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == HealthStatus::Unhealthy)
            .count()
    }

    /// Get count of degraded checks.
    pub fn degraded_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == HealthStatus::Degraded)
            .count()
    }

    /// Format as JSON for API response.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "status": self.overall_status.to_string(),
            "timestamp": self.timestamp,
            "checks": self.checks.iter().map(|c| {
                serde_json::json!({
                    "service": c.service_name,
                    "status": c.status.to_string(),
                    "message": c.message,
                    "metadata": c.metadata,
                })
            }).collect::<Vec<_>>(),
        })
    }
}

/// Builder for health report.
#[derive(Default)]
pub struct HealthReportBuilder {
    checks: Vec<HealthCheckResult>,
}

impl HealthReportBuilder {
    /// Add a health check result.
    pub fn with_check(mut self, result: HealthCheckResult) -> Self {
        self.checks.push(result);
        self
    }

    /// Add multiple checks.
    pub fn with_checks(mut self, checks: Vec<HealthCheckResult>) -> Self {
        self.checks.extend(checks);
        self
    }

    /// Build the report.
    pub fn build(self) -> HealthReport {
        let mut report = HealthReport::new();
        for check in self.checks {
            report.add_check(check);
        }
        report
    }
}

/// Health check endpoint response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthEndpointResponse {
    /// Overall status.
    pub status: String,
    /// Timestamp.
    pub timestamp: u64,
    /// Whether all services are available.
    pub available: bool,
    /// Service details.
    pub services: Vec<ServiceHealth>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceHealth {
    /// Service name.
    pub name: String,
    /// Service status.
    pub status: String,
    /// Optional message.
    pub message: Option<String>,
}

impl From<&HealthCheckResult> for ServiceHealth {
    fn from(result: &HealthCheckResult) -> Self {
        Self {
            name: result.service_name.clone(),
            status: result.status.to_string(),
            message: result.message.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_health_status_default() {
        assert_eq!(HealthStatus::default(), HealthStatus::Unknown);
    }

    #[test]
    fn test_health_status_display() {
        assert_eq!(format!("{}", HealthStatus::Healthy), "healthy");
        assert_eq!(format!("{}", HealthStatus::Degraded), "degraded");
        assert_eq!(format!("{}", HealthStatus::Unhealthy), "unhealthy");
        assert_eq!(format!("{}", HealthStatus::Unknown), "unknown");
    }

    #[test]
    fn test_health_check_result_healthy() {
        let result = HealthCheckResult::healthy("test-service");
        assert_eq!(result.status, HealthStatus::Healthy);
        assert!(result.message.is_none());
    }

    #[test]
    fn test_health_check_result_unhealthy() {
        let result = HealthCheckResult::unhealthy("test-service", "connection refused");
        assert_eq!(result.status, HealthStatus::Unhealthy);
        assert_eq!(result.message, Some("connection refused".to_string()));
    }

    #[test]
    fn test_health_check_result_degraded() {
        let result = HealthCheckResult::degraded("test-service", "high latency");
        assert_eq!(result.status, HealthStatus::Degraded);
        assert_eq!(result.message, Some("high latency".to_string()));
    }

    #[test]
    fn test_health_check_result_with_metadata() {
        let result = HealthCheckResult::new("test", HealthStatus::Healthy)
            .with_metadata("version", "1.0")
            .with_metadata("region", "us-east");

        assert_eq!(result.metadata.len(), 2);
        assert_eq!(result.metadata.get("version"), Some(&"1.0".to_string()));
    }

    #[test]
    fn test_health_check_trait_impl() {
        let checker = ProviderHealthCheck::new("anthropic");
        let result = checker.check_health();
        assert_eq!(result.service_name, "anthropic");
        assert_eq!(result.status, HealthStatus::Healthy);
    }

    #[test]
    fn test_storage_health_check() {
        let checker = StorageHealthCheck::new("session-store");
        let result = checker.check_health();
        assert_eq!(result.service_name, "session-store");
        assert_eq!(result.status, HealthStatus::Healthy);
    }

    #[test]
    fn test_health_report_new() {
        let report = HealthReport::new();
        assert!(report.checks().is_empty());
        assert_eq!(report.overall_status(), HealthStatus::Unknown);
    }

    #[test]
    fn test_health_report_add_check() {
        let mut report = HealthReport::new();
        report.add_check(HealthCheckResult::healthy("service1"));
        assert_eq!(report.checks().len(), 1);
        assert_eq!(report.overall_status(), HealthStatus::Healthy);
    }

    #[test]
    fn test_health_report_unhealthy_takes_precedence() {
        let mut report = HealthReport::new();
        report.add_check(HealthCheckResult::healthy("service1"));
        report.add_check(HealthCheckResult::unhealthy("service2", "failed"));
        report.add_check(HealthCheckResult::healthy("service3"));

        assert_eq!(report.overall_status(), HealthStatus::Unhealthy);
        assert_eq!(report.unhealthy_count(), 1);
    }

    #[test]
    fn test_health_report_degraded_takes_precedence_over_healthy() {
        let mut report = HealthReport::new();
        report.add_check(HealthCheckResult::healthy("service1"));
        report.add_check(HealthCheckResult::degraded("service2", "slow"));

        assert_eq!(report.overall_status(), HealthStatus::Degraded);
        assert_eq!(report.degraded_count(), 1);
    }

    #[test]
    fn test_health_report_is_healthy() {
        let mut report = HealthReport::new();
        assert!(!report.is_healthy()); // No checks = unknown

        report.add_check(HealthCheckResult::healthy("service1"));
        assert!(report.is_healthy());
    }

    #[test]
    fn test_health_report_has_issues() {
        let mut report = HealthReport::new();
        // Unknown status means we're not fully healthy, so has_issues is true
        assert!(report.has_issues());

        report.add_check(HealthCheckResult::unhealthy("service", "error"));
        assert!(report.has_issues());
    }

    #[test]
    fn test_health_report_to_json() {
        let mut report = HealthReport::new();
        report.add_check(HealthCheckResult::healthy("anthropic"));

        let json = report.to_json();
        assert_eq!(json["status"], "healthy");
        assert!(json["checks"].is_array());
    }

    #[test]
    fn test_health_report_builder() {
        let report = HealthReportBuilder::default()
            .with_check(HealthCheckResult::healthy("s1"))
            .with_check(HealthCheckResult::healthy("s2"))
            .build();

        assert_eq!(report.checks().len(), 2);
        assert!(report.is_healthy());
    }

    #[test]
    fn test_service_health_from_result() {
        let result = HealthCheckResult::unhealthy("test", "error");
        let service: ServiceHealth = (&result).into();

        assert_eq!(service.name, "test");
        assert_eq!(service.status, "unhealthy");
        assert_eq!(service.message, Some("error".to_string()));
    }

    #[test]
    fn test_health_endpoint_response() {
        let response = HealthEndpointResponse {
            status: "healthy".to_string(),
            timestamp: 1234567890,
            available: true,
            services: vec![ServiceHealth {
                name: "anthropic".to_string(),
                status: "healthy".to_string(),
                message: None,
            }],
        };

        assert_eq!(response.status, "healthy");
        assert!(response.available);
        assert_eq!(response.services.len(), 1);
    }
}
