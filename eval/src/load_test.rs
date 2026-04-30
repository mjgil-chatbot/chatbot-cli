//! Load testing module for chatbot-cli.
//!
//! Provides functionality for load testing with multiple concurrent sessions.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Load test scenario definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadTestScenario {
    pub name: String,
    pub num_sessions: usize,
    pub requests_per_session: usize,
    pub think_time_ms: u64,
    pub timeout_secs: u64,
}

impl Default for LoadTestScenario {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            num_sessions: 10,
            requests_per_session: 100,
            think_time_ms: 100,
            timeout_secs: 300,
        }
    }
}

/// Result of a single request in a load test
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadTestRequestResult {
    pub session_id: String,
    pub request_num: usize,
    pub success: bool,
    pub latency_ms: u64,
    pub error: Option<String>,
}

/// Summary of a load test run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadTestSummary {
    pub scenario_name: String,
    pub total_requests: usize,
    pub successful_requests: usize,
    pub failed_requests: usize,
    pub success_rate: f64,
    pub avg_latency_ms: f64,
    pub min_latency_ms: u64,
    pub max_latency_ms: u64,
    pub requests_per_second: f64,
    pub total_duration_ms: u64,
}

impl LoadTestSummary {
    pub fn from_results(
        scenario_name: &str,
        results: &[LoadTestRequestResult],
        duration_ms: u64,
    ) -> Self {
        let total_requests = results.len();
        let successful_requests = results.iter().filter(|r| r.success).count();
        let failed_requests = total_requests - successful_requests;

        let latencies: Vec<u64> = results.iter().map(|r| r.latency_ms).collect();
        let avg_latency_ms = if latencies.is_empty() {
            0.0
        } else {
            latencies.iter().sum::<u64>() as f64 / latencies.len() as f64
        };
        let min_latency_ms = latencies.iter().min().copied().unwrap_or(0);
        let max_latency_ms = latencies.iter().max().copied().unwrap_or(0);

        let success_rate = if total_requests > 0 {
            successful_requests as f64 / total_requests as f64
        } else {
            0.0
        };

        let requests_per_second = if duration_ms > 0 {
            (total_requests as f64) / (duration_ms as f64 / 1000.0)
        } else {
            0.0
        };

        Self {
            scenario_name: scenario_name.to_string(),
            total_requests,
            successful_requests,
            failed_requests,
            success_rate,
            avg_latency_ms,
            min_latency_ms,
            max_latency_ms,
            requests_per_second,
            total_duration_ms: duration_ms,
        }
    }

    pub fn to_csv(&self) -> String {
        format!(
            "{},{},{},{},{:.4},{:.2},{},{},{:.2},{}\n",
            self.scenario_name,
            self.total_requests,
            self.successful_requests,
            self.failed_requests,
            self.success_rate,
            self.avg_latency_ms,
            self.min_latency_ms,
            self.max_latency_ms,
            self.requests_per_second,
            self.total_duration_ms
        )
    }

    pub fn csv_header() -> &'static str {
        "scenario,total_requests,successful,failed,success_rate,avg_latency_ms,min_latency_ms,max_latency_ms,requests_per_sec,duration_ms\n"
    }
}

/// Load test runner
pub struct LoadTestRunner {
    scenario: LoadTestScenario,
    results: Arc<RwLock<Vec<LoadTestRequestResult>>>,
    counters: LoadTestCounters,
}

#[derive(Debug, Default)]
struct LoadTestCounters {
    total_requests: AtomicU64,
    successful_requests: AtomicU64,
    failed_requests: AtomicU64,
}

impl LoadTestRunner {
    pub fn new(scenario: LoadTestScenario) -> Self {
        Self {
            scenario,
            results: Arc::new(RwLock::new(Vec::new())),
            counters: LoadTestCounters::default(),
        }
    }

    /// Add a result to the results list
    pub async fn add_result(&self, result: LoadTestRequestResult) {
        self.results.write().await.push(result.clone());

        self.counters.total_requests.fetch_add(1, Ordering::Relaxed);
        if result.success {
            self.counters
                .successful_requests
                .fetch_add(1, Ordering::Relaxed);
        } else {
            self.counters
                .failed_requests
                .fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Get all results
    pub async fn get_results(&self) -> Vec<LoadTestRequestResult> {
        self.results.read().await.clone()
    }

    /// Get summary statistics
    pub async fn get_summary(&self, duration_ms: u64) -> LoadTestSummary {
        let results = self.get_results().await;
        LoadTestSummary::from_results(&self.scenario.name, &results, duration_ms)
    }

    /// Get current counters
    pub fn get_counters(&self) -> (u64, u64, u64) {
        (
            self.counters.total_requests.load(Ordering::Relaxed),
            self.counters.successful_requests.load(Ordering::Relaxed),
            self.counters.failed_requests.load(Ordering::Relaxed),
        )
    }
}

/// Simulates a session for load testing purposes
pub async fn simulate_session(
    runner: &Arc<LoadTestRunner>,
    session_id: String,
    num_requests: usize,
    think_time_ms: u64,
) {
    for request_num in 0..num_requests {
        let start = std::time::Instant::now();

        // Simulate request processing
        let success = simulate_request(request_num).await;
        let latency_ms = start.elapsed().as_millis() as u64;

        let result = LoadTestRequestResult {
            session_id: session_id.clone(),
            request_num,
            success,
            latency_ms,
            error: if success {
                None
            } else {
                Some("Simulated failure".to_string())
            },
        };

        runner.add_result(result).await;

        // Simulate think time between requests
        if think_time_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(think_time_ms)).await;
        }
    }
}

