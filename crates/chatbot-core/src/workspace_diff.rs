//! Workspace diff viewer tool for git diff integration.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Diff type (staged vs unstaged).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffType {
    /// Staged changes (git add).
    Staged,
    /// Unstaged changes (not staged).
    Unstaged,
    /// Untracked files.
    Untracked,
}

/// A file diff.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiff {
    /// File path.
    pub path: PathBuf,
    /// Diff type.
    pub diff_type: DiffType,
    /// Number of additions.
    pub additions: u32,
    /// Number of deletions.
    pub deletions: u32,
    /// Diff content (unified format).
    pub diff_content: String,
    /// Old file hash (if available).
    pub old_hash: Option<String>,
    /// New file hash (if available).
    pub new_hash: Option<String>,
    /// Binary file indicator.
    pub is_binary: bool,
}

impl FileDiff {
    /// Create a new file diff.
    pub fn new(path: PathBuf, diff_type: DiffType, diff_content: String) -> Self {
        let mut additions = 0u32;
        let mut deletions = 0u32;

        for line in diff_content.lines() {
            if line.starts_with('+') && !line.starts_with("++") {
                additions += 1;
            } else if line.starts_with('-') && !line.starts_with("--") {
                deletions += 1;
            }
        }

        Self {
            path,
            diff_type,
            additions,
            deletions,
            diff_content,
            old_hash: None,
            new_hash: None,
            is_binary: false,
        }
    }

    /// Check if file has changes.
    pub fn has_changes(&self) -> bool {
        self.additions > 0 || self.deletions > 0
    }

    /// Get total lines changed.
    pub fn total_changes(&self) -> u32 {
        self.additions + self.deletions
    }
}

/// Diff navigation position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffPosition {
    /// At a specific file.
    File(usize),
    /// At a specific hunk.
    Hunk { file_idx: usize, hunk_idx: usize },
}

/// A hunk within a diff.
#[derive(Debug, Clone)]
pub struct DiffHunk {
    /// Hunk header.
    pub header: String,
    /// Old file start line.
    pub old_start: u32,
    /// Old file line count.
    pub old_lines: u32,
    /// New file start line.
    pub new_start: u32,
    /// New file line count.
    pub new_lines: u32,
    /// Hunk lines.
    pub lines: Vec<String>,
    /// Hunk index within the file diff.
    pub index: usize,
}

impl DiffHunk {
    /// Parse a unified diff hunk header.
    pub fn parse_header(header: &str) -> Option<Self> {
        // Format: @@ -old_start,old_lines +new_start,new_lines @@ optional header
        let parts: Vec<&str> = header
            .split("@@")
            .filter(|s| !s.trim().is_empty())
            .collect();
        if parts.is_empty() {
            return None;
        }

        let range_part = parts[0].trim();
        let ranges: Vec<&str> = range_part.split_whitespace().collect();

        if ranges.len() < 2 {
            return None;
        }

        let old_range = ranges[0];
        let new_range = ranges[1];

        let (old_start, old_lines) = Self::parse_range(old_range).unwrap_or((0, 0));
        let (new_start, new_lines) = Self::parse_range(new_range).unwrap_or((0, 0));

        let _extra_header = parts.get(1).map(|s| s.trim()).unwrap_or("");

        Some(Self {
            header: header.to_string(),
            old_start,
            old_lines,
            new_start,
            new_lines,
            lines: Vec::new(),
            index: 0,
        })
    }

    fn parse_range(range: &str) -> Option<(u32, u32)> {
        let range = range.trim_start_matches('-');
        let parts: Vec<&str> = range.split(',').collect();
        let start: u32 = parts.first()?.parse().ok()?;
        let count: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
        Some((start, count))
    }
}

/// Workspace diff viewer.
#[derive(Debug, Clone)]
pub struct WorkspaceDiff {
    /// Root workspace path.
    pub workspace_root: PathBuf,
    /// All file diffs.
    pub file_diffs: Vec<FileDiff>,
    /// Current navigation position.
    position: DiffPosition,
    /// Git repository root (if applicable).
    git_root: Option<PathBuf>,
}

