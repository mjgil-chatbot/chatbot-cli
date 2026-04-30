//! Usage and cost models for provider accounting.
//!
//! Provides typed structs for token counts, latency, provider cost,
//! and optional cost micros so the runtime can normalize provider accounting.

use serde::{Deserialize, Serialize};

/// Usage statistics from a single provider response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    /// Input tokens consumed.
    pub input_tokens: usize,
    /// Output tokens generated.
    pub output_tokens: usize,
    /// Cached tokens (if provider supports it).
    #[serde(default)]
    pub cached_tokens: Option<usize>,
    /// Total tokens (input + output, may be computed).
    pub total_tokens: Option<usize>,
}

impl Usage {
    /// Calculate total tokens if not provided.
    pub fn total(&self) -> usize {
        self.total_tokens
            .unwrap_or(self.input_tokens + self.output_tokens)
    }

    /// Calculate billable input tokens (accounting for cache).
    pub fn billable_input(&self) -> usize {
        self.input_tokens
            .saturating_sub(self.cached_tokens.unwrap_or(0))
    }

    /// Create a Usage with computed total.
    pub fn new(input: usize, output: usize) -> Self {
        Self {
            input_tokens: input,
            output_tokens: output,
            cached_tokens: None,
            total_tokens: Some(input + output),
        }
    }

    /// Add two usage counts.
    pub fn add(&self, other: &Usage) -> Usage {
        Usage {
            input_tokens: self.input_tokens.saturating_add(other.input_tokens),
            output_tokens: self.output_tokens.saturating_add(other.output_tokens),
            cached_tokens: self
                .cached_tokens
                .zip(other.cached_tokens)
                .map(|(a, b)| a.saturating_add(b)),
            total_tokens: Some(self.total().saturating_add(other.total())),
        }
    }
}

impl Default for Usage {
    fn default() -> Self {
        Self {
            input_tokens: 0,
            output_tokens: 0,
            cached_tokens: None,
            total_tokens: Some(0),
        }
    }
}

/// Cost information for a provider response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cost {
    /// Cost in micro-dollars (USD).
    pub micro_dollars: Option<u64>,
    /// Currency (always USD for now).
    pub currency: String,
}

impl Cost {
    /// Create a new cost.
    pub fn new(micro_dollars: u64) -> Self {
        Self {
            micro_dollars: Some(micro_dollars),
            currency: "USD".to_string(),
        }
    }

    /// Create an unknown cost.
    pub fn unknown() -> Self {
        Self {
            micro_dollars: None,
            currency: "USD".to_string(),
        }
    }

    /// Check if cost is known.
    pub fn is_known(&self) -> bool {
        self.micro_dollars.is_some()
    }

    /// Get cost in dollars (f64).
    pub fn as_dollars(&self) -> Option<f64> {
        self.micro_dollars.map(|md| md as f64 / 1_000_000.0)
    }
}

impl Default for Cost {
    fn default() -> Self {
        Self::unknown()
    }
}

/// Latency information for a provider response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Latency {
    /// Time to first token in milliseconds.
    pub time_to_first_token_ms: Option<u64>,
    /// Time to last token in milliseconds.
    pub time_to_last_token_ms: Option<u64>,
    /// Total request time in milliseconds.
    pub total_time_ms: u64,
}

impl Latency {
    /// Create a new latency measurement.
    pub fn new(total_ms: u64) -> Self {
        Self {
            time_to_first_token_ms: None,
            time_to_last_token_ms: None,
            total_time_ms: total_ms,
        }
    }

    /// Create latency with all measurements.
    pub fn complete(total_ms: u64, ttft_ms: Option<u64>, ttml_ms: Option<u64>) -> Self {
        Self {
            time_to_first_token_ms: ttft_ms,
            time_to_last_token_ms: ttml_ms,
            total_time_ms: total_ms,
        }
    }
}

/// A complete accounting record for a single turn or run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRecord {
    /// Usage statistics.
    pub usage: Usage,
    /// Cost information.
    pub cost: Cost,
    /// Latency information.
    pub latency: Latency,
    /// Provider name for this record.
    pub provider: String,
    /// Model used.
    pub model: String,
}

impl UsageRecord {
    /// Create a new usage record.
    pub fn new(
        provider: impl Into<String>,
        model: impl Into<String>,
        usage: Usage,
        latency_ms: u64,
    ) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
            usage,
            cost: Cost::unknown(),
            latency: Latency::new(latency_ms),
        }
    }

    /// Set the cost.
    pub fn with_cost(mut self, cost: Cost) -> Self {
        self.cost = cost;
        self
    }

    /// Calculate cost per 1K tokens.
    pub fn cost_per_1k_tokens(&self) -> Option<f64> {
        let total = self.usage.total() as f64;
        self.cost.as_dollars().map(|d| d / (total / 1000.0))
    }
}

