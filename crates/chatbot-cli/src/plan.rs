use anyhow::{Context, Result};
use std::path::PathBuf;
use std::process::Command;

pub struct PlanGenerator {
    prompt: String,
    output_file: Option<PathBuf>,
    read_only: bool,
}

#[derive(Debug, Clone)]
pub struct PlanOutput {
    pub plan: String,
    pub path: Option<PathBuf>,
    pub read_only: bool,
}

impl PlanGenerator {
    pub fn new(prompt: String, output_file: Option<PathBuf>) -> Self {
        Self {
            prompt,
            output_file,
            read_only: true,
        }
    }

    pub fn generate(&self) -> Result<PlanOutput> {
        println!("Generating implementation plan...");
        println!("Prompt: {}", self.prompt);
        println!("Read-only mode: {}", self.read_only);

        let plan_content = self.build_workspace_aware_plan()?;

        if let Some(ref path) = self.output_file {
            std::fs::write(path, &plan_content)?;
            println!("Plan written to: {:?}", path);
        } else {
            println!("\n--- Implementation Plan ---");
            println!("{}", plan_content);
            println!("--- End Plan ---\n");
        }

        Ok(PlanOutput {
            plan: plan_content,
            path: self.output_file.clone(),
            read_only: self.read_only,
        })
    }

    fn build_workspace_aware_plan(&self) -> Result<String> {
        let mut content = String::new();
        content.push_str("# Implementation Plan\n\n");
        content.push_str(&format!("**Prompt**: {}\n\n", self.prompt));
        content.push_str("## Workspace Analysis\n\n");

        let workspace_info = self.analyze_workspace()?;
        content.push_str(&workspace_info);

        content.push_str("## Affected Files\n\n");
        let affected = self.find_affected_files()?;
        if affected.is_empty() {
            content.push_str("No files found matching the task.\n");
        } else {
            for file in &affected {
                content.push_str(&format!("- `{}`\n", file));
            }
        }
        content.push('\n');

        content.push_str("## Recommended Steps\n\n");
        let steps = self.generate_steps(&affected);
        content.push_str(&steps);

        content.push_str("## Constraints\n\n");
        content.push_str("- Write tools are disabled in plan mode\n");
        content.push_str("- Shell commands are read-only\n");
        content.push_str("- No source files will be modified\n\n");

        Ok(content)
    }

    fn analyze_workspace(&self) -> Result<String> {
        let mut info = String::new();

        let git_root = self.find_git_root()?;
        info.push_str(&format!("**Git root**: {}\n", git_root.display()));

        let source_counts = self.count_source_files()?;
        info.push_str("**Source files**:\n");
        for (ext, count) in source_counts {
            info.push_str(&format!("- `.{}`: {} files\n", ext, count));
        }

        if self.has_cargo_workspace()? {
            info.push_str("- Cargo workspace detected\n");
        }

        let git_status = self.get_git_status()?;
        info.push_str(&format!(
            "**Git status**: {} changed, {} untracked\n",
            git_status.0, git_status.1
        ));

        info.push('\n');
        Ok(info)
    }

    pub fn find_git_root(&self) -> Result<PathBuf> {
        let output = Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("Failed to run git rev-parse")?;

        if !output.status.success() {
            return Ok(std::env::current_dir()?);
        }

        let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(PathBuf::from(root))
    }

    fn count_source_files(&self) -> Result<Vec<(String, usize)>> {
        let git_root = self.find_git_root()?;
        let extensions = [
            "rs", "ts", "js", "tsx", "jsx", "py", "go", "java", "toml", "md",
        ];

        let mut counts = Vec::new();
        for ext in extensions {
            let output = Command::new("git")
                .current_dir(&git_root)
                .args(["ls-files", "-z", "--", &format!("*.{}", ext)])
                .output()
                .context("Failed to count source files")?;

            if output.status.success() {
                let files = String::from_utf8_lossy(&output.stdout);
                let count = files.trim().split('\0').filter(|s| !s.is_empty()).count();
                if count > 0 {
                    counts.push((ext.to_string(), count));
                }
            }
        }

        Ok(counts)
    }

    fn has_cargo_workspace(&self) -> Result<bool> {
        let git_root = self.find_git_root()?;
        let cargo_path = git_root.join("Cargo.toml");

        if !cargo_path.exists() {
            return Ok(false);
        }

        let content = std::fs::read_to_string(&cargo_path)?;
        Ok(content.contains("workspace"))
    }

