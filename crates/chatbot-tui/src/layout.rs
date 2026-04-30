use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Main,
    Sidebar,
    StatusBar,
    Input,
    CommandPalette,
    DiffViewer,
}

impl Default for LayoutManager {
    fn default() -> Self {
        Self::new()
    }
}

pub struct LayoutManager {
    pub sidebar_visible: bool,
    pub sidebar_width: u16,
    pub command_palette_visible: bool,
    pub active_panel: Panel,
}

impl LayoutManager {
    pub fn new() -> Self {
        Self {
            sidebar_visible: true,
            sidebar_width: 30,
            command_palette_visible: false,
            active_panel: Panel::Main,
        }
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_visible = !self.sidebar_visible;
    }

    pub fn show_command_palette(&mut self) {
        self.command_palette_visible = true;
        self.active_panel = Panel::CommandPalette;
    }

    pub fn hide_command_palette(&mut self) {
        self.command_palette_visible = false;
        self.active_panel = Panel::Main;
    }

    pub fn set_active_panel(&mut self, panel: Panel) {
        self.active_panel = panel;
    }

    pub fn get_main_area(&self, area: Rect) -> Rect {
        if self.sidebar_visible {
            let sidebar_width = std::cmp::min(self.sidebar_width, area.width / 3);
            let (_sidebar, main) = split_horizontal(area, sidebar_width);
            main
        } else {
            area
        }
    }

    pub fn get_sidebar_area(&self, area: Rect) -> Option<Rect> {
        if self.sidebar_visible {
            let sidebar_width = std::cmp::min(self.sidebar_width, area.width / 3);
            let (sidebar, _main) = split_horizontal(area, sidebar_width);
            Some(sidebar)
        } else {
            None
        }
    }

    pub fn get_input_area(&self, area: Rect) -> Rect {
        let height = std::cmp::min(5, area.height / 4);
        let (input, _bottom) = split_vertical(area, area.height - height);
        input
    }

    pub fn get_status_bar_area(&self, area: Rect) -> Rect {
        let height = 1u16;
        let (_top, status) = split_vertical(area, area.height - height);
        Rect::new(status.x, status.y, status.width, height)
    }

    pub fn get_command_palette_area(&self, area: Rect) -> Option<Rect> {
        if self.command_palette_visible {
            let width = std::cmp::min(60, area.width - 4);
            let height = std::cmp::min(10, area.height - 4);
            let x = (area.width - width) / 2;
            let y = (area.height - height) / 2;
            Some(Rect::new(x, y, width, height))
        } else {
            None
        }
    }

    pub fn render_layout(
        &self,
        frame: &mut Frame,
        area: Rect,
        content: &dyn Fn(Rect, &mut Frame),
        sidebar_content: Option<&dyn Fn(Rect, &mut Frame)>,
    ) {
        let input_area = self.get_input_area(area);
        let status_area = self.get_status_bar_area(area);
        let main_area = self.get_main_area(area);

        if let Some(sidebar_area) = self.get_sidebar_area(area) {
            if let Some(scb) = sidebar_content {
                scb(sidebar_area, frame);
            }
        }

        content(main_area, frame);

        self.render_input_panel(frame, input_area);
        self.render_status_bar(frame, status_area);

        if let Some(palette_area) = self.get_command_palette_area(area) {
            self.render_command_palette(frame, palette_area);
        }
    }

    fn render_input_panel(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .title(" Input ")
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::DarkGray));
        frame.render_widget(block, area);

        let input_text = Paragraph::new("Type a command or message...");
        frame.render_widget(input_text, area);
    }

    fn render_status_bar(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::TOP)
            .style(Style::default().bg(Color::Blue).fg(Color::White));
        frame.render_widget(block, area);

        let status_text = Line::from(vec![
            Span::raw("chatbot-cli | "),
            Span::raw("profile: default | "),
            Span::raw("tools: 8/12 | "),
            Span::raw("session: main"),
        ]);
        let paragraph =
            Paragraph::new(status_text).style(Style::default().bg(Color::Blue).fg(Color::White));
        frame.render_widget(paragraph, area);
    }

    fn render_command_palette(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .title(" Command Palette ")
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::Black).fg(Color::White));
        frame.render_widget(block, area);

        let commands = vec![
            Line::from(vec![Span::raw(":help - Show help")]),
            Line::from(vec![Span::raw(":skills - Manage skills")]),
            Line::from(vec![Span::raw(":mcp - MCP server management")]),
            Line::from(vec![Span::raw(":session - Switch session")]),
            Line::from(vec![Span::raw(":config - Edit configuration")]),
        ];
        let paragraph =
            Paragraph::new(commands).style(Style::default().bg(Color::Black).fg(Color::Gray));
        frame.render_widget(paragraph, area);
    }
}

