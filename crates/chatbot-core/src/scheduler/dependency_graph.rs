use std::collections::HashMap;

use super::types::ToolMetadata;

/// Dependency graph for tool execution ordering
#[derive(Debug, Clone, Default)]
pub struct DependencyGraph {
    nodes: HashMap<String, ToolMetadata>,
    edges: HashMap<String, Vec<String>>,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: HashMap::new(),
        }
    }

    pub fn add_tool(&mut self, metadata: ToolMetadata) {
        let name = metadata.name.clone();
        self.nodes.insert(name.clone(), metadata);
        self.edges.entry(name).or_default();
    }

    pub fn add_dependency(&mut self, tool: &str, depends_on: &str) {
        self.edges
            .entry(tool.to_string())
            .or_default()
            .push(depends_on.to_string());
    }

    pub fn get_ready_tools(&self, completed: &HashMap<String, bool>) -> Vec<String> {
        self.nodes
            .keys()
            .filter(|tool| {
                if completed.contains_key(*tool) {
                    return false;
                }
                self.edges
                    .get(*tool)
                    .map(|deps| deps.iter().all(|d| *completed.get(d).unwrap_or(&false)))
                    .unwrap_or(true)
            })
            .cloned()
            .collect()
    }

    pub fn get_metadata(&self, tool: &str) -> Option<&ToolMetadata> {
        self.nodes.get(tool)
    }
}
