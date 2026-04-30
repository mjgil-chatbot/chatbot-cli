use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchCache {
    entries: HashMap<String, CacheEntry>,
    cache_dir: PathBuf,
    last_git_mtime: Option<u64>,
    last_ignore_mtime: Option<u64>,
    last_budget_mtime: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub key: String,
    pub value: SearchCacheValue,
    pub created_at: u64,
    pub file_mtime: u64,
    pub git_hash: Option<String>,
    pub ignore_hash: Option<String>,
    pub budget_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchCacheValue {
    pub results: Vec<SearchResult>,
    pub query: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub file: PathBuf,
    pub line_number: usize,
    pub content: String,
    pub context: String,
}

impl SearchCache {
    pub fn new(cache_dir: PathBuf) -> Self {
        // Ensure cache directory exists
        let _ = fs::create_dir_all(&cache_dir);
        Self {
            entries: HashMap::new(),
            cache_dir,
            last_git_mtime: None,
            last_ignore_mtime: None,
            last_budget_mtime: None,
        }
    }

    pub fn load(&mut self) -> Result<(), CacheError> {
        let cache_file = self.cache_dir.join("search_cache.json");
        if cache_file.exists() {
            let content =
                fs::read_to_string(&cache_file).map_err(|e| CacheError::Read(e.to_string()))?;
            let entries: HashMap<String, CacheEntry> =
                serde_json::from_str(&content).map_err(|e| CacheError::Corrupt(e.to_string()))?;
            self.entries = entries;
        }
        Ok(())
    }

    pub fn save(&self) -> Result<(), CacheError> {
        let cache_file = self.cache_dir.join("search_cache.json");
        let content = serde_json::to_string_pretty(&self.entries)
            .map_err(|e| CacheError::Serialize(e.to_string()))?;
        fs::write(&cache_file, content).map_err(|e| CacheError::Write(e.to_string()))?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<CacheEntry> {
        self.entries.get(key).cloned()
    }

    pub fn insert(&mut self, key: String, value: SearchCacheValue, file_mtime: u64) {
        let entry = CacheEntry {
            key: key.clone(),
            value,
            created_at: current_time(),
            file_mtime,
            git_hash: None,
            ignore_hash: None,
            budget_hash: None,
        };
        self.entries.insert(key, entry);
    }

    pub fn insert_with_context(
        &mut self,
        key: String,
        value: SearchCacheValue,
        file_mtime: u64,
        git_hash: Option<String>,
        ignore_hash: Option<String>,
        budget_hash: Option<String>,
    ) {
        let entry = CacheEntry {
            key: key.clone(),
            value,
            created_at: current_time(),
            file_mtime,
            git_hash,
            ignore_hash,
            budget_hash,
        };
        self.entries.insert(key, entry);
    }

    pub fn invalidate(&mut self, key: &str) {
        self.entries.remove(key);
    }

    pub fn invalidate_for_file(&mut self, file: &Path) {
        let file_str = file.to_string_lossy();
        self.entries.retain(|_key, entry| {
            !entry
                .value
                .results
                .iter()
                .any(|r| r.file.to_string_lossy() == file_str)
        });
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn is_valid(&self, key: &str, watched_files: &[PathBuf]) -> bool {
        if let Some(entry) = self.entries.get(key) {
            // Check if any watched file has changed since cache creation
            for file in watched_files {
                if let Ok(metadata) = fs::metadata(file) {
                    if let Ok(mtime) = metadata.modified() {
                        let mtime_secs = mtime.duration_since(UNIX_EPOCH).unwrap().as_secs();
                        if mtime_secs > entry.created_at {
                            return false; // File changed after cache was created
                        }
                    }
                }
            }
            true
        } else {
            false
        }
    }

    /// Invalidate cache entries based on git state changes
    pub fn invalidate_on_git_change(&mut self, git_root: &Path) {
        let git_dir = git_root.join(".git");
        if !git_dir.exists() {
            return;
        }

        // Get current git HEAD hash for change detection
        let current_hash = Self::get_git_head_hash(git_root);

        // Check if any entry has a different git hash
        for entry in self.entries.values_mut() {
            if let (Some(entry_hash), Some(current)) = (&entry.git_hash, &current_hash) {
                if entry_hash != current {
                    entry.value.results.clear(); // Mark as invalid
                }
            }
        }
    }

    fn get_git_head_hash(git_root: &Path) -> Option<String> {
        let output = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(git_root)
            .output()
            .ok()?;

        if output.status.success() {
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            None
        }
    }

    /// Invalidate cache entries when ignore config changes
    pub fn invalidate_on_ignore_change(&mut self, ignore_files: &[PathBuf]) {
        let current_hash = self.compute_files_hash(ignore_files);

        for entry in self.entries.values_mut() {
            if let Some(entry_hash) = &entry.ignore_hash {
                if entry_hash != &current_hash {
                    entry.value.results.clear();
                }
            }
        }
    }

    /// Invalidate cache entries when budget config changes
    pub fn invalidate_on_budget_change(&mut self, config_paths: &[PathBuf]) {
        let current_hash = self.compute_files_hash(config_paths);

        for entry in self.entries.values_mut() {
            if let Some(entry_hash) = &entry.budget_hash {
                if entry_hash != &current_hash {
                    entry.value.results.clear();
                }
            }
        }
    }

    fn compute_files_hash(&self, files: &[PathBuf]) -> String {
        let mut combined = String::new();
        for file in files {
            if let Ok(content) = fs::read_to_string(file) {
                combined.push_str(&content);
            }
        }
        // Simple hash for change detection
        format!(
            "{:x}",
            combined.len() as u64 * 31
                + combined.bytes().fold(0u64, |a, b| a.wrapping_add(b as u64))
        )
    }

    pub fn recover_from_corrupt(&mut self) -> Result<(), CacheError> {
        let cache_file = self.cache_dir.join("search_cache.json");
        if cache_file.exists() {
            // Backup corrupt file
            let backup_file = self.cache_dir.join("search_cache.corrupt");
            fs::rename(&cache_file, &backup_file).map_err(|e| CacheError::Write(e.to_string()))?;
        }
        self.entries.clear();
        Ok(())
    }

    /// Full invalidation with git status check
    pub fn invalidate_on_full_check(&mut self, git_root: &Path) {
        // Invalidate based on git changes
        self.invalidate_on_git_change(git_root);

        // Check .git/index mtime for staged changes
        let index_file = git_root.join(".git").join("index");
        if let Ok(metadata) = fs::metadata(&index_file) {
            if let Ok(mtime) = metadata.modified() {
                let mtime_secs = mtime.duration_since(UNIX_EPOCH).unwrap().as_secs();
                if let Some(last) = self.last_git_mtime {
                    if mtime_secs > last {
                        self.clear(); // Staged changes invalidate all
                    }
                }
                self.last_git_mtime = Some(mtime_secs);
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("Failed to read cache: {0}")]
    Read(String),

    #[error("Failed to write cache: {0}")]
    Write(String),

    #[error("Cache serialization error: {0}")]
    Serialize(String),

    #[error("Cache is corrupt: {0}")]
    Corrupt(String),
}

fn current_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_search_cache_new() {
        let temp = TempDir::new().unwrap();
        let cache = SearchCache::new(temp.path().to_path_buf());
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn test_insert_and_get() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![SearchResult {
                file: PathBuf::from("test.rs"),
                line_number: 10,
                content: "fn main()".to_string(),
                context: "fn main() {}".to_string(),
            }],
            query: "fn main".to_string(),
            timestamp: current_time(),
        };

        cache.insert("key1".to_string(), value, 0);

        let entry = cache.get("key1").unwrap();
        assert_eq!(entry.key, "key1");
    }

    #[test]
    fn test_invalidate() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert("key1".to_string(), value, 0);
        cache.invalidate("key1");

        assert!(cache.get("key1").is_none());
    }

    #[test]
    fn test_invalidate_for_file() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![SearchResult {
                file: PathBuf::from("test.rs"),
                line_number: 10,
                content: "fn main()".to_string(),
                context: "fn main() {}".to_string(),
            }],
            query: "fn".to_string(),
            timestamp: current_time(),
        };

        cache.insert("key1".to_string(), value, 0);
        cache.invalidate_for_file(&PathBuf::from("test.rs"));

        assert!(cache.get("key1").is_none());
    }

    #[test]
    fn test_is_valid() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert("key1".to_string(), value, 0);

        // Should be valid with no watched files
        assert!(cache.is_valid("key1", &[]));
    }

    #[test]
    fn test_save_and_load() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };
        cache.insert("key1".to_string(), value, 0);

        cache.save().unwrap();

        let mut cache2 = SearchCache::new(temp.path().to_path_buf());
        cache2.load().unwrap();

        assert!(cache2.get("key1").is_some());
    }

    #[test]
    fn test_recover_from_corrupt() {
        let temp = TempDir::new().unwrap();
        let cache_file = temp.path().join("search_cache.json");

        // Write corrupt data
        fs::write(&cache_file, "not valid json {{{").unwrap();

        let mut cache = SearchCache::new(temp.path().to_path_buf());
        let result = cache.load();
        assert!(result.is_err());

        cache.recover_from_corrupt().unwrap();
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn test_clear() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert("key1".to_string(), value, 0);
        cache.clear();

        assert!(cache.get("key1").is_none());
    }

    #[test]
    fn test_insert_with_context() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert_with_context(
            "key1".to_string(),
            value,
            0,
            Some("abc123".to_string()),
            Some("def456".to_string()),
            None,
        );

        let entry = cache.get("key1").unwrap();
        assert_eq!(entry.git_hash, Some("abc123".to_string()));
        assert_eq!(entry.ignore_hash, Some("def456".to_string()));
    }

    #[test]
    fn test_invalidate_on_git_change() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        // Add entry with git hash
        let value = SearchCacheValue {
            results: vec![SearchResult {
                file: PathBuf::from("test.rs"),
                line_number: 10,
                content: "fn main()".to_string(),
                context: "fn main() {}".to_string(),
            }],
            query: "fn main".to_string(),
            timestamp: current_time(),
        };

        // Insert with None git hash (was created before git tracking)
        cache.insert_with_context(
            "key1".to_string(),
            value,
            0,
            None, // No git hash means it should be invalidated when git appears
            None,
            None,
        );

        // Call invalidate - since this isn't a git repo, entries with no git hash
        // but where git now exists will not be affected (current_hash is None)
        cache.invalidate_on_git_change(temp.path());

        // The entry still has results since current_hash is None
        let entry = cache.get("key1").unwrap();
        assert!(!entry.value.results.is_empty()); // Non-git dir doesn't invalidate
    }

    #[test]
    fn test_invalidate_on_ignore_change() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let ignore_file = temp.path().join(".chatbotignore");
        std::fs::write(&ignore_file, "*.log").unwrap();

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert_with_context(
            "key1".to_string(),
            value,
            0,
            None,
            Some("old_hash".to_string()),
            None,
        );

        // Modify the ignore file
        std::fs::write(&ignore_file, "*.txt").unwrap();

        cache.invalidate_on_ignore_change(&[ignore_file]);

        // Entry should have empty results since ignore hash changed
        let entry = cache.get("key1").unwrap();
        assert!(entry.value.results.is_empty());
    }

    #[test]
    fn test_cache_entry_has_hash_fields() {
        let temp = TempDir::new().unwrap();
        let mut cache = SearchCache::new(temp.path().to_path_buf());

        let value = SearchCacheValue {
            results: vec![],
            query: "test".to_string(),
            timestamp: current_time(),
        };

        cache.insert_with_context(
            "key1".to_string(),
            value,
            0,
            Some("git_hash".to_string()),
            Some("ignore_hash".to_string()),
            Some("budget_hash".to_string()),
        );

        let entry = cache.get("key1").unwrap();
        assert_eq!(entry.git_hash, Some("git_hash".to_string()));
        assert_eq!(entry.ignore_hash, Some("ignore_hash".to_string()));
        assert_eq!(entry.budget_hash, Some("budget_hash".to_string()));
    }
}
