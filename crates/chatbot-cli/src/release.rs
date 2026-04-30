use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseMetadata {
    pub version: String,
    pub commit: String,
    pub target: String,
    pub built_at: String,
    pub artifacts: HashMap<String, ArtifactInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactInfo {
    pub name: String,
    pub platform: String,
    pub arch: String,
    pub extension: String,
    pub checksum_file: String,
}

impl ReleaseMetadata {
    pub fn new(version: String, commit: String, target: String) -> Self {
        Self {
            version,
            commit,
            target,
            built_at: chrono::Utc::now().to_rfc3339(),
            artifacts: HashMap::new(),
        }
    }

    pub fn add_artifact(&mut self, platform: &str, arch: &str, extension: &str) -> ArtifactInfo {
        let name = format!("chatbot-{}-{}", platform, arch);
        let artifact = ArtifactInfo {
            name: name.clone(),
            platform: platform.to_string(),
            arch: arch.to_string(),
            extension: extension.to_string(),
            checksum_file: format!("{}.sha256", name),
        };
        self.artifacts.insert(name, artifact.clone());
        artifact
    }

    pub fn get_supported_platforms() -> Vec<PlatformInfo> {
        vec![
            PlatformInfo {
                id: "linux-x86_64".to_string(),
                name: "Linux x86_64".to_string(),
                arch: "x86_64".to_string(),
                target: "x86_64-unknown-linux-gnu".to_string(),
                extension: "".to_string(),
            },
            PlatformInfo {
                id: "macos-x86_64".to_string(),
                name: "macOS x86_64".to_string(),
                arch: "x86_64".to_string(),
                target: "x86_64-apple-darwin".to_string(),
                extension: "".to_string(),
            },
            PlatformInfo {
                id: "macos-arm64".to_string(),
                name: "macOS ARM64".to_string(),
                arch: "aarch64".to_string(),
                target: "aarch64-apple-darwin".to_string(),
                extension: "".to_string(),
            },
            PlatformInfo {
                id: "windows-x86_64".to_string(),
                name: "Windows x86_64".to_string(),
                arch: "x86_64".to_string(),
                target: "x86_64-pc-windows-msvc".to_string(),
                extension: ".exe".to_string(),
            },
        ]
    }
}

#[derive(Debug, Clone)]
pub struct PlatformInfo {
    pub id: String,
    pub name: String,
    pub arch: String,
    pub target: String,
    pub extension: String,
}

pub struct ReleaseBuilder {
    version: String,
    commit: String,
}

impl ReleaseBuilder {
    pub fn new() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            commit: env!("GIT_REV").to_string(),
        }
    }

    pub fn with_version(mut self, version: String) -> Self {
        self.version = version;
        self
    }

    pub fn with_commit(mut self, commit: String) -> Self {
        self.commit = commit;
        self
    }

    pub fn build(&self) -> ReleaseMetadata {
        ReleaseMetadata::new(
            self.version.clone(),
            self.commit.clone(),
            std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string()),
        )
    }
}

impl Default for ReleaseBuilder {
    fn default() -> Self {
        Self::new()
    }
}

use sha2::{Digest, Sha256};

pub struct ChecksumGenerator;

impl ChecksumGenerator {
    pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
        use std::io::Read;

        let mut file = std::fs::File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        let mut hasher = Sha256::new();
        hasher.update(&buffer);
        let result = hasher.finalize();
        Ok(hex::encode(result))
    }

    pub fn verify_file(path: &std::path::Path, expected: &str) -> bool {
        match Self::sha256_file(path) {
            Ok(hash) => hash == expected,
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_release_metadata_new() {
        let metadata = ReleaseMetadata::new(
            "1.0.0".to_string(),
            "abc1234".to_string(),
            "x86_64-unknown-linux-gnu".to_string(),
        );

        assert_eq!(metadata.version, "1.0.0");
        assert_eq!(metadata.commit, "abc1234");
        assert_eq!(metadata.target, "x86_64-unknown-linux-gnu");
        assert!(metadata.artifacts.is_empty());
    }

    #[test]
    fn test_add_artifact() {
        let mut metadata = ReleaseMetadata::new(
            "1.0.0".to_string(),
            "abc1234".to_string(),
            "x86_64-unknown-linux-gnu".to_string(),
        );

        let artifact = metadata.add_artifact("linux", "x86_64", "");
        assert_eq!(artifact.platform, "linux");
        assert_eq!(artifact.arch, "x86_64");
        assert!(metadata.artifacts.len() == 1);
    }

    #[test]
    fn test_supported_platforms() {
        let platforms = ReleaseMetadata::get_supported_platforms();
        assert!(platforms.len() >= 4);
        assert!(platforms.iter().any(|p| p.id == "linux-x86_64"));
        assert!(platforms.iter().any(|p| p.id == "macos-arm64"));
        assert!(platforms.iter().any(|p| p.id == "windows-x86_64"));
    }

    #[test]
    fn test_release_builder_default() {
        let builder = ReleaseBuilder::default();
        let metadata = builder.build();
        assert_eq!(metadata.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn test_release_builder_custom() {
        let builder = ReleaseBuilder::new()
            .with_version("2.0.0".to_string())
            .with_commit("custom123".to_string());

        let metadata = builder.build();
        assert_eq!(metadata.version, "2.0.0");
        assert_eq!(metadata.commit, "custom123");
    }
}
