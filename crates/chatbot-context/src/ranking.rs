use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedContext {
    pub items: Vec<RankedItem>,
    pub total_tokens: usize,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedItem {
    pub path: PathBuf,
    pub score: f32,
    pub reason: RankReason,
    pub content_preview: Option<String>,
    pub root_index: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum RankReason {
    ExplicitMention,
    RecentModification,
    ImportRelation,
    GitChange,
    DirectoryProximity,
    TypeMatch,
    ConfigFile,
    TestFile,
    Documentation,
    UserSelectedRoot,
}

pub struct SemanticRanker {
    mention_weights: HashMap<RankReason, f32>,
    seed: Option<u64>,
}

impl SemanticRanker {
    pub fn new() -> Self {
        let mut mention_weights = HashMap::new();
        mention_weights.insert(RankReason::ExplicitMention, 10.0);
        mention_weights.insert(RankReason::RecentModification, 3.0);
        mention_weights.insert(RankReason::ImportRelation, 2.5);
        mention_weights.insert(RankReason::GitChange, 2.0);
        mention_weights.insert(RankReason::DirectoryProximity, 1.5);
        mention_weights.insert(RankReason::TypeMatch, 1.0);
        mention_weights.insert(RankReason::ConfigFile, 0.8);
        mention_weights.insert(RankReason::TestFile, 0.6);
        mention_weights.insert(RankReason::Documentation, 0.5);
        mention_weights.insert(RankReason::UserSelectedRoot, 5.0);

        Self {
            mention_weights,
            seed: None,
        }
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        let seed_factor = (seed % 100) as f32 / 100.0;
        self.mention_weights.values_mut().for_each(|w| {
            *w = (*w * (0.9 + seed_factor * 0.2)).round();
        });
        self
    }

    pub fn rank(
        &self,
        files: Vec<(PathBuf, Option<usize>)>,
        prompt_mentions: &[String],
        git_changes: &[PathBuf],
        recent_files: &[PathBuf],
        user_selected_roots: &[PathBuf],
    ) -> RankedContext {
        let mut scored: Vec<(PathBuf, f32, RankReason, Option<usize>)> = Vec::new();

        for (file, root_index) in &files {
            let file_str = file.to_string_lossy();

            // Priority 1: Check explicit mentions
            if prompt_mentions.iter().any(|m| file_str.contains(m)) {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::ExplicitMention],
                    RankReason::ExplicitMention,
                    *root_index,
                ));
                continue;
            }

            // Priority 2: Check user-selected roots
            if user_selected_roots
                .iter()
                .any(|r| file.starts_with(r) || file == r)
            {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::UserSelectedRoot],
                    RankReason::UserSelectedRoot,
                    *root_index,
                ));
                continue;
            }

            // Priority 3: Check if recently modified
            if recent_files.contains(file) {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::RecentModification],
                    RankReason::RecentModification,
                    *root_index,
                ));
                continue;
            }

            // Priority 4: Check if in git changes
            if git_changes.contains(file) {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::GitChange],
                    RankReason::GitChange,
                    *root_index,
                ));
                continue;
            }

            // Priority 5: Check if config file
            if Self::is_config_file(file) {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::ConfigFile],
                    RankReason::ConfigFile,
                    *root_index,
                ));
                continue;
            }

            // Priority 6: Check if test file
            if Self::is_test_file(file) {
                scored.push((
                    file.clone(),
                    self.mention_weights[&RankReason::TestFile],
                    RankReason::TestFile,
                    *root_index,
                ));
                continue;
            }

            // Default low score
            scored.push((file.clone(), 0.1, RankReason::Documentation, *root_index));
        }

        // Sort by score descending, then by path for determinism
        scored.sort_by(|a, b| {
            let score_cmp = b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal);
            if score_cmp != std::cmp::Ordering::Equal {
                score_cmp
            } else {
                a.0.cmp(&b.0)
            }
        });

        let items: Vec<RankedItem> = scored
            .into_iter()
            .map(|(path, score, reason, root_index)| RankedItem {
                path,
                score,
                reason,
                content_preview: None,
                root_index,
            })
            .collect();

        let total_tokens = items.len() * 100; // Rough estimate

        RankedContext {
            items,
            total_tokens,
            seed: self.seed,
        }
    }

    pub fn rank_simple(
        &self,
        files: Vec<PathBuf>,
        prompt_mentions: &[String],
        git_changes: &[PathBuf],
        recent_files: &[PathBuf],
    ) -> RankedContext {
        let files_with_roots: Vec<(PathBuf, Option<usize>)> =
            files.into_iter().map(|p| (p, None)).collect();
        self.rank(
            files_with_roots,
            prompt_mentions,
            git_changes,
            recent_files,
            &[],
        )
    }

    fn is_config_file(path: &Path) -> bool {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name == "Cargo.toml"
            || name == "package.json"
            || name == "go.mod"
            || name == "pyproject.toml"
            || name == "tsconfig.json"
            || name == ".gitignore"
            || name.ends_with(".yaml")
            || name.ends_with(".yml")
            || name.ends_with(".json")
    }

    fn is_test_file(path: &Path) -> bool {
        let name = path.to_string_lossy();
        name.contains("test")
            || name.contains("_test.")
            || name.contains(".test.")
            || name.contains("/tests/")
            || name.contains("__tests__/")
    }
}

