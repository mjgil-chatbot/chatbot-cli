use std::collections::{HashMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use super::dependency_graph::DependencyGraph;
use super::types::*;

/// Tool scheduler with dependency tracking and parallel execution support
pub struct ToolScheduler {
    queue: VecDeque<ScheduledTool>,
    running: HashMap<String, ScheduledTool>,
    completed: HashMap<String, bool>,
    max_concurrent: usize,
    execution_order: ExecutionOrder,
    dependency_graph: DependencyGraph,
    tool_metadata: HashMap<String, ToolMetadata>,
    failed_tools: HashMap<String, ScheduledTool>,
}

impl ToolScheduler {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            running: HashMap::new(),
            completed: HashMap::new(),
            max_concurrent: 1,
            execution_order: ExecutionOrder::Sequential,
            dependency_graph: DependencyGraph::new(),
            tool_metadata: HashMap::new(),
            failed_tools: HashMap::new(),
        }
    }

    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        self.max_concurrent = max;
        self
    }

    pub fn with_execution_order(mut self, order: ExecutionOrder) -> Self {
        self.execution_order = order;
        self
    }

    pub fn with_dependency_graph(mut self, graph: DependencyGraph) -> Self {
        self.dependency_graph = graph;
        self
    }

    pub fn register_tool_metadata(&mut self, metadata: ToolMetadata) {
        self.tool_metadata.insert(metadata.name.clone(), metadata);
    }

    pub fn schedule(&mut self, tool_call: ToolCall) -> String {
        let deps = self
            .tool_metadata
            .get(&tool_call.name)
            .map(|m| m.dependencies.clone())
            .unwrap_or_default();

        let scheduled = ScheduledTool {
            tool_call,
            scheduled_at: current_time(),
            status: if deps.is_empty() {
                ScheduledToolStatus::Pending
            } else {
                ScheduledToolStatus::WaitingForDeps
            },
            dependencies: deps,
            retry_count: 0,
        };
        let id = scheduled.tool_call.id.clone();
        self.queue.push_back(scheduled);
        id
    }

    pub fn schedule_batch(&mut self, tool_calls: Vec<ToolCall>) -> Vec<String> {
        tool_calls.into_iter().map(|tc| self.schedule(tc)).collect()
    }

    pub fn dequeue_next(&mut self) -> Option<ScheduledTool> {
        if self.running.len() >= self.max_concurrent {
            return None;
        }

        // Check for tools that are ready (dependencies completed)
        for i in 0..self.queue.len() {
            if let Some(ready_idx) = self.find_ready_tool(i) {
                let mut tool = self.queue.remove(ready_idx).unwrap();
                tool.status = ScheduledToolStatus::Running;
                let id = tool.tool_call.id.clone();
                self.running.insert(id.clone(), tool.clone());
                return Some(tool);
            }
        }

        // Fallback to sequential if no ready tools
        if self.execution_order == ExecutionOrder::Sequential {
            self.queue.pop_front().map(|mut tool| {
                tool.status = ScheduledToolStatus::Running;
                let id = tool.tool_call.id.clone();
                self.running.insert(id.clone(), tool.clone());
                tool
            })
        } else {
            None
        }
    }

    fn find_ready_tool(&self, start_idx: usize) -> Option<usize> {
        for i in start_idx..self.queue.len() {
            let tool = &self.queue[i];
            if tool.status == ScheduledToolStatus::WaitingForDeps {
                let all_deps_done = tool
                    .dependencies
                    .iter()
                    .all(|dep| *self.completed.get(dep).unwrap_or(&false));
                if all_deps_done {
                    return Some(i);
                }
            } else if tool.status == ScheduledToolStatus::Pending {
                return Some(i);
            }
        }
        None
    }

    pub fn complete(&mut self, tool_call_id: &str, _result: &str) -> Option<ScheduledTool> {
        self.running.remove(tool_call_id).map(|mut tool| {
            tool.status = ScheduledToolStatus::Completed;
            self.completed.insert(tool_call_id.to_string(), true);
            tool
        })
    }

    pub fn fail(&mut self, tool_call_id: &str, _error: &str) -> Option<ScheduledTool> {
        self.running.remove(tool_call_id).map(|mut tool| {
            tool.status = ScheduledToolStatus::Failed;
            self.completed.insert(tool_call_id.to_string(), false);
            self.failed_tools
                .insert(tool_call_id.to_string(), tool.clone());
            tool
        })
    }

    pub fn retry(&mut self, tool_call_id: &str) -> bool {
        // Check if this tool failed and can be retried
        let was_failed = self
            .completed
            .get(tool_call_id)
            .map(|v| !*v)
            .unwrap_or(false);

        if was_failed {
            // Look up metadata for retry configuration
            let tool_name = self
                .failed_tools
                .get(tool_call_id)
                .map(|t| t.tool_call.name.clone());

            if let Some(name) = tool_name {
                let max_retries = self
                    .tool_metadata
                    .get(&name)
                    .map(|m| m.retry_count)
                    .unwrap_or(3);

                if let Some(tool) = self.failed_tools.get(tool_call_id) {
                    if tool.retry_count < max_retries {
                        // Reschedule for retry
                        let mut new_tool = tool.clone();
                        new_tool.status = ScheduledToolStatus::Pending;
                        new_tool.retry_count += 1;
                        self.queue.push_front(new_tool);
                        self.failed_tools.remove(tool_call_id);
                        self.completed.remove(tool_call_id);
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn cancel(&mut self, tool_call_id: &str) -> bool {
        if let Some(mut tool) = self.running.remove(tool_call_id) {
            tool.status = ScheduledToolStatus::Cancelled;
            true
        } else {
            self.queue.retain(|t| t.tool_call.id != tool_call_id);
            true
        }
    }

    pub fn cancel_all(&mut self) {
        self.queue.clear();
        for tool in self.running.values_mut() {
            tool.status = ScheduledToolStatus::Cancelled;
        }
    }

    pub fn get_pending_count(&self) -> usize {
        self.queue.len()
    }

    pub fn get_running_count(&self) -> usize {
        self.running.len()
    }

    pub fn is_idle(&self) -> bool {
        self.queue.is_empty() && self.running.is_empty()
    }

    pub fn get_ready_tools(&self) -> Vec<&ToolCall> {
        self.queue
            .iter()
            .filter(|t| {
                (t.status == ScheduledToolStatus::Pending
                    || t.status == ScheduledToolStatus::WaitingForDeps)
                    && t.dependencies
                        .iter()
                        .all(|d| *self.completed.get(d).unwrap_or(&false))
            })
            .map(|t| &t.tool_call)
            .collect()
    }

    /// Dequeue all tools that are ready to execute in parallel.
    /// Returns up to max_concurrent tools that have no dependencies blocking them.
    pub fn dequeue_parallel(&mut self) -> Vec<ScheduledTool> {
        let mut ready = Vec::new();
        let mut indices_to_remove = Vec::new();

        // Find all tools that are ready and can run in parallel
        for (i, tool) in self.queue.iter().enumerate() {
            if ready.len() >= self.max_concurrent {
                break;
            }

            // Check if tool is either Pending or WaitingForDeps with deps satisfied
            let deps_satisfied = tool
                .dependencies
                .iter()
                .all(|d| *self.completed.get(d).unwrap_or(&false));
            let is_ready = tool.status == ScheduledToolStatus::Pending
                || (tool.status == ScheduledToolStatus::WaitingForDeps && deps_satisfied);

            let can_parallel = self
                .tool_metadata
                .get(&tool.tool_call.name)
                .map(|m| m.can_parallelize)
                .unwrap_or(false);

            if is_ready && can_parallel {
                ready.push(tool.clone());
                indices_to_remove.push(i);
            }
        }

        // Remove the dequeued tools from the queue (in reverse order to maintain indices)
        for idx in indices_to_remove.into_iter().rev() {
            self.queue.remove(idx);
        }

        // Mark as running and add to running map
        for tool in &ready {
            let mut running_tool = tool.clone();
            running_tool.status = ScheduledToolStatus::Running;
            self.running.insert(tool.tool_call.id.clone(), running_tool);
        }

        ready
    }

    /// Dequeue a batch of tools for sequential execution.
    /// Returns up to max_concurrent tools respecting dependencies.
    pub fn dequeue_batch(&mut self, batch_size: usize) -> Vec<ScheduledTool> {
        let mut batch = Vec::new();

        while batch.len() < batch_size && batch.len() < self.max_concurrent {
            if let Some(tool) = self.dequeue_next() {
                batch.push(tool);
            } else {
                break;
            }
        }

        batch
    }

    pub fn can_execute_in_parallel(&self, tool_name: &str) -> bool {
        self.tool_metadata
            .get(tool_name)
            .map(|m| m.can_parallelize)
            .unwrap_or(false)
    }

    pub fn get_completed_results(&self) -> HashMap<String, String> {
        // This would be populated from actual execution results
        HashMap::new()
    }
}

impl Default for ToolScheduler {
    fn default() -> Self {
        Self::new()
    }
}

fn current_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
