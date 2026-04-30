//! Session management commands.
//!
//! Provides `session list`, `session inspect`, and `session delete` subcommands
//! backed by the chatbot-state repository layer.

use crate::app_dirs::AppDirs;
use chatbot_state::{ProviderHandleRepository, SessionIndex, SessionIndexEntry, SessionStatus};

/// List sessions with optional filtering.
pub fn list_sessions(workspace_filter: Option<&str>, status_filter: Option<&str>) -> i32 {
    let dirs = match AppDirs::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Failed to get app directories: {}", e);
            return 1;
        }
    };

    let mut index = SessionIndex::new(dirs.session_index_dir());
    if let Err(e) = index.load() {
        eprintln!("Failed to load session index: {}", e);
        return 1;
    }

    let mut sessions: Vec<&SessionIndexEntry> = index.list_by_activity();

    // Apply workspace filter
    if let Some(ws) = workspace_filter {
        sessions.retain(|s| {
            s.workspace
                .as_ref()
                .map(|w| w.to_string_lossy().contains(ws))
                .unwrap_or(false)
        });
    }

    // Apply status filter
    if let Some(status_str) = status_filter {
        let status = match status_str.to_lowercase().as_str() {
            "active" => SessionStatus::Active,
            "idle" => SessionStatus::Idle,
            "completed" => SessionStatus::Completed,
            "archived" => SessionStatus::Archived,
            _ => {
                eprintln!(
                    "Unknown status: {}. Use active, idle, completed, or archived.",
                    status_str
                );
                return 1;
            }
        };
        sessions.retain(|s| s.status == status);
    }

    if sessions.is_empty() {
        println!("No sessions found.");
        return 0;
    }

    let total = sessions.len();
    println!(
        "{:<36} {:<20} {:<10} {:<20}",
        "SESSION ID", "TITLE", "STATUS", "LAST ACTIVITY"
    );
    println!("{}", "-".repeat(86));
    for session in &sessions {
        let title = if session.title.len() > 18 {
            format!("{}...", &session.title[..15])
        } else {
            session.title.clone()
        };
        let workspace = session
            .workspace
            .as_ref()
            .map(|w| w.to_string_lossy().to_string())
            .unwrap_or_else(|| "-".to_string());
        println!(
            "{:<36} {:<20} {:<10} {:<20}",
            session.session_id,
            title,
            format!("{:?}", session.status),
            session.last_activity.format("%Y-%m-%d %H:%M")
        );
        if let Some(provider) = &session.provider {
            println!("  provider: {}, workspace: {}", provider, workspace);
        } else {
            println!("  workspace: {}", workspace);
        }
    }
    println!("\nTotal: {} sessions", total);

    0
}

/// Inspect a specific session.
pub fn inspect_session(session_id: &str) -> i32 {
    let dirs = match AppDirs::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Failed to get app directories: {}", e);
            return 1;
        }
    };

    let mut index = SessionIndex::new(dirs.session_index_dir());
    if let Err(e) = index.load() {
        eprintln!("Failed to load session index: {}", e);
        return 1;
    }

    let session = match index.get(session_id) {
        Some(s) => s,
        None => {
            eprintln!("Session not found: {}", session_id);
            return 1;
        }
    };

    println!("Session: {}", session_id);
    println!("  Title: {}", session.title);
    println!("  Status: {:?}", session.status);
    println!(
        "  Created: {}",
        session.timestamp.format("%Y-%m-%d %H:%M:%S")
    );
    println!(
        "  Last Activity: {}",
        session.last_activity.format("%Y-%m-%d %H:%M:%S")
    );

    if let Some(ref model) = session.model {
        println!("  Model: {}", model);
    }
    if let Some(ref provider) = session.provider {
        println!("  Provider: {}", provider);
    }
    if let Some(ref workspace) = session.workspace {
        println!("  Workspace: {}", workspace.display());
    }

    println!("  Messages: {}", session.message_count);
    println!("  Tool Calls: {}", session.tool_call_count);

    if !session.tags.is_empty() {
        println!("  Tags: {}", session.tags.join(", "));
    }

    // Show handle info if available
    let handles_repo = ProviderHandleRepository::new(dirs.session_handles_root());
    if handles_repo.exists(session_id) {
        match handles_repo.load(session_id) {
            Ok(handles) => {
                if !handles.is_empty() {
                    println!("  Provider Handles:");
                    for handle in handles.iter() {
                        println!("    - {}: {}", handle.provider, handle.handle);
                    }
                }
            }
            Err(e) => {
                println!("  (Failed to load handles: {})", e);
            }
        }
    }

    // Transcript info
    let transcript_path = dirs.session_path(session_id);
    if transcript_path.exists() {
        let metadata = std::fs::metadata(&transcript_path).ok();
        let size = metadata.map(|m| m.len()).unwrap_or(0);
        println!("  Transcript: {} bytes", size);
    }

    0
}

/// Delete a session.
pub fn delete_session(session_id: &str, force: bool) -> i32 {
    let dirs = match AppDirs::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Failed to get app directories: {}", e);
            return 1;
        }
    };

    let mut index = SessionIndex::new(dirs.session_index_dir());
    if let Err(e) = index.load() {
        eprintln!("Failed to load session index: {}", e);
        return 1;
    }

    // Check if session exists
    let session = match index.get(session_id) {
        Some(s) => s.clone(),
        None => {
            eprintln!("Session not found: {}", session_id);
            return 1;
        }
    };

    // Confirm deletion unless force is set
    if !force && session.status == SessionStatus::Active {
        println!(
            "Session '{}' is still active. Use --force to delete anyway.",
            session_id
        );
        return 1;
    }

    // Remove from index
    index.remove(session_id);
    if let Err(e) = index.save() {
        eprintln!("Failed to update session index: {}", e);
        return 1;
    }

    // Delete transcript file
    let transcript_path = dirs.session_path(session_id);
    if transcript_path.exists() {
        if let Err(e) = std::fs::remove_file(&transcript_path) {
            eprintln!("Warning: Failed to delete transcript: {}", e);
        }
    }

    // Delete handles
    let handles_repo = ProviderHandleRepository::new(dirs.session_handles_root());
    if let Err(e) = handles_repo.delete(session_id) {
        eprintln!("Warning: Failed to delete handles: {}", e);
    }

    println!("Deleted session: {}", session_id);
    0
}