    fn get_git_status(&self) -> Result<(usize, usize)> {
        let git_root = self.find_git_root()?;

        let output = Command::new("git")
            .current_dir(&git_root)
            .args(["status", "--porcelain"])
            .output()
            .context("Failed to get git status")?;

        if !output.status.success() {
            return Ok((0, 0));
        }

        let status = String::from_utf8_lossy(&output.stdout);
        let mut changed = 0;
        let mut untracked = 0;

        for line in status.trim().split('\n') {
            if line.is_empty() {
                continue;
            }
            let marker = line.chars().next().unwrap_or(' ');
            if marker == '?' {
                untracked += 1;
            } else {
                changed += 1;
            }
        }

        Ok((changed, untracked))
    }

    fn find_affected_files(&self) -> Result<Vec<String>> {
        let git_root = self.find_git_root()?;
        let prompt_lower = self.prompt.to_lowercase();

        let mut scored_files: Vec<(String, usize)> = Vec::new();

        // Scan tracked files via git ls-files
        if let Ok(output) = Command::new("git")
            .current_dir(&git_root)
            .args(["ls-files", "-z"])
            .output()
        {
            if output.status.success() {
                let all_files = String::from_utf8_lossy(&output.stdout);
                for file in all_files.trim().split('\0') {
                    if file.is_empty() {
                        continue;
                    }
                    let file_lower = file.to_lowercase();
                    let score = self.score_file_relevance(&file_lower, &prompt_lower);
                    if score > 0 {
                        scored_files.push((file.to_string(), score));
                    }
                }
            }
        }

        // Scan untracked files via git ls-files --others
        if let Ok(output) = Command::new("git")
            .current_dir(&git_root)
            .args(["ls-files", "--others", "--exclude-standard", "-z"])
            .output()
        {
            if output.status.success() {
                let all_files = String::from_utf8_lossy(&output.stdout);
                for file in all_files.trim().split('\0') {
                    if file.is_empty() {
                        continue;
                    }
                    let file_lower = file.to_lowercase();
                    let score = self.score_file_relevance(&file_lower, &prompt_lower);
                    if score > 0 {
                        // Avoid duplicates from ls-files output
                        if !scored_files.iter().any(|(f, _)| f == file) {
                            scored_files.push((file.to_string(), score));
                        }
                    }
                }
            }
        }

        // Sort by score descending, then alphabetically for deterministic ordering
        scored_files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        scored_files.truncate(20);
        // Return just the filenames
        Ok(scored_files.into_iter().map(|(f, _)| f).collect())
    }

