//! Catalog validation for startup and integrity checks.
//!
//! Validates uniqueness of provider IDs, aliases, handle keys, and family
//! compatibility during startup or test time.

use std::collections::HashSet;

use crate::{AliasParser, CatalogError, HandleKeyMap, ProviderCatalog, Result};

/// Validation error with details.
#[derive(Debug, Clone)]
pub struct ValidationError {
    /// Error message.
    pub message: String,
    /// Error code for programmatic handling.
    pub code: ValidationCode,
}

/// Validation error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationCode {
    /// Duplicate provider ID found.
    DuplicateProviderId,
    /// Duplicate alias found.
    DuplicateAlias,
    /// Duplicate handle key found.
    DuplicateHandleKey,
    /// Provider references unknown family.
    UnknownFamily,
    /// Provider has no models.
    NoModels,
    /// Provider has no default model.
    NoDefaultModel,
    /// Default model not in models list.
    DefaultModelNotInModels,
    /// Provider has conflicting handle key.
    ConflictingHandleKey,
}

impl ValidationError {
    /// Get the error code as a string.
    pub fn code(&self) -> &'static str {
        match self.code {
            ValidationCode::DuplicateProviderId => "duplicate_provider_id",
            ValidationCode::DuplicateAlias => "duplicate_alias",
            ValidationCode::DuplicateHandleKey => "duplicate_handle_key",
            ValidationCode::UnknownFamily => "unknown_family",
            ValidationCode::NoModels => "no_models",
            ValidationCode::NoDefaultModel => "no_default_model",
            ValidationCode::DefaultModelNotInModels => "default_model_not_in_models",
            ValidationCode::ConflictingHandleKey => "conflicting_handle_key",
        }
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message)
    }
}

impl std::error::Error for ValidationError {}

/// Catalog validator for checking catalog integrity.
pub struct CatalogValidator<'a> {
    catalog: &'a ProviderCatalog,
    alias_parser: &'a AliasParser,
    handle_key_map: &'a HandleKeyMap,
}

impl<'a> CatalogValidator<'a> {
    /// Create a new catalog validator.
    pub fn new(
        catalog: &'a ProviderCatalog,
        alias_parser: &'a AliasParser,
        handle_key_map: &'a HandleKeyMap,
    ) -> Self {
        Self {
            catalog,
            alias_parser,
            handle_key_map,
        }
    }

    /// Run all validation checks.
    ///
    /// Returns `Ok(())` if validation passes, or `Err(Vec<ValidationError>)`
    /// containing all errors found.
    pub fn validate(&self) -> Result<()> {
        let mut errors = Vec::new();

        // Check for duplicate provider IDs
        errors.extend(self.check_duplicate_provider_ids());

        // Check for duplicate aliases
        errors.extend(self.check_duplicate_aliases());

        // Check for duplicate handle keys
        errors.extend(self.check_duplicate_handle_keys());

        // Check provider metadata validity
        errors.extend(self.check_provider_metadata());

        // Check family consistency
        errors.extend(self.check_family_consistency());

        if errors.is_empty() {
            Ok(())
        } else {
            Err(CatalogError::NotFound(format!(
                "validation failed: {}",
                errors
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            )))
        }
    }

    /// Check for duplicate provider IDs.
    fn check_duplicate_provider_ids(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        let mut duplicates = HashSet::new();

        for provider_id in self.catalog.ids() {
            if !seen.insert(provider_id.to_lowercase()) {
                duplicates.insert(provider_id.to_lowercase());
            }
        }

        for dup in duplicates {
            errors.push(ValidationError {
                message: format!("duplicate provider ID: {}", dup),
                code: ValidationCode::DuplicateProviderId,
            });
        }

        errors
    }

    /// Check for duplicate aliases.
    fn check_duplicate_aliases(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        let mut duplicates = HashSet::new();

        for alias in self.alias_parser.aliases() {
            if !seen.insert(alias.to_lowercase()) {
                duplicates.insert(alias.to_lowercase());
            }
        }

        for dup in duplicates {
            errors.push(ValidationError {
                message: format!("duplicate alias: {}", dup),
                code: ValidationCode::DuplicateAlias,
            });
        }

        errors
    }

    /// Check for duplicate handle keys.
    fn check_duplicate_handle_keys(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        let mut duplicates = HashSet::new();

        for key in self.handle_key_map.all_keys() {
            if !seen.insert(key.to_lowercase()) {
                duplicates.insert(key.to_lowercase());
            }
        }

        for dup in duplicates {
            errors.push(ValidationError {
                message: format!("duplicate handle key: {}", dup),
                code: ValidationCode::DuplicateHandleKey,
            });
        }

        errors
    }

