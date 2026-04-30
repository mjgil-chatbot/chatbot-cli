//! Metrics collection for chatbot-core operations.
//!
//! Provides a metrics registry for tracking latency, errors, token usage,
//! and other key operational metrics.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

/// Metric value types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum MetricValue {
    Counter(u64),
    Gauge(f64),
    Histogram(Vec<f64>),
    Timing(Duration),
}

/// A single metric data point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metric {
    pub name: String,
    pub value: MetricValue,
    pub labels: HashMap<String, String>,
    pub timestamp: u64,
}

/// Metrics registry for collecting and exporting operational metrics
#[derive(Debug, Default)]
pub struct MetricsRegistry {
    counters: RwLock<HashMap<String, CounterMetric>>,
    gauges: RwLock<HashMap<String, GaugeMetric>>,
    timings: RwLock<HashMap<String, TimingMetric>>,
}

#[derive(Debug, Clone)]
struct CounterMetric {
    value: u64,
    labels: HashMap<String, String>,
}

#[derive(Debug, Clone)]
struct GaugeMetric {
    value: f64,
    labels: HashMap<String, String>,
}

#[derive(Debug, Clone)]
struct TimingMetric {
    total_duration: Duration,
    count: u64,
    labels: HashMap<String, String>,
}

impl MetricsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Increment a counter metric
    pub fn increment_counter(&self, name: &str, labels: HashMap<String, String>) {
        let mut counters = self.counters.write().unwrap();
        let entry = counters
            .entry(name.to_string())
            .or_insert(CounterMetric { value: 0, labels });
        entry.value += 1;
    }

    /// Set a gauge metric
    pub fn set_gauge(&self, name: &str, value: f64, labels: HashMap<String, String>) {
        let mut gauges = self.gauges.write().unwrap();
        gauges.insert(name.to_string(), GaugeMetric { value, labels });
    }

    /// Record a timing metric
    pub fn record_timing(&self, name: &str, duration: Duration, labels: HashMap<String, String>) {
        let mut timings = self.timings.write().unwrap();
        let entry = timings.entry(name.to_string()).or_insert(TimingMetric {
            total_duration: Duration::ZERO,
            count: 0,
            labels,
        });
        entry.total_duration += duration;
        entry.count += 1;
    }

    /// Get all metrics as a list of Metric objects
    pub fn export(&self) -> Vec<Metric> {
        let mut metrics = Vec::new();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Export counters
        if let Ok(counters) = self.counters.read() {
            for (name, counter) in counters.iter() {
                metrics.push(Metric {
                    name: name.clone(),
                    value: MetricValue::Counter(counter.value),
                    labels: counter.labels.clone(),
                    timestamp,
                });
            }
        }

        // Export gauges
        if let Ok(gauges) = self.gauges.read() {
            for (name, gauge) in gauges.iter() {
                metrics.push(Metric {
                    name: name.clone(),
                    value: MetricValue::Gauge(gauge.value),
                    labels: gauge.labels.clone(),
                    timestamp,
                });
            }
        }

        // Export timings
        if let Ok(timings) = self.timings.read() {
            for (name, timing) in timings.iter() {
                let avg_ms = if timing.count > 0 {
                    timing.total_duration.as_secs_f64() * 1000.0 / timing.count as f64
                } else {
                    0.0
                };
                metrics.push(Metric {
                    name: name.clone(),
                    value: MetricValue::Timing(timing.total_duration),
                    labels: timing.labels.clone(),
                    timestamp,
                });
                // Also export average as a gauge
                metrics.push(Metric {
                    name: format!("{}_avg_ms", name),
                    value: MetricValue::Gauge(avg_ms),
                    labels: timing.labels.clone(),
                    timestamp,
                });
            }
        }

        metrics
    }

    /// Export metrics as JSON string
    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(&self.export()).unwrap_or_default()
    }

    /// Clear all metrics
    pub fn clear(&self) {
        if let Ok(mut counters) = self.counters.write() {
            counters.clear();
        }
        if let Ok(mut gauges) = self.gauges.write() {
            gauges.clear();
        }
        if let Ok(mut timings) = self.timings.write() {
            timings.clear();
        }
    }
}

/// Timing guard for measuring operation duration
pub struct Timer<'a> {
    registry: &'a MetricsRegistry,
    name: String,
    labels: HashMap<String, String>,
    start: Instant,
}

impl<'a> Timer<'a> {
    pub fn new(registry: &'a MetricsRegistry, name: &str, labels: HashMap<String, String>) -> Self {
        Self {
            registry,
            name: name.to_string(),
            labels,
            start: Instant::now(),
        }
    }

    pub fn finish(self) {
        let duration = self.start.elapsed();
        self.registry
            .record_timing(&self.name, duration, self.labels);
    }
}

lazy_static::lazy_static! {
    pub static ref METRICS: MetricsRegistry = MetricsRegistry::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_registry_counter() {
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        registry.increment_counter("requests", labels.clone());
        registry.increment_counter("requests", labels.clone());
        registry.increment_counter("requests", labels.clone());

        let metrics = registry.export();
        let request_metric = metrics.iter().find(|m| m.name == "requests").unwrap();
        assert!(matches!(request_metric.value, MetricValue::Counter(3)));
    }

    #[test]
    fn test_metrics_registry_gauge() {
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        registry.set_gauge("memory_usage", 1024.0, labels.clone());
        registry.set_gauge("memory_usage", 2048.0, labels);

        let metrics = registry.export();
        let gauge_metric = metrics.iter().find(|m| m.name == "memory_usage").unwrap();
        assert!(matches!(gauge_metric.value, MetricValue::Gauge(2048.0)));
    }

    #[test]
    fn test_metrics_registry_timing() {
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        registry.record_timing("operation", Duration::from_millis(100), labels.clone());
        registry.record_timing("operation", Duration::from_millis(200), labels);

        let metrics = registry.export();
        let timing_metric = metrics.iter().find(|m| m.name == "operation").unwrap();
        assert!(matches!(timing_metric.value, MetricValue::Timing(d) if d.as_millis() == 300));

        let avg_metric = metrics
            .iter()
            .find(|m| m.name == "operation_avg_ms")
            .unwrap();
        assert!(matches!(avg_metric.value, MetricValue::Gauge(150.0)));
    }

    #[test]
    fn test_metrics_export_json() {
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        registry.increment_counter("test_counter", labels);

        let json = registry.export_json();
        assert!(json.contains("test_counter"));
        assert!(json.contains("Counter"));
    }

    #[test]
    fn test_timer() {
        // Create a manual timer test using record_timing directly
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        // Record a timing directly
        registry.record_timing("test_op", Duration::from_millis(10), labels.clone());
        registry.record_timing("test_op", Duration::from_millis(20), labels);

        let metrics = registry.export();
        let has_timing = metrics
            .iter()
            .any(|m| m.name == "test_op" || m.name == "test_op_avg_ms");
        assert!(has_timing);
    }

    #[test]
    fn test_clear() {
        let registry = MetricsRegistry::new();
        let labels = HashMap::new();

        registry.increment_counter("test", labels);
        registry.clear();

        let metrics = registry.export();
        assert!(metrics.is_empty());
    }
}