impl Default for SemanticRanker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ranker_new() {
        let ranker = SemanticRanker::new();
        assert!(!ranker.mention_weights.is_empty());
    }

    #[test]
    fn test_rank_with_mentions() {
        let ranker = SemanticRanker::new();
        let files = vec![PathBuf::from("src/main.rs"), PathBuf::from("src/lib.rs")];
        let mentions = vec!["main.rs".to_string()];
        let git_changes = vec![];
        let recent = vec![];

        let result = ranker.rank_simple(files, &mentions, &git_changes, &recent);
        assert_eq!(result.items[0].path, PathBuf::from("src/main.rs"));
        assert_eq!(result.items[0].reason, RankReason::ExplicitMention);
    }

    #[test]
    fn test_rank_order() {
        let ranker = SemanticRanker::new();
        let files = vec![
            PathBuf::from("README.md"),
            PathBuf::from("src/main.rs"),
            PathBuf::from("Cargo.toml"),
        ];
        let mentions = vec![];
        let git_changes = vec![];
        let recent = vec![PathBuf::from("src/main.rs")];

        let result = ranker.rank_simple(files, &mentions, &git_changes, &recent);
        // main.rs should be ranked higher due to recent modification
        assert_eq!(result.items[0].reason, RankReason::RecentModification);
    }

    #[test]
    fn test_rank_with_user_selected_roots() {
        let ranker = SemanticRanker::new();
        let files = vec![
            PathBuf::from("src/main.rs"),
            PathBuf::from("docs/readme.md"),
        ];
        let mentions = vec![];
        let git_changes = vec![];
        let recent = vec![];
        let user_roots = vec![PathBuf::from("docs")];

        let result = ranker.rank(
            files.into_iter().map(|p| (p, None)).collect(),
            &mentions,
            &git_changes,
            &recent,
            &user_roots,
        );
        // docs/readme.md should be ranked higher due to user-selected root
        assert_eq!(result.items[0].path, PathBuf::from("docs/readme.md"));
        assert_eq!(result.items[0].reason, RankReason::UserSelectedRoot);
    }

    #[test]
    fn test_rank_deterministic() {
        let ranker1 = SemanticRanker::new().with_seed(42);
        let ranker2 = SemanticRanker::new().with_seed(42);

        let files = vec![
            PathBuf::from("a.rs"),
            PathBuf::from("b.rs"),
            PathBuf::from("c.rs"),
        ];

        let result1 = ranker1.rank_simple(files.clone(), &[], &[], &[]);
        let result2 = ranker2.rank_simple(files, &[], &[], &[]);

        // Same seed should produce same ranking
        assert_eq!(result1.items.len(), result2.items.len());
        for (item1, item2) in result1.items.iter().zip(result2.items.iter()) {
            assert_eq!(item1.path, item2.path);
            assert_eq!(item1.score, item2.score);
        }
    }

    #[test]
    fn test_ranked_item_serialization() {
        let item = RankedItem {
            path: PathBuf::from("test.rs"),
            score: 5.0,
            reason: RankReason::ExplicitMention,
            content_preview: Some("fn main() {}".to_string()),
            root_index: Some(0),
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("ExplicitMention"));
    }

    #[test]
    fn test_ranked_context_serialization() {
        let context = RankedContext {
            items: vec![RankedItem {
                path: PathBuf::from("test.rs"),
                score: 5.0,
                reason: RankReason::ExplicitMention,
                content_preview: None,
                root_index: None,
            }],
            total_tokens: 100,
            seed: Some(42),
        };
        let json = serde_json::to_string(&context).unwrap();
        assert!(json.contains("seed"));
    }

    #[test]
    fn test_ranker_with_seed() {
        let ranker1 = SemanticRanker::new().with_seed(42);
        let ranker2 = SemanticRanker::new().with_seed(42);
        // Same seed should produce same weights
        assert_eq!(
            ranker1.mention_weights[&RankReason::ExplicitMention],
            ranker2.mention_weights[&RankReason::ExplicitMention]
        );
    }

    #[test]
    fn test_config_detection() {
        assert!(SemanticRanker::is_config_file(&PathBuf::from("Cargo.toml")));
        assert!(SemanticRanker::is_config_file(&PathBuf::from(
            "package.json"
        )));
        assert!(!SemanticRanker::is_config_file(&PathBuf::from(
            "src/main.rs"
        )));
    }
}
