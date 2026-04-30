//! Multi-file transaction support for atomic multi-file edits.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// A file edit within a transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEdit {
    /// File path (relative or absolute).
    pub path: PathBuf,
    /// Old content (for verification/diff).
    pub old_content: Option<String>,
    /// New content.
    pub new_content: String,
    /// Is this a create operation?
    pub is_create: bool,
}

/// Transaction status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransactionStatus {
    /// Transaction is pending.
    Pending,
    /// Transaction is being applied.
    Applying,
    /// Transaction completed successfully.
    Committed,
    /// Transaction failed and was rolled back.
    RolledBack,
}

/// A multi-file transaction for atomic edits.
#[derive(Debug, Clone)]
pub struct Transaction {
    /// Unique transaction ID.
    pub id: String,
    /// Files to edit.
    pub edits: Vec<FileEdit>,
    /// Status of the transaction.
    pub status: TransactionStatus,
    /// Created timestamp.
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// Committed timestamp (if applicable).
    pub committed_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Description of the transaction.
    pub description: Option<String>,
    /// Checkpoint ID for rollback.
    pub checkpoint_id: Option<String>,
}

impl Transaction {
    /// Create a new transaction.
    pub fn new(id: String) -> Self {
        Self {
            id,
            edits: Vec::new(),
            status: TransactionStatus::Pending,
            created_at: chrono::Utc::now(),
            committed_at: None,
            description: None,
            checkpoint_id: None,
        }
    }

    /// Add a file edit to the transaction.
    pub fn add_edit(&mut self, edit: FileEdit) {
        self.edits.push(edit);
    }

    /// Set the transaction description.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Set a checkpoint ID for rollback.
    pub fn with_checkpoint(mut self, checkpoint_id: impl Into<String>) -> Self {
        self.checkpoint_id = Some(checkpoint_id.into());
        self
    }

    /// Mark transaction as applying.
    pub fn apply(&mut self) {
        self.status = TransactionStatus::Applying;
    }

    /// Mark transaction as committed.
    pub fn commit(&mut self) {
        self.status = TransactionStatus::Committed;
        self.committed_at = Some(chrono::Utc::now());
    }

    /// Mark transaction as rolled back.
    pub fn rollback(&mut self) {
        self.status = TransactionStatus::RolledBack;
    }

    /// Check if transaction can be committed.
    pub fn can_commit(&self) -> bool {
        self.status == TransactionStatus::Pending || self.status == TransactionStatus::Applying
    }

    /// Get the number of files in this transaction.
    pub fn file_count(&self) -> usize {
        self.edits.len()
    }

    /// Get all file paths in this transaction.
    pub fn file_paths(&self) -> Vec<PathBuf> {
        self.edits.iter().map(|e| e.path.clone()).collect()
    }
}

/// Transaction builder for fluent construction.
pub struct TransactionBuilder {
    id: String,
    edits: Vec<FileEdit>,
    description: Option<String>,
    checkpoint_id: Option<String>,
}

impl TransactionBuilder {
    /// Create a new transaction builder.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            edits: Vec::new(),
            description: None,
            checkpoint_id: None,
        }
    }

    /// Add a file edit.
    pub fn add_edit(
        mut self,
        path: PathBuf,
        old_content: Option<String>,
        new_content: String,
    ) -> Self {
        let is_create = old_content.is_none();
        self.edits.push(FileEdit {
            path,
            old_content,
            new_content,
            is_create,
        });
        self
    }

    /// Add a create file edit.
    pub fn create_file(mut self, path: PathBuf, content: String) -> Self {
        self.edits.push(FileEdit {
            path,
            old_content: None,
            new_content: content,
            is_create: true,
        });
        self
    }

    /// Add a modify file edit.
    pub fn modify_file(mut self, path: PathBuf, old_content: String, new_content: String) -> Self {
        self.edits.push(FileEdit {
            path,
            old_content: Some(old_content),
            new_content,
            is_create: false,
        });
        self
    }

    /// Set the description.
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Set the checkpoint ID.
    pub fn checkpoint(mut self, checkpoint_id: impl Into<String>) -> Self {
        self.checkpoint_id = Some(checkpoint_id.into());
        self
    }

    /// Build the transaction.
    pub fn build(self) -> Transaction {
        Transaction {
            id: self.id,
            edits: self.edits,
            status: TransactionStatus::Pending,
            created_at: chrono::Utc::now(),
            committed_at: None,
            description: self.description,
            checkpoint_id: self.checkpoint_id,
        }
    }
}

/// Transaction manager for applying and rolling back transactions.
pub struct TransactionManager {
    /// Applied transactions (for rollback support).
    applied_transactions: HashMap<String, Transaction>,
    /// Directory for temporary files during rollback.
    #[allow(dead_code)]
    rollback_dir: PathBuf,
}

impl TransactionManager {
    /// Create a new transaction manager.
    pub fn new(rollback_dir: PathBuf) -> Self {
        Self {
            applied_transactions: HashMap::new(),
            rollback_dir,
        }
    }

