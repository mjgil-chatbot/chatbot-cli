use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicensePolicy {
    pub allowed_licenses: HashSet<String>,
    pub denied_licenses: HashSet<String>,
    pub denied_crates: HashSet<String>,
    pub allowed_crates: HashSet<String>,
    pub provenance_required: bool,
}

impl Default for LicensePolicy {
    fn default() -> Self {
        Self {
            allowed_licenses: [
                "MIT".to_string(),
                "Apache-2.0".to_string(),
                "BSD-2-Clause".to_string(),
                "BSD-3-Clause".to_string(),
                "CC0-1.0".to_string(),
                "CC-BY-4.0".to_string(),
                "ISC".to_string(),
                "Zlib".to_string(),
            ]
            .into_iter()
            .collect(),
            denied_licenses: [
                "GPL-1.0".to_string(),
                "GPL-2.0".to_string(),
                "GPL-3.0".to_string(),
                "LGPL-2.0".to_string(),
                "LGPL-2.1".to_string(),
                "LGPL-3.0".to_string(),
                "AGPL-1.0".to_string(),
                "AGPL-3.0".to_string(),
                "SSPL-1.0".to_string(),
                "BSL-1.0".to_string(),
            ]
            .into_iter()
            .collect(),
            denied_crates: ["rand".to_string(), "libc".to_string()]
                .into_iter()
                .collect(),
            allowed_crates: HashSet::new(),
            provenance_required: false,
        }
    }
}

impl LicensePolicy {
    pub fn load() -> Self {
        Self::default()
    }

    pub fn is_license_allowed(&self, license: &str) -> bool {
        let normalized = Self::normalize_license(license);

        if self.denied_licenses.contains(&normalized) {
            return false;
        }

        self.allowed_licenses.contains(&normalized) || self.allowed_licenses.contains("*")
    }

    pub fn is_crate_allowed(&self, crate_name: &str) -> bool {
        if self.denied_crates.contains(crate_name) {
            return false;
        }

        self.allowed_crates.is_empty() || self.allowed_crates.contains(crate_name)
    }

    fn normalize_license(license: &str) -> String {
        license
            .replace("OR", " OR ")
            .replace("AND", " AND ")
            .replace("(", "")
            .replace(")", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn validate_crate(&self, name: &str, license: &str) -> ValidationResult {
        if !self.is_crate_allowed(name) {
            return ValidationResult::Denied {
                reason: format!("crate '{} is on the denied list", name),
            };
        }

        if !self.is_license_allowed(license) {
            return ValidationResult::Denied {
                reason: format!("license '{}' for crate '{}' is not allowed", license, name),
            };
        }

        ValidationResult::Allowed
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValidationResult {
    Allowed,
    Denied { reason: String },
}

pub struct LicenseChecker;

impl LicenseChecker {
    pub fn check_policy(path: &Path) -> Vec<PolicyViolation> {
        let mut violations = Vec::new();

        if !path.exists() {
            return violations;
        }

        let policy = LicensePolicy::load();
        violations.extend(Self::check_cargo_toml(path, &policy));

        violations
    }

    fn check_cargo_toml(path: &Path, policy: &LicensePolicy) -> Vec<PolicyViolation> {
        let mut violations = Vec::new();

        if let Ok(content) = std::fs::read_to_string(path) {
            if let Ok(toml) = content.parse::<toml::Value>() {
                if let Some(dependencies) = toml.get("dependencies").and_then(|d| d.as_table()) {
                    for (name, detail) in dependencies {
                        if let Some(version) = detail.get("version").and_then(|v| v.as_str()) {
                            if let Some(license) = detail.get("license").and_then(|l| l.as_str()) {
                                let full_name = format!("{}@{}", name, version);
                                match policy.validate_crate(name, license) {
                                    ValidationResult::Denied { reason } => {
                                        violations.push(PolicyViolation {
                                            crate_name: full_name,
                                            violation_type: ViolationType::LicenseNotAllowed,
                                            details: reason,
                                        });
                                    }
                                    ValidationResult::Allowed => {}
                                }
                            }
                        }
                    }
                }
            }
        }

        violations
    }
}

#[derive(Debug, Clone)]
pub struct PolicyViolation {
    pub crate_name: String,
    pub violation_type: ViolationType,
    pub details: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ViolationType {
    LicenseNotAllowed,
    DeniedCrate,
    MissingLicense,
    ProvenanceRequired,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_policy_allows_mit() {
        let policy = LicensePolicy::default();
        assert!(policy.is_license_allowed("MIT"));
    }

    #[test]
    fn test_default_policy_allows_apache() {
        let policy = LicensePolicy::default();
        assert!(policy.is_license_allowed("Apache-2.0"));
    }

    #[test]
    fn test_default_policy_denies_gpl() {
        let policy = LicensePolicy::default();
        assert!(!policy.is_license_allowed("GPL-3.0"));
    }

    #[test]
    fn test_default_policy_allows_permissive() {
        let policy = LicensePolicy::default();
        assert!(policy.is_license_allowed("BSD-3-Clause"));
        assert!(policy.is_license_allowed("ISC"));
    }

    #[test]
    fn test_normalize_license_with_or() {
        let normalized = LicensePolicy::normalize_license("MIT OR Apache-2.0");
        assert!(normalized.contains("MIT"));
        assert!(normalized.contains("Apache-2.0"));
    }

    #[test]
    fn test_crate_allowed() {
        let policy = LicensePolicy::default();
        assert!(policy.is_crate_allowed("tokio"));
        assert!(policy.is_crate_allowed("serde"));
    }

    #[test]
    fn test_denied_crate_blocked() {
        let policy = LicensePolicy::default();
        assert!(!policy.is_crate_allowed("rand"));
    }

    #[test]
    fn test_validate_crate_allowed() {
        let policy = LicensePolicy::default();
        assert_eq!(
            policy.validate_crate("tokio", "MIT"),
            ValidationResult::Allowed
        );
    }

    #[test]
    fn test_validate_crate_denied_license() {
        let policy = LicensePolicy::default();
        assert_eq!(
            policy.validate_crate("some-crate", "GPL-3.0"),
            ValidationResult::Denied {
                reason: "license 'GPL-3.0' for crate 'some-crate' is not allowed".to_string()
            }
        );
    }

    #[test]
    fn test_validate_crate_denied_crate() {
        let policy = LicensePolicy::default();
        assert_eq!(
            policy.validate_crate("rand", "MIT"),
            ValidationResult::Denied {
                reason: "crate 'rand is on the denied list".to_string()
            }
        );
    }

    #[test]
    fn test_compound_license_with_and() {
        let _policy = LicensePolicy::default();
        let normalized = LicensePolicy::normalize_license("MIT AND BSD-3-Clause");
        assert!(normalized.contains("MIT"));
        assert!(normalized.contains("BSD-3-Clause"));
    }
}
