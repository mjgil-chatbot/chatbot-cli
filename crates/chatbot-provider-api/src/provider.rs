use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

use crate::adapter::{ChatRequest, ChatResponse};
use crate::stream::StreamingResponse;
use crate::Result;

/// Description of a tool that a provider can execute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Core trait for all model providers.
#[async_trait]
pub trait ModelProvider: Send + Sync {
    async fn chat(&self, request: ChatRequest) -> Result<ChatResponse>;
    async fn streaming_chat(&self, request: ChatRequest) -> Result<StreamingResponse>;
    async fn count_tokens(&self, text: &str) -> Result<usize>;
    fn provider_name(&self) -> &str;
    fn supports_structured_output(&self) -> bool;
    fn supports_streaming(&self) -> bool;
    fn supports_tool_calls(&self) -> bool;
}

pub struct ModelCatalog {
    aliases: HashMap<String, ModelAlias>,
    providers: HashMap<String, Box<dyn ModelProvider>>,
}

impl fmt::Debug for ModelCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelCatalog")
            .field("aliases", &self.aliases)
            .field("providers", &self.providers.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct ModelAlias {
    pub provider: String,
    pub model: String,
}

impl ModelCatalog {
    pub fn new() -> Self {
        Self {
            aliases: HashMap::new(),
            providers: HashMap::new(),
        }
    }

    pub fn register_alias(&mut self, alias: String, provider: String, model: String) {
        self.aliases.insert(alias, ModelAlias { provider, model });
    }

    pub fn register_provider(&mut self, name: String, provider: Box<dyn ModelProvider>) {
        self.providers.insert(name, provider);
    }

    pub fn resolve(&self, alias: &str) -> Option<(&dyn ModelProvider, &str)> {
        let ModelAlias { provider, model } = self.aliases.get(alias)?;
        let provider = self.providers.get(provider.as_str())?;
        Some((provider.as_ref(), model.as_str()))
    }
}

impl Default for ModelCatalog {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingRules {
    pub small_edits: String,
    pub repo_analysis: String,
    pub security_review: String,
    pub cost_sensitive: String,
}

impl Default for RoutingRules {
    fn default() -> Self {
        Self {
            small_edits: "openai:gpt-5.3-codex-spark".to_string(),
            repo_analysis: "gemini:gemini-3-pro".to_string(),
            security_review: "openai:gpt-5.5".to_string(),
            cost_sensitive: "qwen:qwen3.6-plus".to_string(),
        }
    }
}

pub struct Router {
    catalog: ModelCatalog,
    routing_rules: RoutingRules,
    fallback_chain: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum TaskType {
    SmallEdit,
    RepoAnalysis,
    SecurityReview,
    CostSensitive,
    Custom(String),
}

impl Router {
    pub fn new(
        catalog: ModelCatalog,
        routing_rules: RoutingRules,
        fallback_chain: Vec<String>,
    ) -> Self {
        Self {
            catalog,
            routing_rules,
            fallback_chain,
        }
    }

    pub fn route(&self, task_type: TaskType) -> Option<(&dyn ModelProvider, &str)> {
        let alias = match task_type {
            TaskType::SmallEdit => &self.routing_rules.small_edits,
            TaskType::RepoAnalysis => &self.routing_rules.repo_analysis,
            TaskType::SecurityReview => &self.routing_rules.security_review,
            TaskType::CostSensitive => &self.routing_rules.cost_sensitive,
            TaskType::Custom(ref alias) => alias,
        };

        self.catalog.resolve(alias).or_else(|| {
            for fallback in &self.fallback_chain {
                if let Some(result) = self.catalog.resolve(fallback) {
                    return Some(result);
                }
            }
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_routing_rules_default() {
        let rules = RoutingRules::default();
        assert_eq!(rules.small_edits, "openai:gpt-5.3-codex-spark");
        assert_eq!(rules.repo_analysis, "gemini:gemini-3-pro");
    }

    #[test]
    fn test_model_catalog_alias_resolution() {
        let mut catalog = ModelCatalog::new();
        catalog.register_alias(
            "fast".to_string(),
            "openai".to_string(),
            "gpt-5.3".to_string(),
        );
        let resolved = catalog.resolve("fast");
        assert!(resolved.is_none());
    }
}
