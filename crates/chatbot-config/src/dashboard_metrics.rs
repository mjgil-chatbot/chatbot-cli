//! Metrics dashboard integration for chatbot-cli.
//!
//! Provides Prometheus scrape endpoint, Grafana dashboard specification,
//! and metrics for tool execution latency.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Dashboard metrics specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardMetrics {
    /// Metrics endpoint path.
    pub endpoint_path: String,
    /// Scrape interval in seconds.
    pub scrape_interval_secs: u64,
    /// Include tool metrics.
    pub include_tool_metrics: bool,
    /// Include provider metrics.
    pub include_provider_metrics: bool,
    /// Include session metrics.
    pub include_session_metrics: bool,
}

impl Default for DashboardMetrics {
    fn default() -> Self {
        Self {
            endpoint_path: "/metrics".to_string(),
            scrape_interval_secs: 15,
            include_tool_metrics: true,
            include_provider_metrics: true,
            include_session_metrics: true,
        }
    }
}

impl DashboardMetrics {
    /// Create with custom endpoint.
    pub fn with_endpoint(mut self, path: impl Into<String>) -> Self {
        self.endpoint_path = path.into();
        self
    }

    /// Set scrape interval.
    pub fn with_scrape_interval(mut self, secs: u64) -> Self {
        self.scrape_interval_secs = secs;
        self
    }

    /// Disable tool metrics.
    pub fn no_tool_metrics(mut self) -> Self {
        self.include_tool_metrics = false;
        self
    }

    /// Disable provider metrics.
    pub fn no_provider_metrics(mut self) -> Self {
        self.include_provider_metrics = false;
        self
    }
}

/// Tool execution metric.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolExecutionMetric {
    /// Tool name.
    pub tool_name: String,
    /// Execution count.
    pub count: u64,
    /// Total duration ms.
    pub total_duration_ms: u64,
    /// Average duration ms.
    pub avg_duration_ms: f64,
    /// Min duration ms.
    pub min_duration_ms: u64,
    /// Max duration ms.
    pub max_duration_ms: u64,
    /// Success count.
    pub success_count: u64,
    /// Error count.
    pub error_count: u64,
}

impl ToolExecutionMetric {
    /// Create new metric for a tool.
    pub fn new(tool_name: impl Into<String>) -> Self {
        Self {
            tool_name: tool_name.into(),
            count: 0,
            total_duration_ms: 0,
            avg_duration_ms: 0.0,
            min_duration_ms: u64::MAX,
            max_duration_ms: 0,
            success_count: 0,
            error_count: 0,
        }
    }

    /// Record an execution.
    pub fn record_execution(&mut self, duration_ms: u64, success: bool) {
        self.count += 1;
        self.total_duration_ms += duration_ms;
        self.avg_duration_ms = self.total_duration_ms as f64 / self.count as f64;
        self.min_duration_ms = self.min_duration_ms.min(duration_ms);
        self.max_duration_ms = self.max_duration_ms.max(duration_ms);
        if success {
            self.success_count += 1;
        } else {
            self.error_count += 1;
        }
    }
}

/// Provider metric.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMetric {
    /// Provider name.
    pub provider_name: String,
    /// Request count.
    pub request_count: u64,
    /// Total tokens used.
    pub total_tokens: u64,
    /// Error count.
    pub error_count: u64,
    /// Average latency ms.
    pub avg_latency_ms: f64,
}

impl ProviderMetric {
    /// Create new metric for a provider.
    pub fn new(provider_name: impl Into<String>) -> Self {
        Self {
            provider_name: provider_name.into(),
            request_count: 0,
            total_tokens: 0,
            error_count: 0,
            avg_latency_ms: 0.0,
        }
    }

    /// Record a request.
    pub fn record_request(&mut self, tokens: u64, latency_ms: u64, error: bool) {
        self.request_count += 1;
        self.total_tokens += tokens;
        if error {
            self.error_count += 1;
        }
        // Update average latency
        let total_latency = (self.request_count - 1) as f64 * self.avg_latency_ms;
        self.avg_latency_ms = (total_latency + latency_ms as f64) / self.request_count as f64;
    }
}

/// Session metric.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetric {
    /// Session ID.
    pub session_id: String,
    /// Message count.
    pub message_count: u64,
    /// Tool call count.
    pub tool_call_count: u64,
    /// Total duration seconds.
    pub total_duration_secs: u64,
    /// Active state.
    pub is_active: bool,
}