    /// Apply a transaction to the filesystem.
    pub fn apply_transaction(
        &self,
        transaction: &Transaction,
    ) -> std::result::Result<(), TransactionError> {
        // Verify all files exist (for non-create operations)
        for edit in &transaction.edits {
            if !edit.is_create && !edit.path.exists() {
                return Err(TransactionError::FileNotFound(edit.path.clone()));
            }
        }

        // Store original content for rollback
        let mut originals: HashMap<PathBuf, Option<String>> = HashMap::new();
        for edit in &transaction.edits {
            let original = if edit.path.exists() {
                std::fs::read_to_string(&edit.path).ok()
            } else {
                None
            };
            originals.insert(edit.path.clone(), original);
        }

        // Write all files
        for edit in &transaction.edits {
            if let Some(parent) = edit.path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    TransactionError::IoError(format!("Failed to create directory: {}", e))
                })?;
            }
            std::fs::write(&edit.path, &edit.new_content)
                .map_err(|e| TransactionError::IoError(format!("Failed to write file: {}", e)))?;
        }

        Ok(())
    }

    /// Rollback a transaction.
    pub fn rollback_transaction(
        &self,
        transaction: &Transaction,
    ) -> std::result::Result<(), TransactionError> {
        // This would restore original files
        // In production, you'd store originals in a temp directory
        for edit in &transaction.edits {
            if let Some(old_content) = &edit.old_content {
                std::fs::write(&edit.path, old_content)
                    .map_err(|e| TransactionError::IoError(format!("Rollback failed: {}", e)))?;
            } else if edit.path.exists() {
                std::fs::remove_file(&edit.path).map_err(|e| {
                    TransactionError::IoError(format!("Failed to remove new file: {}", e))
                })?;
            }
        }

        Ok(())
    }

    /// Record a committed transaction.
    pub fn record_transaction(&mut self, transaction: Transaction) {
        self.applied_transactions
            .insert(transaction.id.clone(), transaction);
    }

    /// Get a recorded transaction.
    pub fn get_transaction(&self, id: &str) -> Option<&Transaction> {
        self.applied_transactions.get(id)
    }

    /// List all recorded transactions.
    pub fn list_transactions(&self) -> Vec<&Transaction> {
        self.applied_transactions.values().collect()
    }
}

/// Transaction errors.
#[derive(Debug, Clone)]
pub enum TransactionError {
    /// File not found.
    FileNotFound(PathBuf),
    /// IO error.
    IoError(String),
    /// Verification failed.
    VerificationFailed(PathBuf),
    /// Transaction not found.
    NotFound(String),
}

impl std::fmt::Display for TransactionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::result::Result<(), std::fmt::Error> {
        match self {
            TransactionError::FileNotFound(path) => write!(f, "File not found: {}", path.display()),
            TransactionError::IoError(msg) => write!(f, "IO error: {}", msg),
            TransactionError::VerificationFailed(path) => {
                write!(f, "Verification failed for: {}", path.display())
            }
            TransactionError::NotFound(id) => write!(f, "Transaction not found: {}", id),
        }
    }
}

impl std::error::Error for TransactionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_new() {
        let tx = Transaction::new("tx-1".to_string());
        assert_eq!(tx.id, "tx-1");
        assert_eq!(tx.status, TransactionStatus::Pending);
        assert!(tx.edits.is_empty());
    }

    #[test]
    fn test_transaction_add_edit() {
        let mut tx = Transaction::new("tx-1".to_string());
        tx.add_edit(FileEdit {
            path: PathBuf::from("test.txt"),
            old_content: Some("old".to_string()),
            new_content: "new".to_string(),
            is_create: false,
        });
        assert_eq!(tx.file_count(), 1);
    }

    #[test]
    fn test_transaction_commit() {
        let mut tx = Transaction::new("tx-1".to_string());
        tx.add_edit(FileEdit {
            path: PathBuf::from("test.txt"),
            old_content: None,
            new_content: "content".to_string(),
            is_create: true,
        });
        tx.commit();
        assert_eq!(tx.status, TransactionStatus::Committed);
        assert!(tx.committed_at.is_some());
    }

    #[test]
    fn test_transaction_builder() {
        let tx = TransactionBuilder::new("tx-1")
            .create_file(PathBuf::from("new.txt"), "content".to_string())
            .modify_file(
                PathBuf::from("existing.txt"),
                "old".to_string(),
                "new".to_string(),
            )
            .description("Test transaction")
            .checkpoint("cp-123")
            .build();

        assert_eq!(tx.id, "tx-1");
        assert_eq!(tx.file_count(), 2);
        assert_eq!(tx.description, Some("Test transaction".to_string()));
        assert_eq!(tx.checkpoint_id, Some("cp-123".to_string()));
    }

    #[test]
    fn test_transaction_status_transitions() {
        let mut tx = Transaction::new("tx-1".to_string());
        assert!(tx.can_commit());

        tx.apply();
        assert_eq!(tx.status, TransactionStatus::Applying);
        assert!(tx.can_commit());

        tx.commit();
        assert_eq!(tx.status, TransactionStatus::Committed);
        assert!(!tx.can_commit());

        let mut tx2 = Transaction::new("tx-2".to_string());
        tx2.rollback();
        assert_eq!(tx2.status, TransactionStatus::RolledBack);
        assert!(!tx.can_commit());
    }

    #[test]
    fn test_transaction_file_paths() {
        let tx = TransactionBuilder::new("tx-1")
            .add_edit(PathBuf::from("dir/file1.txt"), None, "content1".to_string())
            .add_edit(PathBuf::from("dir/file2.txt"), None, "content2".to_string())
            .build();

        let paths = tx.file_paths();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].ends_with("file1.txt"));
        assert!(paths[1].ends_with("file2.txt"));
    }

    #[test]
    fn test_transaction_error_display() {
        let err = TransactionError::FileNotFound(PathBuf::from("/nonexistent.txt"));
        assert!(err.to_string().contains("File not found"));

        let err2 = TransactionError::NotFound("tx-999".to_string());
        assert!(err2.to_string().contains("Transaction not found"));
    }

    #[test]
    fn test_transaction_can_commit() {
        let mut tx = Transaction::new("tx-1".to_string());
        assert!(tx.can_commit());

        tx.apply();
        assert!(tx.can_commit());

        tx.commit();
        assert!(!tx.can_commit());

        let mut tx2 = Transaction::new("tx-2".to_string());
        tx2.rollback();
        assert!(!tx2.can_commit());
    }
}
