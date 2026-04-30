use super::types::{SessionIndex, SessionIndexEntry, SessionStatus};
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_session_index_new() {
    let temp_dir = TempDir::new().unwrap();
    let index = SessionIndex::new(temp_dir.path().to_path_buf());
    assert!(index.list_by_activity().is_empty());
}

#[test]
fn test_session_index_upsert_and_get() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let entry = SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: Some(PathBuf::from("/workspace")),
        title: "Test Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: Some("gpt-4".to_string()),
        provider: None,
        status: SessionStatus::Active,
        tags: vec!["test".to_string()],
        message_count: 10,
        tool_call_count: 5,
    };

    index.upsert(entry);
    assert_eq!(index.get("session-1").unwrap().title, "Test Session");
}

#[test]
fn test_session_index_search_by_title() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "My Test Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let results = index.search("test");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].session_id, "session-1");
}

#[test]
fn test_session_index_search_by_workspace() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: Some(PathBuf::from("/workspace/project")),
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let results = index.search("workspace");
    assert_eq!(results.len(), 1);
}

#[test]
fn test_session_index_search_by_tag() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec!["rust".to_string(), "cli".to_string()],
        message_count: 0,
        tool_call_count: 0,
    });

    let results = index.search("rust");
    assert_eq!(results.len(), 1);
}

#[test]
fn test_session_index_list_by_activity() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let older = chrono::Utc::now() - chrono::Duration::hours(1);
    index.upsert(SessionIndexEntry {
        session_id: "old-session".to_string(),
        workspace: None,
        title: "Old Session".to_string(),
        timestamp: older,
        last_activity: older,
        model: None,
        provider: None,
        status: SessionStatus::Idle,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "new-session".to_string(),
        workspace: None,
        title: "New Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let by_activity = index.list_by_activity();
    assert_eq!(by_activity[0].session_id, "new-session");
    assert_eq!(by_activity[1].session_id, "old-session");
}

#[test]
fn test_session_index_list_by_status() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "active-1".to_string(),
        workspace: None,
        title: "Active".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "completed-1".to_string(),
        workspace: None,
        title: "Completed".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Completed,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let active = index.list_by_status(SessionStatus::Active);
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].session_id, "active-1");
}

#[test]
fn test_session_index_list_by_workspace() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let workspace = PathBuf::from("/workspace/project1");

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: Some(workspace.clone()),
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "session-2".to_string(),
        workspace: Some(PathBuf::from("/workspace/project2")),
        title: "Session Two".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let results = index.list_by_workspace(&workspace);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].session_id, "session-1");
}

#[test]
fn test_session_index_list_by_tag() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec!["feature-x".to_string()],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "session-2".to_string(),
        workspace: None,
        title: "Session Two".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec!["feature-y".to_string()],
        message_count: 0,
        tool_call_count: 0,
    });

    let results = index.list_by_tag("feature-x");
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].session_id, "session-1");
}

#[test]
fn test_session_index_add_remove_tag() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.add_tag("session-1", "new-tag".to_string());
    assert!(index
        .get("session-1")
        .unwrap()
        .tags
        .contains(&"new-tag".to_string()));

    index.remove_tag("session-1", "new-tag");
    assert!(!index
        .get("session-1")
        .unwrap()
        .tags
        .contains(&"new-tag".to_string()));
}

#[test]
fn test_session_index_update_status() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "Session One".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.update_status("session-1", SessionStatus::Completed);
    assert_eq!(
        index.get("session-1").unwrap().status,
        SessionStatus::Completed
    );
}

#[test]
fn test_session_index_touch() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let old_time = chrono::Utc::now() - chrono::Duration::hours(1);
    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: None,
        title: "Session One".to_string(),
        timestamp: old_time,
        last_activity: old_time,
        model: None,
        provider: None,
        status: SessionStatus::Idle,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.touch("session-1");
    assert!(index.get("session-1").unwrap().last_activity > old_time);
}

#[test]
fn test_session_index_cleanup_stale() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let old_time = chrono::Utc::now() - chrono::Duration::days(30);
    index.upsert(SessionIndexEntry {
        session_id: "stale-session".to_string(),
        workspace: None,
        title: "Stale Session".to_string(),
        timestamp: old_time,
        last_activity: old_time,
        model: None,
        provider: None,
        status: SessionStatus::Idle,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "active-session".to_string(),
        workspace: None,
        title: "Active Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let removed = index.cleanup_stale(7);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0], "stale-session");
    assert!(index.get("active-session").is_some());
}

#[test]
fn test_session_index_save_load() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: Some(PathBuf::from("/workspace")),
        title: "Test Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: Some("gpt-4".to_string()),
        provider: None,
        status: SessionStatus::Active,
        tags: vec!["test".to_string()],
        message_count: 10,
        tool_call_count: 5,
    });

    index.save().unwrap();

    let mut loaded_index = SessionIndex::new(temp_dir.path().to_path_buf());
    loaded_index.load().unwrap();

    assert_eq!(loaded_index.get("session-1").unwrap().title, "Test Session");
}