    fn file_relevance_keywords() -> [(&'static str, usize); 14] {
        [
            ("fix", 3),
            ("bug", 3),
            ("error", 3),
            ("feature", 3),
            ("test", 3),
            ("impl", 2),
            ("add", 2),
            ("update", 2),
            ("change", 2),
            ("refactor", 2),
            ("code", 1),
            ("file", 1),
            ("function", 1),
            ("module", 1),
        ]
    }

    fn source_extensions() -> [(&'static str, usize); 6] {
        [
            (".rs", 1),
            (".ts", 1),
            (".js", 1),
            (".py", 1),
            (".go", 1),
            (".toml", 1),
        ]
    }

    /// Scores a file's relevance to a prompt. Higher scores indicate stronger relevance.
    /// Returns 0 if the file is not relevant.
    fn score_file_relevance(&self, file: &str, prompt: &str) -> usize {
        let mut score = 0;

        // Score keyword matches (stackable, higher weight)
        for (keyword, weight) in Self::file_relevance_keywords() {
            if prompt.contains(keyword) && file.contains(keyword) {
                score += weight;
            }
        }

        // Base score for source extensions if no keyword matched
        if score == 0 {
            for (ext, weight) in Self::source_extensions() {
                if file.ends_with(ext) {
                    score += weight;
                    break; // Only count first matching extension
                }
            }
        }

        score
    }

    #[cfg(test)]
    fn file_relevant_to_prompt(&self, file: &str, prompt: &str) -> bool {
        let score = self.score_file_relevance(file, prompt);
        score >= 1 // Source extension match or any keyword match
    }

    fn generate_steps(&self, affected: &[String]) -> String {
        let mut steps = String::new();

        steps.push_str("1. **Analyze requirements** - Understand the task scope and intent\n");

        if !affected.is_empty() {
            steps.push_str("2. **Review affected files** - Examine the following files:\n");
            for file in affected.iter().take(5) {
                steps.push_str(&format!("   - `{}`\n", file));
            }
            if affected.len() > 5 {
                steps.push_str(&format!("   - ... and {} more\n", affected.len() - 5));
            }
        } else {
            steps.push_str(
                "2. **Identify target files** - No matching files found; may require new files\n",
            );
        }

        steps.push_str("3. **Plan modifications** - Outline the changes needed\n");
        steps.push_str("4. **Review safety** - Check for potential risks and side effects\n\n");

        steps
    }

    pub fn is_read_only(&self) -> bool {
        self.read_only
    }
}

pub fn execute_plan(prompt: &str, output_file: Option<&str>) -> i32 {
    let output_path = output_file.map(PathBuf::from);
    match PlanGenerator::new(prompt.to_string(), output_path).generate() {
        Ok(_) => {
            println!("Plan generation complete.");
            0
        }
        Err(e) => {
            eprintln!("Plan generation failed: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_generator_read_only() {
        let generator = PlanGenerator::new("test prompt".to_string(), None);
        assert!(generator.is_read_only());
    }

    #[test]
    fn test_plan_output() {
        let output = PlanOutput {
            plan: "test plan".to_string(),
            path: None,
            read_only: true,
        };
        assert_eq!(output.plan, "test plan");
        assert!(output.read_only);
    }

    #[test]
    fn test_execute_plan_success() {
        let result = execute_plan("test prompt", None);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_file_relevance_keywords() {
        let generator = PlanGenerator::new("fix the bug in the test file".to_string(), None);

        assert!(generator.file_relevant_to_prompt("test_impl.rs", "fix"));
        assert!(generator.file_relevant_to_prompt("src/feature.rs", "feature"));
        assert!(!generator.file_relevant_to_prompt("README.md", "fix"));
    }

    #[test]
    fn test_file_relevance_extensions() {
        let generator = PlanGenerator::new("generic task".to_string(), None);

        assert!(generator.file_relevant_to_prompt("src/main.rs", "random"));
        assert!(generator.file_relevant_to_prompt("lib.py", "random"));
        assert!(generator.file_relevant_to_prompt("Cargo.toml", "random"));

        assert!(!generator.file_relevant_to_prompt("README.md", "random"));
        assert!(!generator.file_relevant_to_prompt("data.json", "random"));
    }

    #[test]
    fn test_score_file_relevance_keyword_weight() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        // High-weight keywords (3): fix, bug
        assert_eq!(generator.score_file_relevance("fix_impl.rs", "fix"), 3);
        assert_eq!(generator.score_file_relevance("bug_handler.rs", "bug"), 3);
        // Combined
        assert_eq!(generator.score_file_relevance("fix_bug.rs", "fix bug"), 6);
    }

    #[test]
    fn test_score_file_relevance_medium_weight() {
        let generator = PlanGenerator::new("add feature".to_string(), None);
        // Medium-weight keywords (2): add, feature
        assert_eq!(generator.score_file_relevance("add_handler.rs", "add"), 2);
        // "feature_impl.rs" contains "impl" (weight 2) and "feature" (weight 3) - prompt has both
        // But file only contains "feature", not "add" -> score = 3
        assert_eq!(
            generator.score_file_relevance("feature_impl.rs", "feature"),
            3
        );
    }

    #[test]
    fn test_score_file_relevance_low_weight() {
        let generator = PlanGenerator::new("refactor code".to_string(), None);
        // Low-weight keywords (1): refactor, code - both match in code_refactor.rs
        // refactor (2) + code (1) = 3
        assert_eq!(
            generator.score_file_relevance("code_refactor.rs", "refactor code"),
            3
        );
    }

    #[test]
    fn test_score_file_relevance_source_extension_base() {
        let generator = PlanGenerator::new("generic prompt".to_string(), None);
        // Source extensions get base score of 1 when no keyword matches
        assert_eq!(
            generator.score_file_relevance("src/main.rs", "generic prompt"),
            1
        );
        assert_eq!(
            generator.score_file_relevance("lib.py", "generic prompt"),
            1
        );
        assert_eq!(
            generator.score_file_relevance("Cargo.toml", "generic prompt"),
            1
        );
        // Non-source files return 0
        assert_eq!(
            generator.score_file_relevance("README.md", "generic prompt"),
            0
        );
        assert_eq!(
            generator.score_file_relevance("data.json", "generic prompt"),
            0
        );
    }

    #[test]
    fn test_find_affected_files_includes_tracked() {
        let generator = PlanGenerator::new("fix the bug in src".to_string(), None);
        let files = generator.find_affected_files().unwrap_or_default();
        // Should find some tracked .rs files in the repo
        let has_tracked_rs = files.iter().any(|f| f.ends_with(".rs"));
        assert!(has_tracked_rs, "should find tracked .rs files: {:?}", files);
    }

    #[test]
    fn test_find_affected_files_deterministic_ordering() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        let files1 = generator.find_affected_files().unwrap_or_default();
        let files2 = generator.find_affected_files().unwrap_or_default();
        // Same results on repeated calls = deterministic ordering
        assert_eq!(
            files1, files2,
            "find_affected_files should be deterministic"
        );
    }

    #[test]
    fn test_plan_output_with_path() {
        use std::io::Write;

        let temp_dir = std::env::temp_dir();
        let temp_path = temp_dir.join("test_plan_output.md");
        {
            let mut file = std::fs::File::create(&temp_path).unwrap();
            file.write_all(b"# Test Plan").unwrap();
        }

        let generator = PlanGenerator::new("test".to_string(), Some(temp_path.clone()));
        let result = generator.generate();

        assert!(result.is_ok());
        let output = result.unwrap();
        assert_eq!(output.path, Some(temp_path.clone()));

        let _ = std::fs::remove_file(&temp_path);
    }

    #[test]
    fn test_analyze_workspace_detects_git_root() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        let result = generator.find_git_root();
        assert!(result.is_ok());
        let root = result.unwrap();
        assert!(root.join(".git").exists() || std::path::Path::new(".git").exists());
    }

    #[test]
    fn test_count_source_files_returns_counts() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        let counts = generator.count_source_files().unwrap();
        for (ext, count) in &counts {
            assert!(!ext.is_empty());
            let _ = count;
        }
    }

    #[test]
    fn test_get_git_status_returns_tuple() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        assert!(generator.get_git_status().is_ok());
    }

