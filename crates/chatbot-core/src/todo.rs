use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub id: String,
    pub description: String,
    pub status: TodoStatus,
    pub parent_id: Option<String>,
    pub blocked_by: Vec<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub enum TodoStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
    Blocked,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoList {
    items: HashMap<String, TodoItem>,
    ordered_ids: VecDeque<String>,
}

impl TodoList {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            ordered_ids: VecDeque::new(),
        }
    }

    pub fn add(&mut self, item: TodoItem) {
        let id = item.id.clone();
        self.items.insert(id.clone(), item);
        self.ordered_ids.push_back(id);
    }

    pub fn get(&self, id: &str) -> Option<&TodoItem> {
        self.items.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut TodoItem> {
        self.items.get_mut(id)
    }

    pub fn update_status(&mut self, id: &str, status: TodoStatus) -> bool {
        if let Some(item) = self.items.get_mut(id) {
            item.status = status.clone();
            if status == TodoStatus::Completed {
                item.completed_at = Some(chrono_now());
            }
            true
        } else {
            false
        }
    }

    pub fn mark_blocked(&mut self, id: &str) -> bool {
        self.update_status(id, TodoStatus::Blocked)
    }

    pub fn get_pending(&self) -> Vec<&TodoItem> {
        self.items
            .values()
            .filter(|item| item.status == TodoStatus::Pending)
            .collect()
    }

    pub fn get_in_progress(&self) -> Vec<&TodoItem> {
        self.items
            .values()
            .filter(|item| item.status == TodoStatus::InProgress)
            .collect()
    }

    pub fn get_completed(&self) -> Vec<&TodoItem> {
        self.items
            .values()
            .filter(|item| item.status == TodoStatus::Completed)
            .collect()
    }

    pub fn remove(&mut self, id: &str) -> Option<TodoItem> {
        self.ordered_ids.retain(|x| x != id);
        self.items.remove(id)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn topological_order(&self) -> Vec<String> {
        let mut result = Vec::new();
        let mut in_degree: HashMap<&str, usize> =
            self.items.keys().map(|k| (k.as_str(), 0)).collect();

        for item in self.items.values() {
            for blocker in &item.blocked_by {
                if let Some(degree) = in_degree.get_mut(blocker.as_str()) {
                    *degree += 1;
                }
            }
        }

        let mut queue: Vec<&str> = in_degree
            .iter()
            .filter(|(_, &degree)| degree == 0)
            .map(|(k, _)| *k)
            .collect();

        while let Some(node) = queue.pop() {
            result.push(node.to_string());
            if let Some(item) = self.items.get(node) {
                for dependent_id in &item.blocked_by {
                    if let Some(degree) = in_degree.get_mut(dependent_id.as_str()) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push(dependent_id.as_str());
                        }
                    }
                }
            }
        }

        result
    }
}

impl Default for TodoList {
    fn default() -> Self {
        Self::new()
    }
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    format!("{}", duration.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_todo_list_new() {
        let list = TodoList::new();
        assert!(list.is_empty());
    }

    #[test]
    fn test_todo_list_add() {
        let mut list = TodoList::new();
        let item = TodoItem {
            id: "1".to_string(),
            description: "Test task".to_string(),
            status: TodoStatus::Pending,
            parent_id: None,
            blocked_by: Vec::new(),
            created_at: "0".to_string(),
            completed_at: None,
        };
        list.add(item);
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn test_todo_status_update() {
        let mut list = TodoList::new();
        let item = TodoItem {
            id: "1".to_string(),
            description: "Test task".to_string(),
            status: TodoStatus::Pending,
            parent_id: None,
            blocked_by: Vec::new(),
            created_at: "0".to_string(),
            completed_at: None,
        };
        list.add(item);
        list.update_status("1", TodoStatus::Completed);
        let updated = list.get("1").unwrap();
        assert!(matches!(updated.status, TodoStatus::Completed));
        assert!(updated.completed_at.is_some());
    }

    #[test]
    fn test_get_pending_tasks() {
        let mut list = TodoList::new();
        list.add(TodoItem {
            id: "1".to_string(),
            description: "Pending task".to_string(),
            status: TodoStatus::Pending,
            parent_id: None,
            blocked_by: Vec::new(),
            created_at: "0".to_string(),
            completed_at: None,
        });
        list.add(TodoItem {
            id: "2".to_string(),
            description: "Completed task".to_string(),
            status: TodoStatus::Completed,
            parent_id: None,
            blocked_by: Vec::new(),
            created_at: "0".to_string(),
            completed_at: Some("0".to_string()),
        });
        let pending = list.get_pending();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, "1");
    }

    #[test]
    fn test_todo_removal() {
        let mut list = TodoList::new();
        list.add(TodoItem {
            id: "1".to_string(),
            description: "Test".to_string(),
            status: TodoStatus::Pending,
            parent_id: None,
            blocked_by: Vec::new(),
            created_at: "0".to_string(),
            completed_at: None,
        });
        let removed = list.remove("1");
        assert!(removed.is_some());
        assert!(list.is_empty());
    }
}