fn split_horizontal(area: Rect, width: u16) -> (Rect, Rect) {
    let width = std::cmp::min(width, area.width);
    let left = Rect::new(area.x, area.y, width, area.height);
    let right = Rect::new(area.x + width, area.y, area.width - width, area.height);
    (left, right)
}

fn split_vertical(area: Rect, height: u16) -> (Rect, Rect) {
    let height = std::cmp::min(height, area.height);
    let top = Rect::new(area.x, area.y, area.width, height);
    let bottom = Rect::new(area.x, area.y + height, area.width, area.height - height);
    (top, bottom)
}

/// Diff viewer panel for showing changes with approval UI (Task 175)
#[derive(Debug, Clone)]
pub struct DiffViewer {
    pub files: Vec<DiffFile>,
    pub current_file_index: usize,
    pub approval_state: ApprovalState,
}

#[derive(Debug, Clone)]
pub struct DiffFile {
    pub path: String,
    pub old_content: String,
    pub new_content: String,
    pub hunks: Vec<DiffHunk>,
    pub binary: bool,
    pub renamed: bool,
}

#[derive(Debug, Clone)]
pub struct DiffHunk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub changes: Vec<DiffChange>,
}

#[derive(Debug, Clone)]
pub enum DiffChange {
    Context(String),
    Addition(String),
    Deletion(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalState {
    Pending,
    Approved,
    Denied,
    Rollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskClass {
    Safe,
    Low,
    Medium,
    High,
    Critical,
}

impl DiffViewer {
    pub fn new(files: Vec<DiffFile>) -> Self {
        Self {
            files,
            current_file_index: 0,
            approval_state: ApprovalState::Pending,
        }
    }

    pub fn current_file(&self) -> Option<&DiffFile> {
        self.files.get(self.current_file_index)
    }

    pub fn next_file(&mut self) {
        if self.current_file_index < self.files.len().saturating_sub(1) {
            self.current_file_index += 1;
        }
    }

    pub fn prev_file(&mut self) {
        if self.current_file_index > 0 {
            self.current_file_index -= 1;
        }
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn current_index(&self) -> usize {
        self.current_file_index
    }

    /// Determine overall risk class from diff content
    pub fn compute_risk_class(&self) -> RiskClass {
        let mut highest_risk = RiskClass::Safe;
        for file in &self.files {
            if file.binary {
                continue;
            }
            for hunk in &file.hunks {
                for change in &hunk.changes {
                    let change_risk = match change {
                        DiffChange::Deletion(d) if d.contains("rm -rf") => RiskClass::Critical,
                        DiffChange::Deletion(d) if d.contains("sudo") => RiskClass::High,
                        DiffChange::Addition(a) if a.contains("chmod 777") => RiskClass::High,
                        DiffChange::Addition(a) if a.contains("eval(") => RiskClass::High,
                        DiffChange::Addition(a) if a.contains("exec(") => RiskClass::High,
                        _ => RiskClass::Safe,
                    };
                    if change_risk as u8 > highest_risk as u8 {
                        highest_risk = change_risk;
                    }
                }
            }
        }
        highest_risk
    }

    pub fn approve(&mut self) {
        self.approval_state = ApprovalState::Approved;
    }

    pub fn deny(&mut self) {
        self.approval_state = ApprovalState::Denied;
    }

    pub fn request_rollback(&mut self) {
        self.approval_state = ApprovalState::Rollback;
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        // Render header with file info and risk class
        self.render_header(frame, area);

        // Render diff content
        self.render_diff_content(frame, area);

        // Render approval buttons at bottom
        self.render_approval_bar(frame, area);
    }

    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let header_height = 3u16;
        let header_area = Rect::new(area.x, area.y, area.width, header_height);

        let risk_class = self.compute_risk_class();
        let risk_color = match risk_class {
            RiskClass::Safe => Color::Green,
            RiskClass::Low => Color::Cyan,
            RiskClass::Medium => Color::Yellow,
            RiskClass::High => Color::Magenta,
            RiskClass::Critical => Color::Red,
        };

        let risk_text = format!("{:?}", risk_class);
        let file_info = if let Some(file) = self.current_file() {
            format!(
                "{} ({}/{})",
                file.path,
                self.current_file_index + 1,
                self.file_count()
            )
        } else {
            "No files".to_string()
        };

        let header_block = Block::default()
            .title(format!(" Diff Viewer | Risk: {} ", risk_text))
            .title_style(Style::default().fg(risk_color))
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::Reset));

        frame.render_widget(header_block, area);

        // File path text
        let path_text = Line::from(vec![Span::raw(file_info)]);
        let path_para = Paragraph::new(path_text);
        frame.render_widget(path_para, header_area);
    }

    fn render_diff_content(&self, frame: &mut Frame, area: Rect) {
        let content_area = Rect::new(area.x + 1, area.y + 4, area.width - 2, area.height - 8);

        if let Some(file) = self.current_file() {
            if file.binary {
                let binary_text = Paragraph::new("Binary file - cannot display diff");
                frame.render_widget(binary_text, content_area);
                return;
            }

            let mut lines = Vec::new();
            for hunk in &file.hunks {
                // Add hunk header
                lines.push(Line::from(vec![Span::styled(
                    format!(
                        "@@ -{},{} +{},{} @@",
                        hunk.old_start, hunk.old_lines, hunk.new_start, hunk.new_lines
                    ),
                    Style::default().fg(Color::Cyan),
                )]));

                for change in &hunk.changes {
                    let (text, style) = match change {
                        DiffChange::Context(c) => (c.clone(), Style::default().fg(Color::White)),
                        DiffChange::Addition(a) => (
                            format!("+{}", a),
                            Style::default().fg(Color::Green).bg(Color::DarkGray),
                        ),
                        DiffChange::Deletion(d) => (
                            format!("-{}", d),
                            Style::default().fg(Color::Red).bg(Color::DarkGray),
                        ),
                    };
                    lines.push(Line::from(vec![Span::styled(text, style)]));
                }
            }

            let diff_text = Text::from(lines);
            let diff_para = Paragraph::new(diff_text).scroll((0, 0));
            frame.render_widget(diff_para, content_area);
        }
    }

    fn render_approval_bar(&self, frame: &mut Frame, area: Rect) {
        let bar_height = 3u16;
        let bar_area = Rect::new(
            area.x,
            area.y + area.height - bar_height,
            area.width,
            bar_height,
        );

        let approval_text = match self.approval_state {
            ApprovalState::Pending => "[ ] Approve  [ ] Deny  [ ] Rollback",
            ApprovalState::Approved => "[x] Approved",
            ApprovalState::Denied => "[x] Denied",
            ApprovalState::Rollback => "[x] Rollback Requested",
        };

        let approval_block = Block::default()
            .title(" Approval ")
            .borders(Borders::ALL)
            .style(Style::default().bg(Color::DarkGray));

        frame.render_widget(approval_block, bar_area);

        let approval_para = Paragraph::new(approval_text);
        frame.render_widget(approval_para, bar_area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_manager_new() {
        let layout = LayoutManager::new();
        assert!(layout.sidebar_visible);
        assert!(!layout.command_palette_visible);
        assert_eq!(layout.active_panel, Panel::Main);
        assert_eq!(layout.sidebar_width, 30);
    }

    #[test]
    fn test_toggle_sidebar() {
        let mut layout = LayoutManager::new();
        assert!(layout.sidebar_visible);
        layout.toggle_sidebar();
        assert!(!layout.sidebar_visible);
        layout.toggle_sidebar();
        assert!(layout.sidebar_visible);
    }

    #[test]
    fn test_show_hide_command_palette() {
        let mut layout = LayoutManager::new();
        assert!(!layout.command_palette_visible);
        layout.show_command_palette();
        assert!(layout.command_palette_visible);
        layout.hide_command_palette();
        assert!(!layout.command_palette_visible);
    }

    #[test]
    fn test_panel_eq() {
        assert_eq!(Panel::Main, Panel::Main);
        assert_eq!(Panel::Sidebar, Panel::Sidebar);
        assert_ne!(Panel::Main, Panel::Sidebar);
    }
}
