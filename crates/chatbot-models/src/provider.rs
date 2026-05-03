//! Provider trait and catalog types - re-exported from chatbot_provider_api.
//!
//! This module exists for backward compatibility during the migration
//! from chatbot-models to chatbot-provider-api (Task 8).

pub use chatbot_provider_api::provider::{
    ModelAlias, ModelCatalog, ModelProvider, Router, RoutingRules, TaskType, ToolDefinition,
};