impl SessionMetric {
    /// Create new session metric.
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            message_count: 0,
            tool_call_count: 0,
            total_duration_secs: 0,
            is_active: true,
        }
    }
}

/// Prometheus scrape response.
#[derive(Debug, Clone, Default)]
pub struct PrometheusMetrics {
    /// Metric families.
    families: Vec<MetricFamily>,
    /// Timestamp.
    timestamp: u64,
}

impl PrometheusMetrics {
    /// Create new metrics.
    pub fn new() -> Self {
        Self {
            families: Vec::new(),
            timestamp: current_timestamp(),
        }
    }

    /// Add a metric family.
    pub fn add_family(&mut self, family: MetricFamily) {
        self.families.push(family);
    }

    /// Format as Prometheus text format.
    pub fn to_prometheus_format(&self) -> String {
        let mut output = String::new();

        for family in &self.families {
            // Comment header
            output.push_str(&format!("# HELP {} {}\n", family.name, family.help));
            output.push_str(&format!("# TYPE {} {}\n", family.name, family.metric_type));

            for metric in &family.metrics {
                // Get labels
                let labels = if metric.labels.is_empty() {
                    String::new()
                } else {
                    metric
                        .labels
                        .iter()
                        .map(|(k, v)| format!(r#"{}="{}""#, k, v))
                        .collect::<Vec<_>>()
                        .join(",")
                };

                let label_str = if labels.is_empty() {
                    String::new()
                } else {
                    format!("{{{}}}", labels)
                };

                output.push_str(&format!("{}{} {}\n", family.name, label_str, metric.value));
            }
        }

        output
    }

    /// Convert to JSON for API.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "metrics": self.families.iter().map(|f| {
                serde_json::json!({
                    "name": f.name,
                    "help": f.help,
                    "type": f.metric_type,
                    "metrics": f.metrics,
                })
            }).collect::<Vec<_>>(),
            "timestamp": self.timestamp,
        })
    }
}

/// Current timestamp.
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A metric family (similar to Prometheus metric type).
#[derive(Debug, Clone)]
pub struct MetricFamily {
    /// Metric name.
    name: String,
    /// Help text.
    help: String,
    /// Metric type (gauge, counter, histogram, summary).
    metric_type: String,
    /// Metrics in this family.
    metrics: Vec<Metric>,
}

impl MetricFamily {
    /// Create a new counter family.
    pub fn new_counter(name: impl Into<String>, help: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            help: help.into(),
            metric_type: "counter".to_string(),
            metrics: Vec::new(),
        }
    }

    /// Create a new gauge family.
    pub fn new_gauge(name: impl Into<String>, help: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            help: help.into(),
            metric_type: "gauge".to_string(),
            metrics: Vec::new(),
        }
    }

    /// Add a metric.
    pub fn with_metric(mut self, metric: Metric) -> Self {
        self.metrics.push(metric);
        self
    }
}

/// A single metric with labels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metric {
    /// Labels.
    labels: HashMap<String, String>,
    /// Value.
    value: f64,
}

impl Metric {
    /// Create a new metric with value.
    pub fn new(value: f64) -> Self {
        Self {
            labels: HashMap::new(),
            value,
        }
    }

    /// Add a label.
    pub fn with_label(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.labels.insert(key.into(), value.into());
        self
    }
}

/// Grafana dashboard specification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrafanaDashboard {
    /// Dashboard title.
    pub title: String,
    /// Dashboard UID.
    pub uid: String,
    /// Panels.
    pub panels: Vec<GrafanaPanel>,
    /// Tags.
    pub tags: Vec<String>,
}

impl Default for GrafanaDashboard {
    fn default() -> Self {
        Self {
            title: "Chatbot CLI Metrics".to_string(),
            uid: "chatbot-cli-metrics".to_string(),
            panels: Vec::new(),
            tags: vec!["chatbot".to_string(), "cli".to_string()],
        }
    }
}

impl GrafanaDashboard {
    /// Add a panel.
    pub fn with_panel(mut self, panel: GrafanaPanel) -> Self {
        self.panels.push(panel);
        self
    }