/// Export a session.
pub fn export_session(session_id: &str, export_path: &str) -> i32 {
    use chatbot_state::export_session as export;

    let dirs = match AppDirs::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Failed to get app directories: {}", e);
            return 1;
        }
    };

    let mut index = SessionIndex::new(dirs.session_index_dir());
    if let Err(e) = index.load() {
        eprintln!("Failed to load session index: {}", e);
        return 1;
    }

    let session = match index.get(session_id) {
        Some(s) => s.clone(),
        None => {
            eprintln!("Session not found: {}", session_id);
            return 1;
        }
    };

    let transcript_path = dirs.session_path(session_id);
    if !transcript_path.exists() {
        eprintln!("Session transcript not found");
        return 1;
    }

    let handles_repo = ProviderHandleRepository::new(dirs.session_handles_root());
    let handles = handles_repo.load(session_id).unwrap_or_default();

    let path = std::path::PathBuf::from(export_path);
    if let Err(e) = export(&path, &session, &transcript_path, &handles) {
        eprintln!("Failed to export session: {}", e);
        return 1;
    }

    println!("Exported session {} to {}", session_id, export_path);
    0
}

/// Import a session.
pub fn import_session(export_path: &str) -> i32 {
    use chatbot_state::import_session as import;

    let dirs = match AppDirs::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Failed to get app directories: {}", e);
            return 1;
        }
    };

    let path = std::path::PathBuf::from(export_path);
    if !path.exists() {
        eprintln!("Export file not found: {}", export_path);
        return 1;
    }

    match import(
        &path,
        &dirs.sessions.join("index"),
        &dirs.sessions.join("transcripts"),
        &dirs.sessions.join("handles"),
    ) {
        Ok(result) => {
            println!(
                "Imported session {} ({} events, {} handles)",
                result.session_id, result.events_imported, result.handles_imported
            );
            0
        }
        Err(e) => {
            eprintln!("Failed to import session: {}", e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_list_sessions_empty() {
        let temp_dir = tempdir().unwrap();
        let sessions_dir = temp_dir.path().to_path_buf();
        let index_dir = sessions_dir.join("index");
        std::fs::create_dir_all(&index_dir).ok();

        let index = SessionIndex::new(index_dir);
        let sessions = index.list_by_activity();
        assert!(sessions.is_empty());
    }

    #[test]
    fn test_list_sessions_with_entries() {
        let temp_dir = tempdir().unwrap();
        let sessions_dir = temp_dir.path().to_path_buf();
        let index_dir = sessions_dir.join("index");
        std::fs::create_dir_all(&index_dir).ok();

        let mut index = SessionIndex::new(index_dir.clone());

        let entry = SessionIndexEntry {
            session_id: "test-session".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "Test Session".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            status: SessionStatus::Active,
            tags: vec!["test".to_string()],
            message_count: 5,
            tool_call_count: 2,
        };
        index.upsert(entry);
        index.save().unwrap();

        let mut reloaded = SessionIndex::new(index_dir);
        reloaded.load().unwrap();
        let sessions = reloaded.list_by_activity();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].session_id, "test-session");
    }

    #[test]
    fn test_inspect_session() {
        let temp_dir = tempdir().unwrap();
        let sessions_dir = temp_dir.path().to_path_buf();
        let index_dir = sessions_dir.join("index");
        std::fs::create_dir_all(&index_dir).ok();

        let mut index = SessionIndex::new(index_dir.clone());

        let entry = SessionIndexEntry {
            session_id: "inspect-test".to_string(),
            workspace: Some(temp_dir.path().to_path_buf()),
            title: "Inspect Test".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            status: SessionStatus::Active,
            tags: vec![],
            message_count: 3,
            tool_call_count: 1,
        };
        index.upsert(entry);
        index.save().unwrap();

        let mut reloaded = SessionIndex::new(index_dir);
        reloaded.load().unwrap();
        let session = reloaded.get("inspect-test").unwrap();
        assert_eq!(session.title, "Inspect Test");
        assert_eq!(session.message_count, 3);
    }

    #[test]
    fn test_delete_session_removes_from_index() {
        let temp_dir = tempdir().unwrap();
        let sessions_dir = temp_dir.path().to_path_buf();
        let index_dir = sessions_dir.join("index");
        std::fs::create_dir_all(&index_dir).ok();

        let mut index = SessionIndex::new(index_dir.clone());

        let entry = SessionIndexEntry {
            session_id: "delete-test".to_string(),
            workspace: None,
            title: "Delete Test".to_string(),
            timestamp: chrono::Utc::now(),
            last_activity: chrono::Utc::now(),
            model: None,
            provider: None,
            status: SessionStatus::Completed,
            tags: vec![],
            message_count: 0,
            tool_call_count: 0,
        };
        index.upsert(entry.clone());
        index.save().ok();

        // Delete
        index.remove("delete-test");
        index.save().ok();

        // Verify removed
        assert!(index.get("delete-test").is_none());
    }
}