impl WorkspaceDiff {
    /// Create a new workspace diff.
    pub fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            file_diffs: Vec::new(),
            position: DiffPosition::File(0),
            git_root: None,
        }
    }

    /// Add a file diff.
    pub fn add_file_diff(&mut self, diff: FileDiff) {
        self.file_diffs.push(diff);
    }

    /// Set git root for repository context.
    pub fn set_git_root(&mut self, root: PathBuf) {
        self.git_root = Some(root);
    }

    /// Get file diffs by type.
    pub fn by_type(&self, diff_type: DiffType) -> Vec<&FileDiff> {
        self.file_diffs
            .iter()
            .filter(|d| d.diff_type == diff_type)
            .collect()
    }

    /// Get staged diffs.
    pub fn staged(&self) -> Vec<&FileDiff> {
        self.by_type(DiffType::Staged)
    }

    /// Get unstaged diffs.
    pub fn unstaged(&self) -> Vec<&FileDiff> {
        self.by_type(DiffType::Unstaged)
    }

    /// Get untracked files.
    pub fn untracked(&self) -> Vec<&FileDiff> {
        self.by_type(DiffType::Untracked)
    }

    /// Get current position.
    pub fn position(&self) -> DiffPosition {
        self.position
    }

    /// Navigate to file by index.
    pub fn go_to_file(&mut self, file_idx: usize) -> bool {
        if file_idx < self.file_diffs.len() {
            self.position = DiffPosition::File(file_idx);
            true
        } else {
            false
        }
    }

    /// Navigate to next file.
    pub fn next_file(&mut self) -> bool {
        let current = match self.position {
            DiffPosition::File(idx) => idx,
            DiffPosition::Hunk { file_idx, .. } => file_idx,
        };
        if current + 1 < self.file_diffs.len() {
            self.position = DiffPosition::File(current + 1);
            true
        } else {
            false
        }
    }

    /// Navigate to previous file.
    pub fn prev_file(&mut self) -> bool {
        let current = match self.position {
            DiffPosition::File(idx) => idx,
            DiffPosition::Hunk { file_idx, .. } => file_idx,
        };
        if current > 0 {
            self.position = DiffPosition::File(current - 1);
            true
        } else {
            false
        }
    }

    /// Get total diff stats.
    pub fn stats(&self) -> DiffStats {
        let mut staged_additions = 0;
        let mut staged_deletions = 0;
        let mut unstaged_additions = 0;
        let mut unstaged_deletions = 0;
        let mut untracked_count = 0;

        for diff in &self.file_diffs {
            match diff.diff_type {
                DiffType::Staged => {
                    staged_additions += diff.additions;
                    staged_deletions += diff.deletions;
                }
                DiffType::Unstaged => {
                    unstaged_additions += diff.additions;
                    unstaged_deletions += diff.deletions;
                }
                DiffType::Untracked => {
                    untracked_count += 1;
                }
            }
        }

        DiffStats {
            staged_files: self.staged().len(),
            unstaged_files: self.unstaged().len(),
            untracked_files: untracked_count,
            staged_additions,
            staged_deletions,
            unstaged_additions,
            unstaged_deletions,
        }
    }

    /// Check if there are any changes.
    pub fn is_clean(&self) -> bool {
        self.file_diffs.is_empty()
    }
}

/// Diff statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffStats {
    /// Number of staged files.
    pub staged_files: usize,
    /// Number of unstaged files.
    pub unstaged_files: usize,
    /// Number of untracked files.
    pub untracked_files: usize,
    /// Staged additions.
    pub staged_additions: u32,
    /// Staged deletions.
    pub staged_deletions: u32,
    /// Unstaged additions.
    pub unstaged_additions: u32,
    /// Unstaged deletions.
    pub unstaged_deletions: u32,
}

impl DiffStats {
    /// Total files with changes.
    pub fn total_changed_files(&self) -> usize {
        self.staged_files + self.unstaged_files + self.untracked_files
    }

    /// Total additions.
    pub fn total_additions(&self) -> u32 {
        self.staged_additions + self.unstaged_additions
    }

    /// Total deletions.
    pub fn total_deletions(&self) -> u32 {
        self.staged_deletions + self.unstaged_deletions
    }
}

/// Diff viewer for terminal rendering.
pub struct DiffViewer {
    /// Context lines around changes.
    pub context_lines: u32,
    /// Whether to use color.
    pub color: bool,
    /// Ignore whitespace changes.
    pub ignore_whitespace: bool,
}

impl Default for DiffViewer {
    fn default() -> Self {
        Self {
            context_lines: 3,
            color: true,
            ignore_whitespace: false,
        }
    }
}

impl DiffViewer {
    /// Create a new diff viewer with defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set context lines.
    pub fn with_context(mut self, lines: u32) -> Self {
        self.context_lines = lines;
        self
    }

    /// Enable/disable color.
    pub fn with_color(mut self, color: bool) -> Self {
        self.color = color;
        self
    }

    /// Ignore whitespace.
    pub fn ignore_whitespace(mut self, ignore: bool) -> Self {
        self.ignore_whitespace = ignore;
        self
    }

    /// Render a file diff for display.
    pub fn render(&self, diff: &FileDiff) -> String {
        let mut output = String::new();

        output.push_str(&format!(
            "diff --git a/{} b/{}\n",
            diff.path.display(),
            diff.path.display()
        ));
        output.push_str(&format!("--- a/{}\n", diff.path.display()));
        output.push_str(&format!("+++ b/{}\n", diff.path.display()));

        if diff.is_binary {
            output.push_str("Binary files differ\n");
        } else {
            output.push_str(&diff.diff_content);
        }

        output
    }