    /// Generate JSON representation.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// A Grafana panel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrafanaPanel {
    /// Panel ID.
    pub id: u64,
    /// Panel title.
    pub title: String,
    /// Panel type (graph, stat, etc).
    pub panel_type: String,
    /// Grid position.
    pub x: u64,
    /// Grid position.
    pub y: u64,
    /// Width.
    pub width: u64,
    /// Height.
    pub height: u64,
    /// Targets (Prometheus queries).
    pub targets: Vec<GrafanaTarget>,
}

impl GrafanaPanel {
    /// Create a new panel.
    pub fn new(id: u64, title: impl Into<String>, panel_type: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            panel_type: panel_type.into(),
            x: 0,
            y: 0,
            width: 12,
            height: 8,
            targets: Vec::new(),
        }
    }

    /// Set position.
    pub fn at_position(mut self, x: u64, y: u64) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    /// Set size.
    pub fn with_size(mut self, width: u64, height: u64) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Add a target.
    pub fn with_target(mut self, target: GrafanaTarget) -> Self {
        self.targets.push(target);
        self
    }
}

/// A Grafana query target.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrafanaTarget {
    /// Query expression.
    pub expr: String,
    /// Legend format.
    pub legend: Option<String>,
}

impl GrafanaTarget {
    /// Create a new target.
    pub fn new(expr: impl Into<String>) -> Self {
        Self {
            expr: expr.into(),
            legend: None,
        }
    }

    /// Set legend format.
    pub fn with_legend(mut self, legend: impl Into<String>) -> Self {
        self.legend = Some(legend.into());
        self
    }
}