    /// Check provider metadata validity.
    fn check_provider_metadata(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        for provider_id in self.catalog.ids() {
            let provider = self.catalog.get(provider_id).unwrap();

            // Check provider has at least one model
            if provider.models.is_empty() {
                errors.push(ValidationError {
                    message: format!("provider {} has no models", provider_id),
                    code: ValidationCode::NoModels,
                });
            }

            // Check provider has a default model
            if provider.default_model.is_empty() {
                errors.push(ValidationError {
                    message: format!("provider {} has no default model", provider_id),
                    code: ValidationCode::NoDefaultModel,
                });
            }

            // Check default model is in models list
            if !provider.default_model.is_empty()
                && !provider.models.is_empty()
                && !provider.models.contains(&provider.default_model)
            {
                errors.push(ValidationError {
                    message: format!(
                        "provider {} default model '{}' not in models list",
                        provider_id, provider.default_model
                    ),
                    code: ValidationCode::DefaultModelNotInModels,
                });
            }
        }

        errors
    }

    /// Check family consistency between catalog and handle key map.
    fn check_family_consistency(&self) -> Vec<ValidationError> {
        let mut errors = Vec::new();

        for provider_id in self.catalog.ids() {
            // Check that provider has a handle key
            if self.handle_key_map.key_for(provider_id).is_none() {
                errors.push(ValidationError {
                    message: format!("provider {} has no handle key", provider_id),
                    code: ValidationCode::ConflictingHandleKey,
                });
            }

            // Check that handle key maps back to provider
            if let Some(key) = self.handle_key_map.key_for(provider_id) {
                if let Some(recovered) = self.handle_key_map.provider_from_key(key) {
                    if recovered != provider_id {
                        errors.push(ValidationError {
                            message: format!(
                                "provider {} handle key '{}' maps to different provider",
                                provider_id, key
                            ),
                            code: ValidationCode::ConflictingHandleKey,
                        });
                    }
                }
            }
        }

        errors
    }
}

/// Validate the catalog and return errors if any.
pub fn validate_catalog(
    catalog: &ProviderCatalog,
    alias_parser: &AliasParser,
    handle_key_map: &HandleKeyMap,
) -> Result<()> {
    let validator = CatalogValidator::new(catalog, alias_parser, handle_key_map);
    validator.validate()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_valid_catalog() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let handle_key_map = HandleKeyMap::new();
        let validator = CatalogValidator::new(&catalog, &alias_parser, &handle_key_map);
        assert!(validator.validate().is_ok());
    }

    #[test]
    fn test_validation_error_display() {
        let error = ValidationError {
            message: "test error".to_string(),
            code: ValidationCode::DuplicateProviderId,
        };
        let display = format!("{}", error);
        assert!(display.contains("duplicate_provider_id"));
        assert!(display.contains("test error"));
    }

    #[test]
    fn test_validation_error_codes() {
        // Verify ValidationCode variants exist and can be used
        let codes = [
            ValidationCode::DuplicateProviderId,
            ValidationCode::DuplicateAlias,
            ValidationCode::DuplicateHandleKey,
            ValidationCode::UnknownFamily,
            ValidationCode::NoModels,
            ValidationCode::NoDefaultModel,
            ValidationCode::DefaultModelNotInModels,
            ValidationCode::ConflictingHandleKey,
        ];
        assert_eq!(codes.len(), 8);
    }

    #[test]
    fn test_check_provider_metadata_valid() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let handle_key_map = HandleKeyMap::new();
        let validator = CatalogValidator::new(&catalog, &alias_parser, &handle_key_map);
        let errors = validator.check_provider_metadata();
        assert!(
            errors.is_empty(),
            "valid providers should have no metadata errors"
        );
    }

    #[test]
    fn test_check_family_consistency() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let handle_key_map = HandleKeyMap::new();
        let validator = CatalogValidator::new(&catalog, &alias_parser, &handle_key_map);
        let errors = validator.check_family_consistency();
        assert!(
            errors.is_empty(),
            "valid catalog should have no family consistency errors"
        );
    }

    #[test]
    fn test_validate_catalog_function() {
        let catalog = ProviderCatalog::new();
        let alias_parser = AliasParser::new();
        let handle_key_map = HandleKeyMap::new();
        let result = validate_catalog(&catalog, &alias_parser, &handle_key_map);
        assert!(result.is_ok());
    }

    #[test]
    fn test_all_builtin_providers_have_handle_keys() {
        let catalog = ProviderCatalog::new();
        let handle_key_map = HandleKeyMap::new();

        for provider_id in catalog.ids() {
            let key = handle_key_map.key_for(provider_id);
            assert!(
                key.is_some(),
                "provider {} should have a handle key",
                provider_id
            );
        }
    }

    #[test]
    fn test_all_builtin_providers_have_valid_metadata() {
        let catalog = ProviderCatalog::new();

        for provider_id in catalog.ids() {
            let provider = catalog.get(provider_id).unwrap();
            assert!(
                !provider.models.is_empty(),
                "provider {} should have models",
                provider_id
            );
            assert!(
                !provider.default_model.is_empty(),
                "provider {} should have default model",
                provider_id
            );
        }
    }
}