/// Aggregated usage across multiple turns.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AggregatedUsage {
    pub total_input_tokens: usize,
    pub total_output_tokens: usize,
    pub total_cached_tokens: usize,
    pub total_tokens: usize,
    pub total_cost_micro_dollars: Option<u64>,
    pub total_latency_ms: u64,
    pub turn_count: usize,
}

impl AggregatedUsage {
    /// Create an empty aggregation.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a usage record to the aggregation.
    pub fn add(&mut self, record: &UsageRecord) {
        self.total_input_tokens = self
            .total_input_tokens
            .saturating_add(record.usage.input_tokens);
        self.total_output_tokens = self
            .total_output_tokens
            .saturating_add(record.usage.output_tokens);
        if let Some(cached) = record.usage.cached_tokens {
            self.total_cached_tokens = self.total_cached_tokens.saturating_add(cached);
        }
        self.total_tokens = self.total_tokens.saturating_add(record.usage.total());
        self.total_latency_ms = self
            .total_latency_ms
            .saturating_add(record.latency.total_time_ms);
        if let Some(cost) = record.cost.micro_dollars {
            self.total_cost_micro_dollars = Some(
                self.total_cost_micro_dollars
                    .unwrap_or(0)
                    .saturating_add(cost),
            );
        }
        self.turn_count = self.turn_count.saturating_add(1);
    }

    /// Get total cost in dollars.
    pub fn total_cost_dollars(&self) -> Option<f64> {
        self.total_cost_micro_dollars
            .map(|md| md as f64 / 1_000_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_usage_total() {
        let usage = Usage::new(100, 50);
        assert_eq!(usage.total(), 150);
    }

    #[test]
    fn test_usage_total_with_cache() {
        let usage = Usage {
            input_tokens: 100,
            output_tokens: 50,
            cached_tokens: Some(30),
            total_tokens: Some(70), // provider computed total
        };
        assert_eq!(usage.total(), 70);
    }

    #[test]
    fn test_usage_billable_input() {
        let usage = Usage {
            input_tokens: 100,
            output_tokens: 50,
            cached_tokens: Some(30),
            total_tokens: None,
        };
        assert_eq!(usage.billable_input(), 70);
    }

    #[test]
    fn test_usage_add() {
        let a = Usage::new(100, 50);
        let b = Usage::new(50, 25);
        let combined = a.add(&b);
        assert_eq!(combined.input_tokens, 150);
        assert_eq!(combined.output_tokens, 75);
        assert_eq!(combined.total(), 225);
    }

    #[test]
    fn test_cost_unknown() {
        let cost = Cost::unknown();
        assert!(!cost.is_known());
        assert!(cost.as_dollars().is_none());
    }

    #[test]
    fn test_cost_dollars() {
        let cost = Cost::new(150_000); // $0.15
        assert!(cost.is_known());
        assert_eq!(cost.as_dollars(), Some(0.15));
        assert_eq!(cost.currency, "USD");
    }

    #[test]
    fn test_latency() {
        let latency = Latency::complete(1000, Some(100), Some(900));
        assert_eq!(latency.total_time_ms, 1000);
        assert_eq!(latency.time_to_first_token_ms, Some(100));
        assert_eq!(latency.time_to_last_token_ms, Some(900));
    }

    #[test]
    fn test_usage_record() {
        let usage = Usage::new(100, 50);
        let record = UsageRecord::new("claude", "sonnet", usage, 500);
        assert_eq!(record.provider, "claude");
        assert_eq!(record.model, "sonnet");
        assert!(!record.cost.is_known());
    }

    #[test]
    fn test_aggregated_usage() {
        let mut agg = AggregatedUsage::new();
        let usage1 = Usage::new(100, 50);
        let record1 = UsageRecord::new("claude", "sonnet", usage1, 500);

        let usage2 = Usage::new(75, 40);
        let record2 = UsageRecord::new("claude", "sonnet", usage2, 400);

        agg.add(&record1);
        agg.add(&record2);

        assert_eq!(agg.total_input_tokens, 175);
        assert_eq!(agg.total_output_tokens, 90);
        assert_eq!(agg.total_tokens, 265);
        assert_eq!(agg.total_latency_ms, 900);
        assert_eq!(agg.turn_count, 2);
    }

    #[test]
    fn test_cost_per_1k_tokens() {
        let usage = Usage::new(1000, 500);
        let cost = Cost::new(250_000); // $0.25
        let record = UsageRecord::new("claude", "sonnet", usage, 100).with_cost(cost);

        // 1500 tokens total, $0.25 = $0.1667 per 1K tokens
        let cpt = record.cost_per_1k_tokens().unwrap();
        assert!((cpt - 0.1667).abs() < 0.001);
    }
}
