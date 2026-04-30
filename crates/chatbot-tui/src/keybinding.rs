use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyBinding {
    pub key: String,
    pub modifiers: Vec<Modifier>,
    pub action: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

impl KeyBinding {
    pub fn new(key: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            modifiers: Vec::new(),
            action: action.into(),
            description: String::new(),
        }
    }

    pub fn with_modifiers(mut self, modifiers: Vec<Modifier>) -> Self {
        self.modifiers = modifiers;
        self
    }

    pub fn with_ctrl(mut self) -> Self {
        self.modifiers.push(Modifier::Ctrl);
        self
    }

    pub fn with_alt(mut self) -> Self {
        self.modifiers.push(Modifier::Alt);
        self
    }

    pub fn with_shift(mut self) -> Self {
        self.modifiers.push(Modifier::Shift);
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn matches(&self, key: &str, modifiers: &[Modifier]) -> bool {
        self.key == key && self.modifiers.iter().all(|m| modifiers.contains(m))
    }

    pub fn to_sequence(&self) -> String {
        let mut seq = String::new();
        for m in &self.modifiers {
            match m {
                Modifier::Ctrl => seq.push_str("Ctrl+"),
                Modifier::Alt => seq.push_str("Alt+"),
                Modifier::Shift => seq.push_str("Shift+"),
                Modifier::Meta => seq.push_str("Meta+"),
            }
        }
        seq.push_str(&self.key);
        seq
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keymap {
    bindings: HashMap<String, Vec<KeyBinding>>,
    pub mode: String,
}

impl Keymap {
    pub fn new(mode: impl Into<String>) -> Self {
        Self {
            bindings: HashMap::new(),
            mode: mode.into(),
        }
    }

    pub fn add_binding(&mut self, context: &str, binding: KeyBinding) {
        self.bindings
            .entry(context.to_string())
            .or_default()
            .push(binding);
    }

    pub fn get_bindings(&self, context: &str) -> Vec<&KeyBinding> {
        self.bindings
            .get(context)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    pub fn find_binding(
        &self,
        context: &str,
        key: &str,
        modifiers: &[Modifier],
    ) -> Option<&KeyBinding> {
        self.bindings
            .get(context)
            .and_then(|bindings| bindings.iter().find(|b| b.matches(key, modifiers)))
    }

    pub fn remove_binding(&mut self, context: &str, action: &str) -> bool {
        if let Some(bindings) = self.bindings.get_mut(context) {
            let len = bindings.len();
            bindings.retain(|b| b.action != action);
            bindings.len() < len
        } else {
            false
        }
    }

    pub fn merge(&mut self, other: Keymap) {
        for (context, bindings) in other.bindings {
            for binding in bindings {
                self.add_binding(&context, binding);
            }
        }
    }
}

pub struct KeybindingManager {
    keymaps: HashMap<String, Keymap>,
    current_mode: Arc<RwLock<String>>,
}

impl KeybindingManager {
    pub fn new() -> Self {
        let mut manager = Self {
            keymaps: HashMap::new(),
            current_mode: Arc::new(RwLock::new("normal".to_string())),
        };
        manager.register_defaults();
        manager
    }

    fn register_defaults(&mut self) {
        let mut normal = Keymap::new("normal");

        normal.add_binding(
            "global",
            KeyBinding::new("q", "quit").with_description("Quit the application"),
        );
        normal.add_binding(
            "global",
            KeyBinding::new(":", "command_mode").with_description("Enter command mode"),
        );
        normal.add_binding(
            "global",
            KeyBinding::new("i", "insert_mode").with_description("Enter insert mode"),
        );

        normal.add_binding(
            "navigate",
            KeyBinding::new("j", "down").with_description("Move down"),
        );
        normal.add_binding(
            "navigate",
            KeyBinding::new("k", "up").with_description("Move up"),
        );
        normal.add_binding(
            "navigate",
            KeyBinding::new("h", "left").with_description("Move left"),
        );
        normal.add_binding(
            "navigate",
            KeyBinding::new("l", "right").with_description("Move right"),
        );
        normal.add_binding(
            "navigate",
            KeyBinding::new("g", "goto_top").with_description("Go to top"),
        );
        normal.add_binding(
            "navigate",
            KeyBinding::new("G", "goto_bottom").with_description("Go to bottom"),
        );

        normal.add_binding(
            "session",
            KeyBinding::new("c", "new_session").with_description("Create new session"),
        );
        normal.add_binding(
            "session",
            KeyBinding::new("C", "close_session").with_description("Close current session"),
        );
        normal.add_binding(
            "session",
            KeyBinding::new("s", "switch_session").with_description("Switch session"),
        );

        normal.add_binding(
            "input",
            KeyBinding::new("Tab", "autocomplete").with_description("Autocomplete"),
        );
        normal.add_binding(
            "input",
            KeyBinding::new("Enter", "submit").with_description("Submit input"),
        );
        normal.add_binding(
            "input",
            KeyBinding::new("Esc", "cancel").with_description("Cancel input"),
        );

        self.keymaps.insert("normal".to_string(), normal);

        let mut insert = Keymap::new("insert");
        insert.add_binding(
            "global",
            KeyBinding::new("Esc", "normal_mode").with_description("Return to normal mode"),
        );
        insert.add_binding(
            "input",
            KeyBinding::new("Ctrl+C", "cancel").with_description("Cancel input"),
        );
        insert.add_binding(
            "input",
            KeyBinding::new("Ctrl+W", "delete_word").with_description("Delete word"),
        );
        insert.add_binding(
            "input",
            KeyBinding::new("Ctrl+U", "delete_line").with_description("Delete line"),
        );

        self.keymaps.insert("insert".to_string(), insert);

        let mut command = Keymap::new("command");
        command.add_binding(
            "global",
            KeyBinding::new("Esc", "cancel").with_description("Cancel command"),
        );
        command.add_binding(
            "input",
            KeyBinding::new("Enter", "execute").with_description("Execute command"),
        );
        command.add_binding(
            "input",
            KeyBinding::new("Up", "history_up").with_description("Previous command"),
        );
        command.add_binding(
            "input",
            KeyBinding::new("Down", "history_down").with_description("Next command"),
        );

        self.keymaps.insert("command".to_string(), command);
    }

    pub fn set_mode(&self, mode: &str) {
        if self.keymaps.contains_key(mode) {
            let mut current = self.current_mode.write();
            *current = mode.to_string();
        }
    }

    pub fn get_mode(&self) -> String {
        self.current_mode.read().clone()
    }

    pub fn handle_key(&self, key: &str, modifiers: &[Modifier]) -> Option<String> {
        let mode = self.get_mode();
        if let Some(keymap) = self.keymaps.get(&mode) {
            keymap
                .find_binding("global", key, modifiers)
                .map(|b| b.action.clone())
                .or_else(|| {
                    keymap
                        .find_binding("navigate", key, modifiers)
                        .map(|b| b.action.clone())
                })
                .or_else(|| {
                    keymap
                        .find_binding("input", key, modifiers)
                        .map(|b| b.action.clone())
                })
                .or_else(|| {
                    keymap
                        .find_binding("session", key, modifiers)
                        .map(|b| b.action.clone())
                })
        } else {
            None
        }
    }

    pub fn get_current_keymap(&self) -> Option<&Keymap> {
        let mode = self.get_mode();
        self.keymaps.get(&mode)
    }

    pub fn add_keymap(&mut self, keymap: Keymap) {
        self.keymaps.insert(keymap.mode.clone(), keymap);
    }

    pub fn list_modes(&self) -> Vec<&str> {
        self.keymaps.keys().map(|k| k.as_str()).collect()
    }

    pub fn list_all_bindings(&self) -> Vec<(&str, Vec<&KeyBinding>)> {
        let mode = self.get_mode();
        self.keymaps
            .get(&mode)
            .map(|km| {
                km.bindings
                    .iter()
                    .map(|(ctx, bindings)| (ctx.as_str(), bindings.iter().collect()))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Default for KeybindingManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_binding_new() {
        let binding = KeyBinding::new("q", "quit");
        assert_eq!(binding.key, "q");
        assert_eq!(binding.action, "quit");
        assert!(binding.modifiers.is_empty());
    }

    #[test]
    fn test_key_binding_with_modifiers() {
        let binding = KeyBinding::new("c", "copy").with_ctrl().with_shift();
        assert_eq!(binding.key, "c");
        assert!(binding.modifiers.contains(&Modifier::Ctrl));
        assert!(binding.modifiers.contains(&Modifier::Shift));
    }

    #[test]
    fn test_key_binding_matches() {
        let binding = KeyBinding::new("c", "copy").with_ctrl();
        assert!(binding.matches("c", &[Modifier::Ctrl]));
        assert!(!binding.matches("c", &[]));
        assert!(!binding.matches("d", &[Modifier::Ctrl]));
    }

    #[test]
    fn test_key_binding_to_sequence() {
        let binding = KeyBinding::new("c", "copy").with_ctrl().with_shift();
        assert_eq!(binding.to_sequence(), "Ctrl+Shift+c");
    }

    #[test]
    fn test_keymap_new() {
        let keymap = Keymap::new("test");
        assert_eq!(keymap.mode, "test");
        assert!(keymap.bindings.is_empty());
    }

    #[test]
    fn test_keymap_add_binding() {
        let mut keymap = Keymap::new("test");
        keymap.add_binding("global", KeyBinding::new("q", "quit"));
        assert_eq!(keymap.get_bindings("global").len(), 1);
    }

    #[test]
    fn test_keymap_find_binding() {
        let mut keymap = Keymap::new("test");
        keymap.add_binding("global", KeyBinding::new("j", "down"));
        keymap.add_binding("global", KeyBinding::new("k", "up"));

        let found = keymap.find_binding("global", "j", &[]);
        assert!(found.is_some());
        assert_eq!(found.unwrap().action, "down");

        let not_found = keymap.find_binding("global", "x", &[]);
        assert!(not_found.is_none());
    }

    #[test]
    fn test_keybinding_manager_new() {
        let manager = KeybindingManager::new();
        assert!(!manager.list_modes().is_empty());
    }

    #[test]
    fn test_keybinding_manager_handle_key() {
        let manager = KeybindingManager::new();
        assert_eq!(manager.handle_key("q", &[]), Some("quit".to_string()));
        assert_eq!(manager.handle_key("j", &[]), Some("down".to_string()));
    }

    #[test]
    fn test_keybinding_manager_mode_switch() {
        let manager = KeybindingManager::new();
        assert_eq!(manager.get_mode(), "normal");

        manager.set_mode("insert");
        assert_eq!(manager.get_mode(), "insert");
    }

    #[test]
    fn test_keybinding_manager_default_bindings() {
        let manager = KeybindingManager::new();

        assert_eq!(manager.handle_key("q", &[]), Some("quit".to_string()));
        assert_eq!(
            manager.handle_key(":", &[]),
            Some("command_mode".to_string())
        );

        manager.set_mode("insert");
        assert_eq!(
            manager.handle_key("Esc", &[]),
            Some("normal_mode".to_string())
        );
    }

    #[test]
    fn test_list_all_bindings() {
        let manager = KeybindingManager::new();
        let bindings = manager.list_all_bindings();
        assert!(!bindings.is_empty());
    }
}