/// Create standard chatbot-cli Grafana dashboard.
pub fn create_chatbot_dashboard() -> GrafanaDashboard {
    GrafanaDashboard::default()
        .with_panel(
            GrafanaPanel::new(1, "Tool Execution Latency", "graph")
                .at_position(0, 0)
                .with_size(12, 8)
                .with_target(
                    GrafanaTarget::new("tool_execution_duration_seconds")
                        .with_legend("{{tool_name}}"),
                ),
        )
        .with_panel(
            GrafanaPanel::new(2, "Request Rate", "stat")
                .at_position(12, 0)
                .with_size(6, 4)
                .with_target(GrafanaTarget::new("rate(chatbot_requests_total[5m])")),
        )
        .with_panel(
            GrafanaPanel::new(3, "Error Rate", "stat")
                .at_position(18, 0)
                .with_size(6, 4)
                .with_target(GrafanaTarget::new("rate(chatbot_errors_total[5m])")),
        )
        .with_panel(
            GrafanaPanel::new(4, "Active Sessions", "gauge")
                .at_position(12, 4)
                .with_size(6, 4)
                .with_target(GrafanaTarget::new("chatbot_active_sessions")),
        )
        .with_panel(
            GrafanaPanel::new(5, "Token Usage", "graph")
                .at_position(0, 8)
                .with_size(12, 8)
                .with_target(
                    GrafanaTarget::new("rate(chatbot_tokens_total[5m])")
                        .with_legend("{{provider}}"),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dashboard_metrics_default() {
        let metrics = DashboardMetrics::default();
        assert_eq!(metrics.endpoint_path, "/metrics");
        assert_eq!(metrics.scrape_interval_secs, 15);
        assert!(metrics.include_tool_metrics);
        assert!(metrics.include_provider_metrics);
        assert!(metrics.include_session_metrics);
    }

    #[test]
    fn test_dashboard_metrics_builder() {
        let metrics = DashboardMetrics::default()
            .with_endpoint("/custom-metrics")
            .with_scrape_interval(30)
            .no_tool_metrics();

        assert_eq!(metrics.endpoint_path, "/custom-metrics");
        assert_eq!(metrics.scrape_interval_secs, 30);
        assert!(!metrics.include_tool_metrics);
    }

    #[test]
    fn test_tool_execution_metric_new() {
        let metric = ToolExecutionMetric::new("read_file");
        assert_eq!(metric.tool_name, "read_file");
        assert_eq!(metric.count, 0);
    }

    #[test]
    fn test_tool_execution_metric_record() {
        let mut metric = ToolExecutionMetric::new("read_file");
        metric.record_execution(100, true);
        metric.record_execution(200, false);

        assert_eq!(metric.count, 2);
        assert_eq!(metric.total_duration_ms, 300);
        assert_eq!(metric.avg_duration_ms, 150.0);
        assert_eq!(metric.success_count, 1);
        assert_eq!(metric.error_count, 1);
    }

    #[test]
    fn test_provider_metric_new() {
        let metric = ProviderMetric::new("anthropic");
        assert_eq!(metric.provider_name, "anthropic");
        assert_eq!(metric.request_count, 0);
    }

    #[test]
    fn test_provider_metric_record() {
        let mut metric = ProviderMetric::new("anthropic");
        metric.record_request(1000, 50, false);
        metric.record_request(2000, 75, false);

        assert_eq!(metric.request_count, 2);
        assert_eq!(metric.total_tokens, 3000);
        assert_eq!(metric.error_count, 0);
    }

    #[test]
    fn test_session_metric_new() {
        let metric = SessionMetric::new("sess-123");
        assert_eq!(metric.session_id, "sess-123");
        assert!(metric.is_active);
    }

    #[test]
    fn test_prometheus_metrics_new() {
        let metrics = PrometheusMetrics::new();
        assert!(metrics.families.is_empty());
    }

    #[test]
    fn test_prometheus_metrics_to_format() {
        let mut metrics = PrometheusMetrics::new();
        metrics.add_family(
            MetricFamily::new_counter("chatbot_requests_total", "Total requests")
                .with_metric(Metric::new(42.0).with_label("provider", "anthropic")),
        );

        let output = metrics.to_prometheus_format();
        assert!(output.contains("chatbot_requests_total"));
        assert!(output.contains("Total requests"));
        assert!(output.contains("provider=\"anthropic\""));
    }

    #[test]
    fn test_metric_family_new_counter() {
        let family = MetricFamily::new_counter("test_counter", "Test help");
        assert_eq!(family.name, "test_counter");
        assert_eq!(family.metric_type, "counter");
    }

    #[test]
    fn test_metric_family_new_gauge() {
        let family = MetricFamily::new_gauge("test_gauge", "Test gauge help");
        assert_eq!(family.metric_type, "gauge");
    }

    #[test]
    fn test_metric_new() {
        let metric = Metric::new(100.0);
        assert_eq!(metric.value, 100.0);
        assert!(metric.labels.is_empty());
    }

    #[test]
    fn test_metric_with_label() {
        let metric = Metric::new(50.0).with_label("method", "GET");
        assert_eq!(metric.labels.get("method"), Some(&"GET".to_string()));
    }

    #[test]
    fn test_grafana_panel_new() {
        let panel = GrafanaPanel::new(1, "CPU Usage", "graph");
        assert_eq!(panel.title, "CPU Usage");
        assert_eq!(panel.panel_type, "graph");
    }

    #[test]
    fn test_grafana_panel_builder() {
        let panel = GrafanaPanel::new(1, "Test", "stat")
            .at_position(5, 10)
            .with_size(6, 4)
            .with_target(GrafanaTarget::new("test_query"));

        assert_eq!(panel.x, 5);
        assert_eq!(panel.y, 10);
        assert_eq!(panel.width, 6);
        assert_eq!(panel.height, 4);
        assert_eq!(panel.targets.len(), 1);
    }

    #[test]
    fn test_grafana_target_new() {
        let target = GrafanaTarget::new("rate(test[5m])");
        assert_eq!(target.expr, "rate(test[5m])");
        assert!(target.legend.is_none());
    }

    #[test]
    fn test_grafana_target_with_legend() {
        let target = GrafanaTarget::new("rate(test[5m])").with_legend("{{method}}");
        assert_eq!(target.legend, Some("{{method}}".to_string()));
    }

    #[test]
    fn test_grafana_dashboard_default() {
        let dashboard = GrafanaDashboard::default();
        assert_eq!(dashboard.title, "Chatbot CLI Metrics");
        assert!(dashboard.panels.is_empty());
    }

    #[test]
    fn test_create_chatbot_dashboard() {
        let dashboard = create_chatbot_dashboard();
        assert_eq!(dashboard.panels.len(), 5);
        assert!(dashboard.title.contains("Chatbot"));
    }

    #[test]
    fn test_grafana_dashboard_to_json() {
        let dashboard = create_chatbot_dashboard();
        let json = dashboard.to_json();
        assert!(json.get("title").is_some());
        assert!(json.get("panels").is_some());
    }
}
