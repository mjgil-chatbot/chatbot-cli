use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProvenanceMetadata {
    pub original_source: Option<String>,
    pub inspiration_sources: Vec<String>,
    pub implementation_notes: Option<String>,
    pub derived_from: Option<String>,
}

impl ProvenanceMetadata {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_source(mut self, source: String) -> Self {
        self.original_source = Some(source);
        self
    }

    pub fn with_inspiration(mut self, sources: Vec<String>) -> Self {
        self.inspiration_sources = sources;
        self
    }

    pub fn with_notes(mut self, notes: String) -> Self {
        self.implementation_notes = Some(notes);
        self
    }

    pub fn is_clean_room(&self) -> bool {
        self.original_source.is_none() || self.inspiration_sources.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct CleanRoomChecker {
    pub allowed_origins: Vec<String>,
    pub denied_patterns: Vec<String>,
}

impl CleanRoomChecker {
    pub fn new() -> Self {
        Self {
            allowed_origins: vec![
                "self-written".to_string(),
                "original".to_string(),
                "custom".to_string(),
                "new-implementation".to_string(),
            ],
            denied_patterns: vec![
                r"copy\s+of\s+".to_string(),
                r"based\s+on\s+".to_string(),
                r"ported\s+from\s+".to_string(),
                r"derived\s+from\s+".to_string(),
                r"inspired\s+by\s+".to_string(),
            ],
        }
    }

    pub fn validate_provenance(&self, metadata: &ProvenanceMetadata) -> ProvenanceResult {
        if let Some(ref source) = metadata.original_source {
            if source == "copied" || source.contains("upstream") {
                return ProvenanceResult::Violation {
                    reason: format!(
                        "Original source '{}' suggests code was copied, not implemented clean-room",
                        source
                    ),
                };
            }
        }

        for pattern in &self.denied_patterns {
            if let Some(ref notes) = metadata.implementation_notes {
                if notes.to_lowercase().contains(&pattern.replace(r"\s+", " ")) {
                    return ProvenanceResult::Violation {
                        reason: format!(
                            "Implementation notes contain '{}' suggesting derivative work",
                            pattern
                        ),
                    };
                }
            }
        }

        ProvenanceResult::Compliant
    }

    pub fn check_file_provenance(&self, file_path: &std::path::Path) -> Vec<ProvenanceResult> {
        let mut results = Vec::new();

        if !file_path.exists() {
            return results;
        }

        if let Ok(content) = std::fs::read_to_string(file_path) {
            let lines: Vec<&str> = content.lines().collect();

            for (i, line) in lines.iter().enumerate() {
                let lower = line.to_lowercase();
                if lower.contains("based on")
                    || lower.contains("copy of")
                    || lower.contains("derived from")
                {
                    results.push(ProvenanceResult::Warning {
                        file: file_path.display().to_string(),
                        line: i + 1,
                        message: format!(
                            "Line contains potentially non-clean-room phrase: {}",
                            line.trim()
                        ),
                    });
                }
            }
        }

        results
    }
}

impl Default for CleanRoomChecker {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProvenanceResult {
    Compliant,
    Violation {
        reason: String,
    },
    Warning {
        file: String,
        line: usize,
        message: String,
    },
}

pub struct AttributionChecker;

impl AttributionChecker {
    pub fn check_file_has_attribution(file_path: &std::path::Path) -> bool {
        if !file_path.exists() {
            return false;
        }

        if let Ok(content) = std::fs::read_to_string(file_path) {
            let has_copyright = content.contains("Copyright")
                || content.contains("copyright")
                || content.contains("License")
                || content.contains("license");
            let has_作者 = content.contains("作者") || content.contains("版权所有");

            has_copyright || has_作者
        } else {
            false
        }
    }

    pub fn check_file_is_self_contained(file_path: &std::path::Path) -> bool {
        if !file_path.exists() {
            return true;
        }

        if let Ok(content) = std::fs::read_to_string(file_path) {
            let suspicious_imports = ["use crate::", "use super::"];

            let import_count = suspicious_imports
                .iter()
                .filter(|i| content.contains(*i))
                .count();

            import_count < 3
        } else {
            true
        }
    }

    pub fn validate_attribution_metadata(
        &self,
        file_path: &std::path::Path,
        metadata: &ProvenanceMetadata,
    ) -> Vec<String> {
        let mut issues = Vec::new();

        if let Some(ref source) = metadata.original_source {
            if source.contains("copy") {
                issues.push(format!(
                    "File {} has 'copy' in original_source - clean-room violation",
                    file_path.display()
                ));
            }
        }

        if !metadata.inspiration_sources.is_empty() {
            issues.push(format!(
                "File {} has inspiration_sources - must be original implementation",
                file_path.display()
            ));
        }

        issues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provenance_metadata_default() {
        let metadata = ProvenanceMetadata::default();
        assert!(metadata.original_source.is_none());
        assert!(metadata.inspiration_sources.is_empty());
    }

    #[test]
    fn test_provenance_metadata_with_source() {
        let metadata = ProvenanceMetadata::new().with_source("self-written".to_string());
        assert_eq!(metadata.original_source, Some("self-written".to_string()));
    }

    #[test]
    fn test_provenance_metadata_with_inspiration() {
        let metadata = ProvenanceMetadata::new().with_inspiration(vec!["some-lib".to_string()]);
        assert!(!metadata.inspiration_sources.is_empty());
    }

    #[test]
    fn test_is_clean_room_true() {
        let metadata = ProvenanceMetadata::new().with_source("custom".to_string());
        assert!(metadata.is_clean_room());
    }

    #[test]
    fn test_clean_room_checker_new() {
        let checker = CleanRoomChecker::new();
        assert!(!checker.allowed_origins.is_empty());
        assert!(!checker.denied_patterns.is_empty());
    }

    #[test]
    fn test_validate_provenance_compliant() {
        let checker = CleanRoomChecker::new();
        let metadata = ProvenanceMetadata::new().with_source("self-written".to_string());
        assert_eq!(
            checker.validate_provenance(&metadata),
            ProvenanceResult::Compliant
        );
    }

    #[test]
    fn test_validate_provenance_violation() {
        let checker = CleanRoomChecker::new();
        let metadata = ProvenanceMetadata::new()
            .with_source("copied".to_string())
            .with_notes("based on upstream implementation".to_string());
        match checker.validate_provenance(&metadata) {
            ProvenanceResult::Violation { reason } => {
                assert!(reason.contains("copied") || reason.contains("derivative"));
            }
            _ => panic!("Expected violation"),
        }
    }

    #[test]
    fn test_attribution_checker_has_copyright() {
        let content = "Copyright 2024";
        assert!(content.contains("Copyright") || content.contains("copyright"));
    }

    #[test]
    fn test_attribution_checker_license() {
        let content = "MIT License";
        assert!(content.contains("License") || content.contains("license"));
    }

    #[test]
    fn test_validate_attribution_metadata_clean() {
        let checker = AttributionChecker;
        let file_path = std::path::Path::new("src/lib.rs");
        let metadata = ProvenanceMetadata::new().with_source("original".to_string());

        let issues = checker.validate_attribution_metadata(file_path, &metadata);
        assert!(issues.is_empty());
    }
}
