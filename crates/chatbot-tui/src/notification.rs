use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub message: String,
    pub level: NotificationLevel,
    pub timestamp: DateTime<Utc>,
    pub read: bool,
    pub auto_dismiss: bool,
}

impl Notification {
    pub fn new(
        title: impl Into<String>,
        message: impl Into<String>,
        level: NotificationLevel,
    ) -> Self {
        Self {
            id: generate_id(),
            title: title.into(),
            message: message.into(),
            level,
            timestamp: Utc::now(),
            read: false,
            auto_dismiss: matches!(level, NotificationLevel::Info),
        }
    }

    pub fn info(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(title, message, NotificationLevel::Info)
    }

    pub fn success(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(title, message, NotificationLevel::Success)
    }

    pub fn warning(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(title, message, NotificationLevel::Warning)
    }

    pub fn error(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(title, message, NotificationLevel::Error)
    }

    pub fn mark_read(&mut self) {
        self.read = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

pub struct NotificationManager {
    notifications: VecDeque<Notification>,
    max_notifications: usize,
    listeners: Vec<Arc<RwLock<tokio::sync::mpsc::Sender<Notification>>>>,
}

impl NotificationManager {
    pub fn new(max_notifications: usize) -> Self {
        Self {
            notifications: VecDeque::new(),
            max_notifications,
            listeners: Vec::new(),
        }
    }

    pub fn push(&mut self, notification: Notification) {
        if self.notifications.len() >= self.max_notifications {
            self.notifications.pop_front();
        }
        self.notifications.push_back(notification.clone());
        self.broadcast(notification);
    }

    pub fn push_info(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push(Notification::info(title, message));
    }

    pub fn push_success(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push(Notification::success(title, message));
    }

    pub fn push_warning(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push(Notification::warning(title, message));
    }

    pub fn push_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.push(Notification::error(title, message));
    }

    pub fn list(&self) -> Vec<&Notification> {
        self.notifications.iter().collect()
    }

    pub fn list_unread(&self) -> Vec<&Notification> {
        self.notifications.iter().filter(|n| !n.read).collect()
    }

    pub fn unread_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
    }

    pub fn mark_all_read(&mut self) {
        for n in &mut self.notifications {
            n.read = true;
        }
    }

    pub fn clear(&mut self) {
        self.notifications.clear();
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let len = self.notifications.len();
        self.notifications.retain(|n| n.id != id);
        self.notifications.len() < len
    }

    pub fn subscribe(&mut self) -> Arc<RwLock<tokio::sync::mpsc::Sender<Notification>>> {
        let (tx, _rx) = tokio::sync::mpsc::channel(100);
        let tx = Arc::new(RwLock::new(tx));
        self.listeners.push(tx.clone());
        tx
    }

    fn broadcast(&self, notification: Notification) {
        for listener in &self.listeners {
            let notification = notification.clone();
            let listener = listener.clone();
            tokio::spawn(async move {
                if let Ok(tx) = listener.try_read() {
                    tx.send(notification).await.ok();
                }
            });
        }
    }
}

impl Default for NotificationManager {
    fn default() -> Self {
        Self::new(50)
    }
}

fn generate_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("notif_{}_{}", duration.as_nanos(), rand_u32())
}

fn rand_u32() -> u32 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    RandomState::new().build_hasher().finish() as u32
}

pub struct StatusBar {
    pub left_items: Vec<StatusItem>,
    pub right_items: Vec<StatusItem>,
    pub center_items: Vec<StatusItem>,
}

#[derive(Debug, Clone)]
pub struct StatusItem {
    pub text: String,
    pub style: StatusStyle,
}

#[derive(Debug, Clone)]
pub enum StatusStyle {
    Normal,
    Info,
    Success,
    Warning,
    Error,
    Highlight,
}

impl StatusBar {
    pub fn new() -> Self {
        Self {
            left_items: Vec::new(),
            right_items: Vec::new(),
            center_items: Vec::new(),
        }
    }

    pub fn add_left(&mut self, text: impl Into<String>, style: StatusStyle) -> &mut Self {
        self.left_items.push(StatusItem {
            text: text.into(),
            style,
        });
        self
    }

    pub fn add_right(&mut self, text: impl Into<String>, style: StatusStyle) -> &mut Self {
        self.right_items.push(StatusItem {
            text: text.into(),
            style,
        });
        self
    }