#[test]
fn empty_session_index_recovers_from_transcripts() {
    use crate::{TranscriptEvent, TranscriptStore};

    let dir = TempDir::new().unwrap();
    let index_dir = dir.path().join("index");
    let mut index = SessionIndex::new(index_dir.clone());
    std::fs::write(index_dir.join("session_index.json"), []).unwrap();
    let transcripts = dir.path().join("transcripts");
    std::fs::create_dir(&transcripts).unwrap();

    for (id, workspace, minute) in [
        ("first", "/workspace/first", "01"),
        ("second", "/workspace/second", "02"),
    ] {
        let path = transcripts.join(format!("{id}.jsonl"));
        let store = TranscriptStore::new(path).unwrap();
        store.open().unwrap();
        store
            .append(&TranscriptEvent::SessionStart {
                session_id: id.into(),
                timestamp: "2026-12-01T12:00:00Z".into(),
                working_directory: workspace.into(),
            })
            .unwrap();
        store
            .append(&TranscriptEvent::message("user", &format!("Resume {id}")))
            .unwrap();
        store
            .append(&TranscriptEvent::model_request("test-model", 1, None))
            .unwrap();
        store
            .append(&TranscriptEvent::tool_use(
                "test-tool",
                "call-1",
                serde_json::json!({}),
            ))
            .unwrap();
        store
            .append(&TranscriptEvent::SessionEnd {
                session_id: id.into(),
                timestamp: format!("2026-12-01T12:{minute}:00Z"),
                reason: "completed".into(),
            })
            .unwrap();
    }

    index.load().unwrap();
    assert_eq!(index.len(), 2);
    assert_eq!(index.newest_session().unwrap().session_id, "second");
    index.save().unwrap();

    let mut reloaded = SessionIndex::new(index_dir);
    reloaded.load().unwrap();
    let entry = reloaded.get("first").unwrap();
    assert_eq!(entry.title, "Resume first");
    assert_eq!(entry.workspace, Some(PathBuf::from("/workspace/first")));
    assert_eq!(entry.model.as_deref(), Some("test-model"));
    assert_eq!(entry.message_count, 1);
    assert_eq!(entry.tool_call_count, 1);
}

#[cfg(unix)]
#[test]
fn saving_session_index_replaces_the_file_atomically() {
    use std::io::Read;

    let dir = TempDir::new().unwrap();
    let index = SessionIndex::new(dir.path().to_path_buf());
    let path = dir.path().join("session_index.json");
    std::fs::write(&path, "{ }").unwrap();
    let mut old_file = std::fs::File::open(&path).unwrap();

    index.save().unwrap();

    let mut old_contents = String::new();
    old_file.read_to_string(&mut old_contents).unwrap();
    assert_eq!(old_contents, "{ }");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{}");
}

#[test]
fn test_session_status_variants() {
    assert!(matches!(SessionStatus::Active, SessionStatus::Active));
    assert!(matches!(SessionStatus::Idle, SessionStatus::Idle));
    assert!(matches!(SessionStatus::Completed, SessionStatus::Completed));
    assert!(matches!(SessionStatus::Archived, SessionStatus::Archived));
}

#[test]
fn test_newest_session() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let older = chrono::Utc::now() - chrono::Duration::hours(1);
    index.upsert(SessionIndexEntry {
        session_id: "old-session".to_string(),
        workspace: None,
        title: "Old Session".to_string(),
        timestamp: older,
        last_activity: older,
        model: None,
        provider: None,
        status: SessionStatus::Idle,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let newer = chrono::Utc::now();
    index.upsert(SessionIndexEntry {
        session_id: "new-session".to_string(),
        workspace: None,
        title: "New Session".to_string(),
        timestamp: newer,
        last_activity: newer,
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let newest = index.newest_session().unwrap();
    assert_eq!(newest.session_id, "new-session");
}

#[test]
fn test_newest_session_empty() {
    let temp_dir = TempDir::new().unwrap();
    let index = SessionIndex::new(temp_dir.path().to_path_buf());
    assert!(index.newest_session().is_none());
}

#[test]
fn test_newest_for_workspace() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    let workspace = PathBuf::from("/workspace/project");
    let older = chrono::Utc::now() - chrono::Duration::hours(1);
    index.upsert(SessionIndexEntry {
        session_id: "old-ws".to_string(),
        workspace: Some(workspace.clone()),
        title: "Old WS Session".to_string(),
        timestamp: older,
        last_activity: older,
        model: None,
        provider: None,
        status: SessionStatus::Idle,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let newer = chrono::Utc::now();
    index.upsert(SessionIndexEntry {
        session_id: "new-ws".to_string(),
        workspace: Some(workspace.clone()),
        title: "New WS Session".to_string(),
        timestamp: newer,
        last_activity: newer,
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    index.upsert(SessionIndexEntry {
        session_id: "other-ws".to_string(),
        workspace: Some(PathBuf::from("/other/workspace")),
        title: "Other WS Session".to_string(),
        timestamp: newer,
        last_activity: newer,
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let newest = index.newest_for_workspace(&workspace).unwrap();
    assert_eq!(newest.session_id, "new-ws");
}

#[test]
fn test_newest_for_workspace_no_match() {
    let temp_dir = TempDir::new().unwrap();
    let mut index = SessionIndex::new(temp_dir.path().to_path_buf());

    index.upsert(SessionIndexEntry {
        session_id: "session-1".to_string(),
        workspace: Some(PathBuf::from("/workspace")),
        title: "Session".to_string(),
        timestamp: chrono::Utc::now(),
        last_activity: chrono::Utc::now(),
        model: None,
        provider: None,
        status: SessionStatus::Active,
        tags: vec![],
        message_count: 0,
        tool_call_count: 0,
    });

    let result = index.newest_for_workspace(&PathBuf::from("/nonexistent"));
    assert!(result.is_none());
}