    /// Render diff stats summary.
    pub fn render_stats(&self, stats: &DiffStats) -> String {
        let mut output = String::new();

        output.push_str("Changes:\n");

        if stats.staged_files > 0 {
            output.push_str(&format!(
                "  staged: {} files, +{} -{}\n",
                stats.staged_files, stats.staged_additions, stats.staged_deletions
            ));
        }

        if stats.unstaged_files > 0 {
            output.push_str(&format!(
                "  unstaged: {} files, +{} -{}\n",
                stats.unstaged_files, stats.unstaged_additions, stats.unstaged_deletions
            ));
        }

        if stats.untracked_files > 0 {
            output.push_str(&format!("  untracked: {} files\n", stats.untracked_files));
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_diff_new() {
        let diff = FileDiff::new(
            PathBuf::from("test.rs"),
            DiffType::Unstaged,
            "--- a/test.rs\n+++ b/test.rs\n@@ -1,3 +1,4 @@\n line1\n-old\n+new\n line3".to_string(),
        );
        assert!(diff.has_changes());
        assert_eq!(diff.diff_type, DiffType::Unstaged);
    }

    #[test]
    fn test_file_diff_stats() {
        let diff = FileDiff::new(
            PathBuf::from("test.rs"),
            DiffType::Unstaged,
            "--- a/test.rs\n+++ b/test.rs\n@@ -1,3 +1,4 @@\n+added\n-old\n changed".to_string(),
        );
        assert_eq!(diff.additions, 1);
        assert_eq!(diff.deletions, 1);
        assert_eq!(diff.total_changes(), 2);
    }

    #[test]
    fn test_workspace_diff_new() {
        let diff = WorkspaceDiff::new(PathBuf::from("/workspace"));
        assert!(diff.is_clean());
    }

    #[test]
    fn test_workspace_diff_add_file() {
        let mut diff = WorkspaceDiff::new(PathBuf::from("/workspace"));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("test.rs"),
            DiffType::Staged,
            "--- a/test.rs\n+++ b/test.rs\n@@ -1,1 +1,1 @@\n changed".to_string(),
        ));
        assert!(!diff.is_clean());
        assert_eq!(diff.staged().len(), 1);
        assert_eq!(diff.unstaged().len(), 0);
    }

    #[test]
    fn test_workspace_diff_navigation() {
        let mut diff = WorkspaceDiff::new(PathBuf::from("/workspace"));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("a.rs"),
            DiffType::Unstaged,
            "diff a".to_string(),
        ));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("b.rs"),
            DiffType::Unstaged,
            "diff b".to_string(),
        ));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("c.rs"),
            DiffType::Unstaged,
            "diff c".to_string(),
        ));

        assert!(diff.next_file());
        assert!(diff.prev_file());
        assert!(diff.go_to_file(2));
        assert!(!diff.go_to_file(10)); // Out of bounds

        let pos = diff.position();
        assert!(matches!(pos, DiffPosition::File(2)));
    }

    #[test]
    fn test_workspace_diff_stats() {
        let mut diff = WorkspaceDiff::new(PathBuf::from("/workspace"));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("a.rs"),
            DiffType::Staged,
            "+add\n-del".to_string(),
        ));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("b.rs"),
            DiffType::Unstaged,
            "+new\n-old".to_string(),
        ));
        diff.add_file_diff(FileDiff::new(
            PathBuf::from("c.rs"),
            DiffType::Untracked,
            "".to_string(),
        ));

        let stats = diff.stats();
        assert_eq!(stats.staged_files, 1);
        assert_eq!(stats.unstaged_files, 1);
        assert_eq!(stats.untracked_files, 1);
        assert_eq!(stats.total_changed_files(), 3);
    }

    #[test]
    fn test_diff_hunk_parse_header() {
        let header = "@@ -1,3 +1,4 @@ optional header";
        let hunk = DiffHunk::parse_header(header);
        assert!(hunk.is_some());
        let h = hunk.unwrap();
        assert_eq!(h.old_start, 1);
        assert_eq!(h.old_lines, 3);
        assert_eq!(h.new_start, 1);
        assert_eq!(h.new_lines, 4);
    }

    #[test]
    fn test_diff_stats_totals() {
        let stats = DiffStats {
            staged_files: 2,
            unstaged_files: 3,
            untracked_files: 1,
            staged_additions: 10,
            staged_deletions: 5,
            unstaged_additions: 20,
            unstaged_deletions: 8,
        };

        assert_eq!(stats.total_additions(), 30);
        assert_eq!(stats.total_deletions(), 13);
    }

    #[test]
    fn test_diff_viewer_render() {
        let viewer = DiffViewer::new();
        let diff = FileDiff::new(
            PathBuf::from("test.rs"),
            DiffType::Unstaged,
            "--- a/test.rs\n+++ b/test.rs\n@@ -1 +1 @@\n-old\n+new".to_string(),
        );

        let rendered = viewer.render(&diff);
        assert!(rendered.contains("diff --git"));
        assert!(rendered.contains("test.rs"));
    }

    #[test]
    fn test_diff_viewer_stats() {
        let viewer = DiffViewer::new();
        let stats = DiffStats {
            staged_files: 2,
            unstaged_files: 1,
            untracked_files: 3,
            staged_additions: 5,
            staged_deletions: 3,
            unstaged_additions: 10,
            unstaged_deletions: 2,
        };

        let rendered = viewer.render_stats(&stats);
        assert!(rendered.contains("staged"));
        assert!(rendered.contains("unstaged"));
        assert!(rendered.contains("untracked"));
    }
}