    pub fn add_center(&mut self, text: impl Into<String>, style: StatusStyle) -> &mut Self {
        self.center_items.push(StatusItem {
            text: text.into(),
            style,
        });
        self
    }

    pub fn clear(&mut self) {
        self.left_items.clear();
        self.right_items.clear();
        self.center_items.clear();
    }

    pub fn render_left(&self) -> String {
        self.left_items
            .iter()
            .map(|item| format!(" {} ", item.text))
            .collect::<Vec<_>>()
            .join("")
    }

    pub fn render_right(&self) -> String {
        self.right_items
            .iter()
            .map(|item| format!(" {} ", item.text))
            .collect::<Vec<_>>()
            .join("")
    }

    pub fn render_center(&self) -> String {
        self.center_items
            .iter()
            .map(|item| format!(" {} ", item.text))
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusItem {
    pub fn normal(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Normal,
        }
    }

    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Info,
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Success,
        }
    }

    pub fn warning(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Warning,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Error,
        }
    }

    pub fn highlight(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: StatusStyle::Highlight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notification_new() {
        let notif = Notification::new("Title", "Message", NotificationLevel::Info);
        assert_eq!(notif.title, "Title");
        assert_eq!(notif.message, "Message");
        assert_eq!(notif.level, NotificationLevel::Info);
        assert!(!notif.read);
        assert!(notif.auto_dismiss);
    }

    #[test]
    fn test_notification_levels() {
        let info = Notification::info("title", "msg");
        assert_eq!(info.level, NotificationLevel::Info);
        assert!(info.auto_dismiss);

        let success = Notification::success("title", "msg");
        assert_eq!(success.level, NotificationLevel::Success);
        assert!(!success.auto_dismiss);

        let warning = Notification::warning("title", "msg");
        assert_eq!(warning.level, NotificationLevel::Warning);

        let error = Notification::error("title", "msg");
        assert_eq!(error.level, NotificationLevel::Error);
    }

    #[test]
    fn test_notification_mark_read() {
        let mut notif = Notification::info("test", "test");
        assert!(!notif.read);
        notif.mark_read();
        assert!(notif.read);
    }

    #[test]
    fn test_notification_manager_new() {
        let manager = NotificationManager::new(10);
        assert!(manager.list().is_empty());
        assert_eq!(manager.unread_count(), 0);
    }

    #[test]
    fn test_notification_manager_push() {
        let mut manager = NotificationManager::new(10);
        manager.push(Notification::info("Test", "Message"));
        assert_eq!(manager.list().len(), 1);
        assert_eq!(manager.unread_count(), 1);
    }

    #[test]
    fn test_notification_manager_max() {
        let mut manager = NotificationManager::new(3);
        for i in 0..5 {
            manager.push(Notification::info(format!("Notif {}", i), "msg"));
        }
        assert_eq!(manager.list().len(), 3);
    }

    #[test]
    fn test_notification_manager_clear() {
        let mut manager = NotificationManager::new(10);
        manager.push(Notification::info("Test", "msg"));
        manager.clear();
        assert!(manager.list().is_empty());
    }

    #[test]
    fn test_notification_manager_dismiss() {
        let mut manager = NotificationManager::new(10);
        let notif = Notification::info("Test", "msg");
        let id = notif.id.clone();
        manager.push(notif);
        assert!(manager.dismiss(&id));
        assert!(manager.list().is_empty());
    }

    #[test]
    fn test_status_bar() {
        let mut bar = StatusBar::new();
        bar.add_left("left", StatusStyle::Normal)
            .add_center("center", StatusStyle::Info)
            .add_right("right", StatusStyle::Success);

        assert_eq!(bar.left_items.len(), 1);
        assert_eq!(bar.center_items.len(), 1);
        assert_eq!(bar.right_items.len(), 1);
    }

    #[test]
    fn test_status_item_helpers() {
        let normal = StatusItem::normal("text");
        assert!(matches!(normal.style, StatusStyle::Normal));

        let info = StatusItem::info("text");
        assert!(matches!(info.style, StatusStyle::Info));

        let error = StatusItem::error("text");
        assert!(matches!(error.style, StatusStyle::Error));
    }
}