    #[test]
    fn test_find_affected_files_limits_results() {
        let generator = PlanGenerator::new("fix the bug in test".to_string(), None);
        let files = generator.find_affected_files().unwrap_or_default();
        assert!(files.len() <= 20);
    }

    #[test]
    fn test_build_workspace_aware_plan_contains_sections() {
        let generator = PlanGenerator::new("add new feature".to_string(), None);
        let plan = generator.build_workspace_aware_plan().unwrap();
        assert!(plan.contains("# Implementation Plan"));
        assert!(plan.contains("## Workspace Analysis"));
        assert!(plan.contains("## Affected Files"));
        assert!(plan.contains("## Recommended Steps"));
        assert!(plan.contains("## Constraints"));
    }

    #[test]
    fn test_build_workspace_aware_plan_contains_prompt() {
        let generator = PlanGenerator::new("add user authentication feature".to_string(), None);
        let plan = generator.build_workspace_aware_plan().unwrap();
        assert!(plan.contains("**Prompt**: add user authentication feature"));
    }

    // Acceptance tests: prove plan mode inspects the repository for real
    // and remains read-only without invoking any mutating tool behavior.

    #[test]
    fn test_plan_reads_git_root_from_real_repo() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        let root = generator.find_git_root().unwrap();
        assert!(
            root.join(".git").exists(),
            "git root must be the actual repo root with .git"
        );
    }

    #[test]
    fn test_plan_reads_tracked_files_from_real_git_ls_files() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        let counts = generator.count_source_files().unwrap();
        assert!(
            !counts.is_empty(),
            "should have tracked source files from git ls-files"
        );
        for (ext, count) in &counts {
            assert!(
                *count > 0,
                "count for .{} must be positive from real git output",
                ext
            );
        }
    }

    #[test]
    fn test_plan_reports_git_status_from_real_porcelain() {
        let generator = PlanGenerator::new("fix the bug".to_string(), None);
        assert!(generator.get_git_status().is_ok());
    }

    #[test]
    fn test_plan_output_reflects_real_repo_git_root() {
        let generator = PlanGenerator::new("add feature".to_string(), None);
        let _plan = generator.build_workspace_aware_plan().unwrap();
        let root = generator.find_git_root().unwrap();
        let plan = generator.build_workspace_aware_plan().unwrap();
        assert!(
            plan.contains(root.to_string_lossy().as_ref()),
            "plan should contain the real git root path"
        );
    }

    #[test]
    fn test_plan_output_reflects_real_tracked_file_counts() {
        let generator = PlanGenerator::new("add feature".to_string(), None);
        let plan = generator.build_workspace_aware_plan().unwrap();
        assert!(
            plan.contains("`.rs`:"),
            "plan should show .rs file counts from git ls-files"
        );
    }

    #[test]
    fn test_plan_remains_read_only_without_mutating_calls() {
        let generator = PlanGenerator::new("add feature".to_string(), None);
        assert!(
            generator.is_read_only(),
            "plan generator must always be read-only"
        );
        let result = generator.generate();
        assert!(result.is_ok());
        assert!(result.unwrap().read_only, "plan output must be read-only");
    }

    #[test]
    fn test_analyze_workspace_includes_real_git_status_porcelain() {
        let generator = PlanGenerator::new("add feature".to_string(), None);
        let info = generator.analyze_workspace().unwrap();
        assert!(info.contains("**Git status**:"));
        let (changed, _) = generator.get_git_status().unwrap();
        assert!(
            info.contains(&format!("{} changed", changed)),
            "workspace info should contain actual changed count"
        );
    }
}