/// Simulates a single request (returns true for 95% success rate by default)
async fn simulate_request(request_num: usize) -> bool {
    // Simulate network latency
    tokio::time::sleep(tokio::time::Duration::from_micros(
        100 + (request_num % 100) as u64,
    ))
    .await;

    // 95% success rate
    request_num % 20 != 19
}

/// Run a load test scenario
pub async fn run_load_test(scenario: LoadTestScenario) -> LoadTestSummary {
    let runner = Arc::new(LoadTestRunner::new(scenario.clone()));
    let start = std::time::Instant::now();

    let mut handles = Vec::new();

    for session_num in 0..scenario.num_sessions {
        let runner = runner.clone();
        let handle = tokio::spawn(async move {
            let session_id = format!("session-{}", session_num);
            simulate_session(
                &runner,
                session_id,
                scenario.requests_per_session,
                scenario.think_time_ms,
            )
            .await;
        });
        handles.push(handle);
    }

    // Wait for all sessions to complete
    for handle in handles {
        let _ = handle.await;
    }

    let duration_ms = start.elapsed().as_millis() as u64;
    runner.get_summary(duration_ms).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_load_test_runner_new() {
        let scenario = LoadTestScenario::default();
        let runner = LoadTestRunner::new(scenario);

        let (total, success, failed) = runner.get_counters();
        assert_eq!(total, 0);
        assert_eq!(success, 0);
        assert_eq!(failed, 0);
    }

    #[tokio::test]
    async fn test_load_test_runner_add_result() {
        let scenario = LoadTestScenario::default();
        let runner = LoadTestRunner::new(scenario);

        let result = LoadTestRequestResult {
            session_id: "test-session".to_string(),
            request_num: 1,
            success: true,
            latency_ms: 100,
            error: None,
        };

        runner.add_result(result).await;

        let results = runner.get_results().await;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].session_id, "test-session");

        let (total, success, failed) = runner.get_counters();
        assert_eq!(total, 1);
        assert_eq!(success, 1);
        assert_eq!(failed, 0);
    }

    #[test]
    fn test_load_test_summary_from_results() {
        let results = vec![
            LoadTestRequestResult {
                session_id: "s1".to_string(),
                request_num: 1,
                success: true,
                latency_ms: 100,
                error: None,
            },
            LoadTestRequestResult {
                session_id: "s1".to_string(),
                request_num: 2,
                success: true,
                latency_ms: 200,
                error: None,
            },
            LoadTestRequestResult {
                session_id: "s1".to_string(),
                request_num: 3,
                success: false,
                latency_ms: 150,
                error: Some("fail".to_string()),
            },
        ];

        let summary = LoadTestSummary::from_results("test_scenario", &results, 1000);

        assert_eq!(summary.total_requests, 3);
        assert_eq!(summary.successful_requests, 2);
        assert_eq!(summary.failed_requests, 1);
        assert!((summary.success_rate - 0.667).abs() < 0.01);
        assert!((summary.avg_latency_ms - 150.0).abs() < 0.1);
        assert_eq!(summary.min_latency_ms, 100);
        assert_eq!(summary.max_latency_ms, 200);
    }

    #[test]
    fn test_load_test_summary_csv() {
        let summary = LoadTestSummary {
            scenario_name: "test".to_string(),
            total_requests: 100,
            successful_requests: 95,
            failed_requests: 5,
            success_rate: 0.95,
            avg_latency_ms: 50.0,
            min_latency_ms: 10,
            max_latency_ms: 200,
            requests_per_second: 100.0,
            total_duration_ms: 1000,
        };

        let csv = summary.to_csv();
        assert!(csv.contains("test"));
        assert!(csv.contains("100"));
        assert!(csv.contains("95"));
    }

    #[test]
    fn test_load_test_summary_csv_header() {
        let header = LoadTestSummary::csv_header();
        assert!(header.contains("scenario"));
        assert!(header.contains("success_rate"));
        assert!(header.contains("avg_latency_ms"));
    }

    #[tokio::test]
    async fn test_simulate_session() {
        let scenario = LoadTestScenario {
            name: "test".to_string(),
            num_sessions: 1,
            requests_per_session: 5,
            think_time_ms: 0,
            timeout_secs: 30,
        };
        let runner = Arc::new(LoadTestRunner::new(scenario));

        simulate_session(&runner, "test-session".to_string(), 5, 0).await;

        let results = runner.get_results().await;
        assert_eq!(results.len(), 5);
    }

    #[tokio::test]
    async fn test_run_load_test() {
        let scenario = LoadTestScenario {
            name: "quick_test".to_string(),
            num_sessions: 2,
            requests_per_session: 3,
            think_time_ms: 0,
            timeout_secs: 10,
        };

        let summary = run_load_test(scenario).await;

        assert_eq!(summary.total_requests, 6); // 2 sessions * 3 requests
        assert!(summary.success_rate > 0.0);
    }
}
