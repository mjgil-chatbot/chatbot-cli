//! Provider catalog crate for chatbot.
//!
//! Owns: built-in provider metadata, alias parsing, family lookup, default model metadata,
//! capability metadata, provider handle key mapping, config-to-provider resolution,
//! CLI shorthand resolution, catalog validation. Must NOT own: transport execution, transcript storage.

pub mod alias;
pub mod catalog;
pub mod family;
pub mod handle_key;
pub mod resolve;
pub mod shorthand;
pub mod validation;

pub use alias::AliasParser;
pub use catalog::{ProviderCatalog, ProviderMetadata};
pub use family::{Confidence, Family, FamilyHint, FamilyLookup};
pub use handle_key::{HandleKeyMap, HANDLE_KEY_PREFIX};
pub use resolve::{AuthStrategy, ProviderConfigInput, ProviderResolver, ResolvedProvider};
pub use shorthand::{ShorthandParser, ShorthandResolution};
pub use validation::{validate_catalog, CatalogValidator, ValidationCode, ValidationError};

use thiserror::Error;

/// Errors that can occur in catalog operations.
#[derive(Error, Debug)]
pub enum CatalogError {
    #[error("Provider not found: {0}")]
    NotFound(String),

    #[error("Alias parse error: {0}")]
    AliasParse(String),

    #[error("Family error: {0}")]
    Family(String),
}

/// Result type for catalog operations.
pub type Result<T> = std::result::Result<T, CatalogError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_catalog_error_display() {
        let err = CatalogError::NotFound("unknown".into());
        assert!(err.to_string().contains("Provider not found"));
    }

    #[test]
    fn test_catalog_result_is_ok() {
        let result: Result<i32> = Ok(42);
        assert!(result.is_ok());
    }

    #[test]
    fn test_catalog_result_is_err() {
        let result: Result<i32> = Err(CatalogError::AliasParse("bad alias".into()));
        assert!(result.is_err());
    }
}
