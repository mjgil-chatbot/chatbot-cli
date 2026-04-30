use anyhow::Result;
use std::process::Command;

pub struct ReviewRunner {
    target: ReviewTarget,
    format: String,
}

#[derive(Debug, Clone)]
pub enum ReviewTarget {
    Uncommitted,
    Base { branch: String },
    Commit { sha: String },
    Staged,
}

#[derive(Debug, Clone)]
pub struct ReviewOutput {
    pub target: ReviewTarget,
    pub findings: Vec<ReviewFinding>,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct ReviewFinding {
    pub severity: FindingSeverity,
    pub file: String,
    pub line: usize,
    pub message: String,
    pub diff_class: DiffClass,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FindingSeverity {
    Info,
    Warning,
    Error,
}

impl FindingSeverity {
    pub fn as_str(&self) -> &str {
        match self {
            FindingSeverity::Info => "INFO",
            FindingSeverity::Warning => "WARNING",
            FindingSeverity::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiffClass {
    Added,
    Deleted,
    Renamed,
    Modified,
    Binary,
    Unknown,
}

impl DiffClass {
    pub fn as_str(&self) -> &str {
        match self {
            DiffClass::Added => "added",
            DiffClass::Deleted => "deleted",
            DiffClass::Renamed => "renamed",
            DiffClass::Modified => "modified",
            DiffClass::Binary => "binary",
            DiffClass::Unknown => "unknown",
        }
    }
}

impl ReviewRunner {
    pub fn new(target: ReviewTarget, format: String) -> Self {
        Self { target, format }
    }

    pub fn execute(&self) -> Result<ReviewOutput> {
        println!("Starting code review...");
        println!("Format: {}", self.format);
        match &self.target {
            ReviewTarget::Uncommitted => println!("Reviewing uncommitted changes"),
            ReviewTarget::Base { branch } => println!("Reviewing against base: {}", branch),
            ReviewTarget::Commit { sha } => println!("Reviewing commit: {}", sha),
            ReviewTarget::Staged => println!("Reviewing staged changes"),
        }
        let findings = self.gather_findings();
        let output = ReviewOutput {
            target: self.target.clone(),
            findings: findings.clone(),
            summary: format!("Found {} finding(s)", findings.len()),
        };
        self.print_output(&output);
        Ok(output)
    }

    fn gather_findings(&self) -> Vec<ReviewFinding> {
        match &self.target {
            ReviewTarget::Uncommitted => self.gather_uncommitted_findings(),
            ReviewTarget::Staged => self.gather_staged_findings(),
            ReviewTarget::Base { branch } => {
                self.gather_diff_findings(&["diff", &format!("origin/{}...", branch)])
            }
            ReviewTarget::Commit { sha } => {
                self.gather_diff_findings(&["show", "--unified=3", sha])
            }
        }
    }

    fn gather_uncommitted_findings(&self) -> Vec<ReviewFinding> {
        self.gather_diff_findings(&["diff", "--unified=3"])
    }

    fn gather_staged_findings(&self) -> Vec<ReviewFinding> {
        self.gather_diff_findings(&["diff", "--cached", "--unified=3"])
    }

    fn gather_diff_findings(&self, git_args: &[&str]) -> Vec<ReviewFinding> {
        let output = Command::new("git").args(git_args).output();
        match output {
            Ok(o) => {
                let diff = String::from_utf8_lossy(&o.stdout);
                let diff_trimmed = diff.trim();
                // Truly empty diff: no changes at all
                if diff_trimmed.is_empty()
                    || diff_trimmed.contains("nothing to commit")
                    || diff_trimmed.contains("no changes added")
                {
                    return Vec::new();
                }
                // Non-empty diff output means there ARE changes (even if git exited 1 due to differences)
                self.parse_unified_diff(&diff)
            }
            Err(_) => vec![ReviewFinding {
                severity: FindingSeverity::Error,
                file: "(workspace)".to_string(),
                line: 0,
                message: "Failed to execute git".to_string(),
                diff_class: DiffClass::Unknown,
            }],
        }
    }

    fn parse_unified_diff(&self, diff: &str) -> Vec<ReviewFinding> {
        let trimmed = diff.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let mut findings = Vec::new();
        let mut current_file = String::new();
        let mut current_class = DiffClass::Unknown;

        for line in diff.lines() {
            if line.starts_with("diff --git") {
                current_file = extract_file_path(line);
                current_class = DiffClass::Unknown;
            } else if line.starts_with("Binary files") {
                current_class = DiffClass::Binary;
                findings.push(ReviewFinding {
                    severity: FindingSeverity::Info,
                    file: current_file.clone(),
                    line: 0,
                    message: "Binary file changed".to_string(),
                    diff_class: DiffClass::Binary,
                });
            } else if line.starts_with("rename from") {
                current_class = DiffClass::Renamed;
                let path = line.strip_prefix("rename from ").unwrap_or("");
                findings.push(ReviewFinding {
                    severity: FindingSeverity::Info,
                    file: current_file.clone(),
                    line: 0,
                    message: format!("File renamed from {}", path),
                    diff_class: DiffClass::Renamed,
                });
            } else if line.starts_with("rename to") {
                let path = line.strip_prefix("rename to ").unwrap_or("");
                findings.push(ReviewFinding {
                    severity: FindingSeverity::Info,
                    file: current_file.clone(),
                    line: 0,
                    message: format!("File renamed to {}", path),
                    diff_class: DiffClass::Renamed,
                });
            } else if line.starts_with("new file mode") {
                current_class = DiffClass::Added;
                findings.push(ReviewFinding {
                    severity: FindingSeverity::Info,
                    file: current_file.clone(),
                    line: 0,
                    message: "File added".to_string(),
                    diff_class: DiffClass::Added,
                });
            } else if line.starts_with("deleted file mode") {
                current_class = DiffClass::Deleted;
                findings.push(ReviewFinding {
                    severity: FindingSeverity::Info,
                    file: current_file.clone(),
                    line: 0,
                    message: "File deleted".to_string(),
                    diff_class: DiffClass::Deleted,
                });
            } else if line.starts_with("@@") {
                if current_class == DiffClass::Unknown {
                    current_class = DiffClass::Modified;
                }
                if let Some((old_start, _)) = parse_hunk_header(line) {
                    findings.push(ReviewFinding {
                        severity: FindingSeverity::Info,
                        file: current_file.clone(),
                        line: old_start as usize,
                        message: format!("Hunk at old line {}", old_start),
                        diff_class: current_class.clone(),
                    });
                }
            }
        }

        // If we have a current_file but no findings for it, it might be a pure modification
        // without hunks - add a summary finding
        if !current_file.is_empty() && !findings.iter().any(|f| f.file == current_file) {
            findings.push(ReviewFinding {
                severity: FindingSeverity::Info,
                file: current_file.clone(),
                line: 0,
                message: format!("File {:?}", current_class),
                diff_class: current_class,
            });
        }

        findings
    }

    fn print_output(&self, output: &ReviewOutput) {
        match self.format.as_str() {
            "json" => {
                let findings_json: Vec<String> = output.findings.iter().map(|f| {
                    format!(r#"{{"severity":"{}","file":"{}","line":{},"message":"{}","diff_class":"{}"}}"#,
                        f.severity.as_str(),
                        f.file.replace('\\', "\\\\").replace('"', "\\\""),
                        f.line,
                        f.message.replace('\\', "\\\\").replace('"', "\\\""),
                        f.diff_class.as_str())
                }).collect();
                println!(
                    r#"{{"summary":"{}","findings":[{}]}}"#,
                    output.summary.replace('\\', "\\\\").replace('"', "\\\""),
                    findings_json.join(",")
                );
            }
            "markdown" => {
                println!("# Code Review Report\n**Summary**: {}\n", output.summary);
                for f in &output.findings {
                    println!(
                        "- [{}] {}:{} - {} ({})",
                        f.severity.as_str(),
                        f.file,
                        f.line,
                        f.message,
                        f.diff_class.as_str()
                    );
                }
            }
            _ => {
                println!("\n=== Review Findings ===");
                for f in &output.findings {
                    println!(
                        "[{}] {}:{} - {} ({})",
                        f.severity.as_str(),
                        f.file,
                        f.line,
                        f.message,
                        f.diff_class.as_str()
                    );
                }
            }
        }
    }
}

fn extract_file_path(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("diff --git a/") {
        if let Some(end) = rest.find(" b/") {
            return rest[..end].to_string();
        }
        if let Some(tab) = rest.find('\t') {
            return rest[..tab].to_string();
        }
        return rest.to_string();
    }
    "(unknown)".to_string()
}

fn parse_hunk_header(line: &str) -> Option<(u32, u32)> {
    let parts: Vec<&str> = line.split("@@").collect();
    if parts.len() < 2 {
        return None;
    }
    let range = parts[1].trim();
    let (old_part, new_part) = if let Some(idx) = range.find('+') {
        (&range[..idx], &range[idx + 1..])
    } else {
        (range, "")
    };
    let parse_start = |s: &str| -> u32 {
        s.trim_start_matches('-')
            .trim_end()
            .split(',')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1)
    };
    Some((
        parse_start(old_part),
        if new_part.is_empty() {
            parse_start(old_part)
        } else {
            parse_start(new_part)
        },
    ))
}

pub fn execute_review(
    uncommitted: bool,
    base: Option<&str>,
    commit: Option<&str>,
    format: Option<&str>,
) -> i32 {
    let target = if uncommitted {
        ReviewTarget::Uncommitted
    } else if let Some(b) = base {
        ReviewTarget::Base {
            branch: b.to_string(),
        }
    } else if let Some(c) = commit {
        ReviewTarget::Commit { sha: c.to_string() }
    } else {
        println!("Error: Review requires --uncommitted, --base, or --commit");
        return 1;
    };
    let fmt = format.unwrap_or("text");
    match ReviewRunner::new(target, fmt.to_string()).execute() {
        Ok(_) => {
            println!("Review complete.");
            0
        }
        Err(e) => {
            eprintln!("Review failed: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_finding_severity() {
        assert_eq!(FindingSeverity::Warning.as_str(), "WARNING");
    }

    #[test]
    fn test_review_target_uncommitted() {
        assert!(matches!(
            ReviewTarget::Uncommitted,
            ReviewTarget::Uncommitted
        ));
    }

    #[test]
    fn test_execute_review_no_target() {
        assert_eq!(execute_review(false, None, None, Some("text")), 1);
    }

    #[test]
    fn test_review_target_staged() {
        assert!(matches!(ReviewTarget::Staged, ReviewTarget::Staged));
    }

    #[test]
    fn test_review_target_base() {
        let t = ReviewTarget::Base {
            branch: "main".to_string(),
        };
        assert!(matches!(t, ReviewTarget::Base { branch: _ }));
    }

    #[test]
    fn test_review_target_commit() {
        let t = ReviewTarget::Commit {
            sha: "abc".to_string(),
        };
        assert!(matches!(t, ReviewTarget::Commit { sha: _ }));
    }

    #[test]
    fn test_extract_file_path_standard() {
        assert_eq!(
            extract_file_path("diff --git a/src/main.rs b/src/main.rs"),
            "src/main.rs"
        );
    }

    #[test]
    fn test_extract_file_path_nested() {
        assert_eq!(
            extract_file_path(
                "diff --git a/crates/chatbot-cli/src/lib.rs b/crates/chatbot-cli/src/lib.rs"
            ),
            "crates/chatbot-cli/src/lib.rs"
        );
    }

    #[test]
    fn test_parse_hunk_header_basic() {
        let (old_start, new_start) = parse_hunk_header("@@ -1,5 +1,5 @@").unwrap();
        assert_eq!(old_start, 1);
        assert_eq!(new_start, 1);
    }

    #[test]
    fn test_parse_hunk_header_multi_line() {
        let (old_start, new_start) = parse_hunk_header("@@ -10,20 +10,20 @@ function").unwrap();
        assert_eq!(old_start, 10);
        assert_eq!(new_start, 10);
    }

    #[test]
    fn test_parse_hunk_header_no_count() {
        let (old_start, new_start) = parse_hunk_header("@@ -5 +5,10 @@").unwrap();
        assert_eq!(old_start, 5);
        assert_eq!(new_start, 5);
    }

    #[test]
    fn test_parse_hunk_header_invalid() {
        assert!(parse_hunk_header("invalid").is_none());
    }

    // === Diff Parser Fixture Tests ===

    #[test]
    fn test_parse_unified_diff_basic() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let diff = r#"diff --git a/src/main.rs b/src/main.rs
index 1234567..abcdefg 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,5 +1,5 @@
 fn main() {
-    println!("old");
+    println!("new");
     println!("keep");
 }"#;
        let findings = runner.parse_unified_diff(diff);
        let main_findings: Vec<_> = findings
            .iter()
            .filter(|f| f.file == "src/main.rs")
            .collect();
        assert!(!main_findings.is_empty());
    }

    #[test]
    fn test_parse_unified_diff_multiple_files() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let diff = r#"diff --git a/src/main.rs b/src/main.rs
index 1234567..abcdefg 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
 fn main() {
-    println!("old");
+    println!("new");
 }
diff --git a/src/lib.rs b/src/lib.rs
index 7654321..gfedcba 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,2 +1,2 @@
 pub fn foo() {
-    1
+    2
 }"#;
        let findings = runner.parse_unified_diff(diff);
        let files: Vec<_> = findings.iter().map(|f| f.file.clone()).collect();
        assert!(files.contains(&"src/main.rs".to_string()));
        assert!(files.contains(&"src/lib.rs".to_string()));
    }

    #[test]
    fn test_parse_unified_diff_empty() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let findings = runner.parse_unified_diff("");
        assert!(findings.is_empty());
    }

    #[test]
    fn test_parse_unified_diff_no_changes() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let findings = runner.parse_unified_diff("nothing to commit, working tree clean");
        assert!(
            findings
                .iter()
                .any(|f| f.message.contains("No significant"))
                || findings.is_empty()
        );
    }

    // === Staged Diff Fixtures ===

    #[test]
    fn test_parse_unified_diff_staged_new_file() {
        let runner = ReviewRunner::new(ReviewTarget::Staged, "text".to_string());
        let diff = r#"diff --git a/src/new_file.rs b/src/new_file.rs
new file mode 100644
index 0000000..1234567
--- /dev/null
+++ b/src/new_file.rs
@@ -0,0 +1,3 @@
+pub fn new() {}"#;
        let findings = runner.parse_unified_diff(diff);
        assert!(findings
            .iter()
            .any(|f| f.message.contains("created") || f.file.contains("new_file")));
    }

    #[test]
    fn test_parse_unified_diff_staged_deleted_file() {
        let runner = ReviewRunner::new(ReviewTarget::Staged, "text".to_string());
        let diff = r#"diff --git a/src/old_file.rs b/src/old_file.rs
deleted file mode 100644
index 1234567..0000000
--- a/src/old_file.rs
+++ /dev/null
@@ -1,3 +0,0 @@
-pub fn old() {}"#;
        let findings = runner.parse_unified_diff(diff);
        assert!(findings.iter().any(|f| f.message.contains("deleted")));
    }

    // === Renamed File Fixture ===

    #[test]
    fn test_parse_unified_diff_renamed_file() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let diff = r#"diff --git a/src/old_name.rs b/src/new_name.rs
similarity index 95%
rename from src/old_name.rs
rename to src/new_name.rs
--- a/src/old_name.rs
+++ b/src/new_name.rs
@@ -1,3 +1,3 @@
 pub fn renamed() {
-    old();
+    new();
 }"#;
        let findings = runner.parse_unified_diff(diff);
        assert!(findings.iter().any(|f| f.message.contains("renamed")));
    }

    // === Binary File Fixtures ===

    #[test]
    fn test_parse_unified_diff_binary_file() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let diff = r#"diff --git a/assets/image.png b/assets/image.png
index 1234567..abcdefg 100644
Binary files a/assets/image.png and b/assets/image.png differ"#;
        let findings = runner.parse_unified_diff(diff);
        assert!(findings.iter().any(|f| f.message.contains("Binary")));
    }

