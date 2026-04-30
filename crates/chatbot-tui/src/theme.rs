use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub is_dark: bool,
    pub colors: ThemeColors,
    pub typography: ThemeTypography,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeColors {
    pub fg: String,
    pub bg: String,
    pub bg_alt: String,
    pub border: String,
    pub text: String,
    pub text_dim: String,
    pub primary: String,
    pub secondary: String,
    pub accent: String,
    pub success: String,
    pub warning: String,
    pub error: String,
    pub info: String,
    pub highlight: String,
    pub selection: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeTypography {
    pub font_family: String,
    pub font_size: u16,
    pub line_height: f32,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            name: "dark".to_string(),
            is_dark: true,
            colors: ThemeColors {
                fg: "#FFFFFF".to_string(),
                bg: "#000000".to_string(),
                bg_alt: "#0D0D0D".to_string(),
                border: "#262626".to_string(),
                text: "#FFFFFF".to_string(),
                text_dim: "#8A8A8A".to_string(),
                primary: "#1E90FF".to_string(),
                secondary: "#1A1A2E".to_string(),
                accent: "#00D4AA".to_string(),
                success: "#4ADE80".to_string(),
                warning: "#FACC15".to_string(),
                error: "#F87171".to_string(),
                info: "#38BDF8".to_string(),
                highlight: "#1E90FF".to_string(),
                selection: "#1E90FF".to_string(),
            },
            typography: ThemeTypography {
                font_family: "Monaco, Consolas, monospace".to_string(),
                font_size: 14,
                line_height: 1.4,
            },
        }
    }

    pub fn light() -> Self {
        Self {
            name: "light".to_string(),
            is_dark: false,
            colors: ThemeColors {
                fg: "#000000".to_string(),
                bg: "#FFFFFF".to_string(),
                bg_alt: "#F5F5F5".to_string(),
                border: "#E5E5E5".to_string(),
                text: "#000000".to_string(),
                text_dim: "#6B6B6B".to_string(),
                primary: "#0066CC".to_string(),
                secondary: "#1A1A2E".to_string(),
                accent: "#0066CC".to_string(),
                success: "#22C55E".to_string(),
                warning: "#EAB308".to_string(),
                error: "#EF4444".to_string(),
                info: "#0EA5E9".to_string(),
                highlight: "#0066CC".to_string(),
                selection: "#0066CC".to_string(),
            },
            typography: ThemeTypography {
                font_family: "Monaco, Consolas, monospace".to_string(),
                font_size: 14,
                line_height: 1.4,
            },
        }
    }

    pub fn to_ratatui_color(&self, name: &str) -> ratatui::style::Color {
        let hex = match name {
            "fg" => &self.colors.fg,
            "bg" => &self.colors.bg,
            "bg_alt" => &self.colors.bg_alt,
            "border" => &self.colors.border,
            "text" => &self.colors.text,
            "text_dim" => &self.colors.text_dim,
            "primary" => &self.colors.primary,
            "secondary" => &self.colors.secondary,
            "accent" => &self.colors.accent,
            "success" => &self.colors.success,
            "warning" => &self.colors.warning,
            "error" => &self.colors.error,
            "info" => &self.colors.info,
            "highlight" => &self.colors.highlight,
            "selection" => &self.colors.selection,
            _ => &self.colors.text,
        };
        parse_hex_color(hex)
    }
}

fn parse_hex_color(hex: &str) -> ratatui::style::Color {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return ratatui::style::Color::Rgb(r, g, b);
        }
    }
    if hex.len() == 1 {
        if let Ok(idx) = hex.parse::<u8>() {
            return ratatui::style::Color::Indexed(idx);
        }
    }
    ratatui::style::Color::White
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum StyleType {
    Normal,
    Dim,
    Primary,
    Success,
    Warning,
    Error,
    Info,
    Border,
    Selection,
    Highlight,
}

pub struct ThemeManager {
    themes: Vec<Theme>,
    active_theme: Theme,
    font_scale: f32,
    ui_scale: f32,
}

impl ThemeManager {
    pub fn new() -> Self {
        Self {
            themes: vec![Theme::dark(), Theme::light()],
            active_theme: Theme::dark(),
            font_scale: 1.0,
            ui_scale: 1.0,
        }
    }

    pub fn set_theme(&mut self, name: &str) -> bool {
        if let Some(theme) = self.themes.iter().find(|t| t.name == name) {
            self.active_theme = theme.clone();
            true
        } else {
            false
        }
    }

    pub fn get_active_theme(&self) -> &Theme {
        &self.active_theme
    }

    pub fn toggle_theme(&mut self) {
        if self.active_theme.is_dark {
            self.set_theme("light");
        } else {
            self.set_theme("dark");
        }
    }

    pub fn set_font_scale(&mut self, scale: f32) {
        self.font_scale = scale.clamp(0.5, 2.0);
    }

    pub fn set_ui_scale(&mut self, scale: f32) {
        self.ui_scale = scale.clamp(0.5, 2.0);
    }

    pub fn get_font_scale(&self) -> f32 {
        self.font_scale
    }

    pub fn get_ui_scale(&self) -> f32 {
        self.ui_scale
    }

    pub fn get_effective_font_size(&self) -> u16 {
        (self.active_theme.typography.font_size as f32 * self.font_scale) as u16
    }

    pub fn list_themes(&self) -> Vec<&str> {
        self.themes.iter().map(|t| t.name.as_str()).collect()
    }
}

impl Default for ThemeManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_dark() {
        let theme = Theme::dark();
        assert!(theme.is_dark);
        assert_eq!(theme.name, "dark");
        assert_eq!(theme.colors.primary, "#1E90FF");
    }

    #[test]
    fn test_theme_light() {
        let theme = Theme::light();
        assert!(!theme.is_dark);
        assert_eq!(theme.name, "light");
    }

    #[test]
    fn test_theme_serialization() {
        let theme = Theme::dark();
        let json = serde_json::to_string(&theme).unwrap();
        let parsed: Theme = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.name, theme.name);
        assert_eq!(parsed.colors.primary, theme.colors.primary);
    }

    #[test]
    fn test_parse_hex_color() {
        let color = parse_hex_color("#FF5500");
        assert!(matches!(color, ratatui::style::Color::Rgb(255, 85, 0)));
    }

    #[test]
    fn test_parse_hex_color_indexed() {
        // Test that indexed colors work with just a number
        let color = parse_hex_color("#0");
        assert!(matches!(color, ratatui::style::Color::Indexed(0)));
    }

    #[test]
    fn test_theme_manager_new() {
        let manager = ThemeManager::new();
        assert_eq!(manager.list_themes(), vec!["dark", "light"]);
    }

    #[test]
    fn test_theme_manager_set_theme() {
        let mut manager = ThemeManager::new();
        assert!(manager.set_theme("light"));
        assert!(!manager.get_active_theme().is_dark);
        assert!(!manager.set_theme("nonexistent"));
    }

    #[test]
    fn test_theme_manager_toggle() {
        let mut manager = ThemeManager::new();
        let initial = manager.get_active_theme().is_dark;
        manager.toggle_theme();
        assert_ne!(manager.get_active_theme().is_dark, initial);
    }

    #[test]
    fn test_font_scale() {
        let mut manager = ThemeManager::new();
        manager.set_font_scale(1.5);
        assert_eq!(manager.get_font_scale(), 1.5);
        assert_eq!(manager.get_effective_font_size(), 21);
    }

    #[test]
    fn test_ui_scale() {
        let mut manager = ThemeManager::new();
        manager.set_ui_scale(0.8);
        assert_eq!(manager.get_ui_scale(), 0.8);
    }
}