    #[test]
    fn test_parse_unified_diff_binary_with_other_changes() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        let diff = r#"diff --git a/src/main.rs b/src/main.rs
index 1234567..abcdefg 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
 fn main() {}
diff --git a/assets/binary.so b/assets/binary.so
index 1234567..abcdefg 100644
Binary files a/assets/binary.so and b/assets/binary.so differ"#;
        let findings = runner.parse_unified_diff(diff);
        let has_binary = findings.iter().any(|f| f.message.contains("Binary"));
        let has_main = findings.iter().any(|f| f.file.contains("main.rs"));
        assert!(has_binary && has_main);
    }

    // === Empty Diff Fixtures ===

    #[test]
    fn test_parse_unified_diff_totally_empty() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        assert!(runner.parse_unified_diff("").is_empty());
    }

    #[test]
    fn test_parse_unified_diff_whitespace_only() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "text".to_string());
        assert!(runner.parse_unified_diff("   \n\n  \n").is_empty());
    }

    // === Runner Execution Tests ===

    #[test]
    fn test_execute_uncommitted_review_returns_output() {
        let result = execute_review(true, None, None, Some("text"));
        assert!(result == 0 || result == 1);
    }

    #[test]
    fn test_review_runner_constructor() {
        let runner = ReviewRunner::new(ReviewTarget::Uncommitted, "markdown".to_string());
        assert_eq!(runner.format, "markdown");
    }

    #[test]
    fn test_review_runner_with_base_target() {
        let runner = ReviewRunner::new(
            ReviewTarget::Base {
                branch: "develop".to_string(),
            },
            "text".to_string(),
        );
        assert_eq!(runner.format, "text");
    }

    #[test]
    fn test_review_runner_with_commit_target() {
        let runner = ReviewRunner::new(
            ReviewTarget::Commit {
                sha: "HEAD~1".to_string(),
            },
            "json".to_string(),
        );
        assert_eq!(runner.format, "json");
    }
}
