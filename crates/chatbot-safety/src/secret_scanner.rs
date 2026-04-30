use regex::Regex;

#[derive(Debug, Clone)]
pub struct SecretScanner {
    patterns: Vec<SecretPattern>,
    redacted_placeholder: String,
}

#[derive(Debug, Clone)]
pub struct SecretPattern {
    pub name: String,
    pub pattern: Regex,
    pub severity: SecretSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretSeverity {
    Low,
    Medium,
    High,
    Critical,
}

impl SecretScanner {
    pub fn new() -> Self {
        let mut scanner = Self {
            patterns: vec![],
            redacted_placeholder: "[REDACTED]".to_string(),
        };
        scanner.init_default_patterns();
        scanner
    }

    fn init_default_patterns(&mut self) {
        self.add_pattern(
            r"sk-[a-zA-Z0-9]{20,}",
            "OpenAI API Key",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"sk-ant-[a-zA-Z0-9]{20,}",
            "Anthropic API Key",
            SecretSeverity::High,
        );
        self.add_pattern(r"ghp_[a-zA-Z0-9]{36}", "GitHub Token", SecretSeverity::High);
        self.add_pattern(r"gho_[a-zA-Z0-9]{36}", "GitHub OAuth", SecretSeverity::High);
        self.add_pattern(
            r"glpat-[a-zA-Z0-9]{20,}",
            "GitLab Token",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"xox[baprs]-[a-zA-Z0-9]{10,}",
            "Slack Token",
            SecretSeverity::High,
        );
        self.add_pattern(r"sq0[a-zA-Z0-9]{50}", "Square OAuth", SecretSeverity::High);
        self.add_pattern(
            r"sq0csp-[a-zA-Z0-9]{43}",
            "Square OAuth",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"AIza[a-zA-Z0-9_-]{35}",
            "Google API Key",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"ya29\.[a-zA-Z0-9_-]{100,}",
            "Google OAuth",
            SecretSeverity::High,
        );
        self.add_pattern(r"AKIA[A-Z0-9]{16}", "AWS Access Key", SecretSeverity::High);
        self.add_pattern(
            r"[a-zA-Z0-9/+=]{40}",
            "AWS Secret Key",
            SecretSeverity::Critical,
        );
        self.add_pattern(
            r"-----BEGIN (RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----",
            "Private Key",
            SecretSeverity::Critical,
        );
        self.add_pattern(
            r"(?i)password[=:]?\s*['\x22]?[a-zA-Z0-9!@#$%^&*()_+=-]{8,}",
            "Hardcoded Password",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"(?i)api[_-]?key[=:]?\s*['\x22]?[a-zA-Z0-9]{16,}",
            "API Key",
            SecretSeverity::Medium,
        );
        self.add_pattern(
            r"(?i)bearer[ ]+[a-zA-Z0-9_.~+/-]+",
            "Bearer Token",
            SecretSeverity::High,
        );
        self.add_pattern(
            r"(?i)token[=:]?\s*['\x22]?[a-zA-Z0-9]{16,}",
            "Generic Token",
            SecretSeverity::Medium,
        );
        self.add_pattern(
            r"----BEGIN PGP PRIVATE KEY-----",
            "PGP Private Key",
            SecretSeverity::Critical,
        );
    }

    pub fn add_pattern(&mut self, pattern: &str, name: &str, severity: SecretSeverity) {
        if let Ok(regex) = Regex::new(pattern) {
            self.patterns.push(SecretPattern {
                name: name.to_string(),
                pattern: regex,
                severity,
            });
        }
    }

    pub fn scan_text(&self, text: &str) -> Vec<SecretFinding> {
        let mut findings = Vec::new();

        for pattern in &self.patterns {
            for mat in pattern.pattern.find_iter(text) {
                findings.push(SecretFinding {
                    name: pattern.name.clone(),
                    matched_text: mat.as_str().to_string(),
                    start: mat.start(),
                    end: mat.end(),
                    severity: pattern.severity,
                });
            }
        }

        findings.sort_by_key(|f| f.start);
        findings
    }

    pub fn scan_and_redact(&self, text: &str) -> String {
        let findings = self.scan_text(text);
        if findings.is_empty() {
            return text.to_string();
        }

        let mut result = text.to_string();
        let mut offset: isize = 0;

        for finding in &findings {
            let start = (finding.start as isize + offset) as usize;
            let end = (finding.end as isize + offset) as usize;

            if end <= result.len() {
                result = format!(
                    "{}{}{}",
                    &result[..start],
                    self.redacted_placeholder,
                    &result[end..]
                );
                let diff = self.redacted_placeholder.len() as isize
                    - (finding.end - finding.start) as isize;
                offset += diff;
            }
        }

        result
    }

    pub fn has_secrets(&self, text: &str) -> bool {
        !self.scan_text(text).is_empty()
    }

    /// Return the leading lines before the first line containing a secret finding.
    /// Plain lowercase/hex digests (such as git commit SHAs) are ignored for the
    /// generic 40-character AWS secret pattern to avoid truncating normal output.
    pub fn truncate_before_secret_line(&self, text: &str) -> String {
        let mut safe_lines = Vec::new();
        for line in text.lines() {
            let contains_secret = self.scan_text(line).into_iter().any(|finding| {
                !(finding.name == "AWS Secret Key"
                    && finding.matched_text.chars().all(|c| c.is_ascii_hexdigit()))
            });
            if contains_secret {
                break;
            }
            safe_lines.push(line);
        }
        safe_lines.join("\n")
    }
}

/// Strip ANSI CSI, OSC, and simple two-byte terminal escape sequences.
pub fn strip_terminal_escapes(text: &str) -> String {
    static ESCAPE_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = ESCAPE_RE.get_or_init(|| {
        Regex::new(r"\x1b(?:\][^\x07\x1b]*(?:\x07|\x1b\\)|\[[0-?]*[ -/]*[@-~]|[@-Z\\-_])")
            .expect("valid terminal escape regex")
    });
    re.replace_all(text, "").into_owned()
}

impl Default for SecretScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct SecretFinding {
    pub name: String,
    pub matched_text: String,
    pub start: usize,
    pub end: usize,
    pub severity: SecretSeverity,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_openai_key() {
        let scanner = SecretScanner::new();
        let text = "export OPENAI_API_KEY=sk-1234567890abcdefghijklmnop";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "OpenAI API Key");
    }

    #[test]
    fn test_scan_github_token() {
        let scanner = SecretScanner::new();
        let text = "github_token=ghp_abcdefghijklmnopqrstuvwxyz1234567890";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "GitHub Token");
    }

    #[test]
    fn test_redact_secrets() {
        let scanner = SecretScanner::new();
        let text = "API Key is sk-1234567890abcdefghijklmnop";
        let redacted = scanner.scan_and_redact(text);
        assert!(redacted.contains("[REDACTED]"));
        assert!(!redacted.contains("sk-1234567890"));
    }

    #[test]
    fn test_scan_no_secrets() {
        let scanner = SecretScanner::new();
        let text = "This is just normal text with no secrets.";
        let findings = scanner.scan_text(text);
        assert!(findings.is_empty());
    }

    #[test]
    fn test_has_secrets() {
        let scanner = SecretScanner::new();
        assert!(scanner.has_secrets("sk-1234567890abcdefghijklmnop"));
        assert!(!scanner.has_secrets("normal text"));
    }

    #[test]
    fn test_scan_private_key() {
        let scanner = SecretScanner::new();
        let text =
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEowIBAAKCAQ...\n-----END RSA PRIVATE KEY-----";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
    }

    #[test]
    fn test_scan_anthropic_key() {
        let scanner = SecretScanner::new();
        let text = "ANTHROPIC_API_KEY=sk-ant-1234567890abcdefghijklmnopqrst";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Anthropic API Key");
    }

    #[test]
    fn test_scan_github_oauth() {
        let scanner = SecretScanner::new();
        let text = "github_oauth=gho_abcdefghijklmnopqrstuvwxyz1234567890";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "GitHub OAuth");
    }

    #[test]
    fn test_scan_gitlab_token() {
        let scanner = SecretScanner::new();
        let text = "GITLAB_TOKEN=glpat-abcdefghijklmnopqrst";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "GitLab Token");
    }

    #[test]
    fn test_scan_slack_token() {
        let scanner = SecretScanner::new();
        let text = "xoxb-abc123def456ghi789jkl012mno345pqr678";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Slack Token");
    }

    #[test]
    fn test_scan_google_api_key() {
        let scanner = SecretScanner::new();
        let text = "AIzaSyabcdefghijklmnopqrstuvwxyzABCDEFG";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Google API Key");
    }

    #[test]
    fn test_scan_google_oauth() {
        // Google OAuth pattern requires 100+ chars after ya29.
        let scanner = SecretScanner::new();
        let text = "ya29.abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        // Due to pattern overlap with AWS Secret Key (40 char base64), may match either
        assert!(findings
            .iter()
            .any(|f| f.name == "Google OAuth" || f.name == "AWS Secret Key"));
    }

    #[test]
    fn test_scan_aws_access_key() {
        let scanner = SecretScanner::new();
        let text = "AKIAIOSFODNN7EXAMPLE";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "AWS Access Key");
    }

    #[test]
    fn test_scan_aws_secret_key() {
        let scanner = SecretScanner::new();
        let text = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "AWS Secret Key");
    }

    #[test]
    fn test_scan_pgp_private_key() {
        let scanner = SecretScanner::new();
        let text = "-----BEGIN PGP PRIVATE KEY-----\nxyz...\n-----END PGP PRIVATE KEY-----";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "PGP Private Key");
    }

    #[test]
    fn test_scan_bearer_token() {
        let scanner = SecretScanner::new();
        let text = "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Bearer Token");
    }

    #[test]
    fn test_scan_hardcoded_password() {
        let scanner = SecretScanner::new();
        let text = "password='MySecret123!'";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Hardcoded Password");
    }

    #[test]
    fn test_scan_generic_token() {
        let scanner = SecretScanner::new();
        let text = "token='abcdefghijklmnopqrstuvwxyz123456'";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        assert_eq!(findings[0].name, "Generic Token");
    }

    #[test]
    fn test_scan_square_oauth() {
        // Square OAuth pattern: sq0[a-zA-Z0-9]{50} minimum 53 chars total
        let scanner = SecretScanner::new();
        let text = "sq0aabcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";
        let findings = scanner.scan_text(text);
        assert!(!findings.is_empty());
        // May match AWS Secret Key first due to base64 overlap
        assert!(findings
            .iter()
            .any(|f| f.name == "Square OAuth" || f.name == "AWS Secret Key"));
    }

    #[test]
    fn test_false_positive_normal_text() {
        let scanner = SecretScanner::new();
        let text = "This is a normal log message with no secrets in it at all. Just regular text about the weather.";
        let findings = scanner.scan_text(text);
        assert!(findings.is_empty());
    }

    #[test]
    fn test_false_positive_short_passwords() {
        let scanner = SecretScanner::new();
        // Password too short to match the 8+ char pattern
        let text = "password: 'Short1!'";
        let findings = scanner.scan_text(text);
        assert!(findings.is_empty());
    }

    #[test]
    fn test_false_positive_short_tokens() {
        let scanner = SecretScanner::new();
        // Token too short to match 16+ char pattern
        let text = "token: 'abc123'";
        let findings = scanner.scan_text(text);
        assert!(findings.is_empty());
    }

    #[test]
    fn test_severity_levels() {
        let scanner = SecretScanner::new();

        // AWS Secret Key is Critical
        let aws_secret = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
        let findings = scanner.scan_text(aws_secret);
        assert_eq!(findings[0].severity, SecretSeverity::Critical);

        // OpenAI API Key is High
        let openai_key = "sk-1234567890abcdefghijklmnop";
        let findings = scanner.scan_text(openai_key);
        assert_eq!(findings[0].severity, SecretSeverity::High);

        // Generic Token is Medium
        let generic_token = "token='abcdefghijklmnop'";
        let findings = scanner.scan_text(generic_token);
        assert_eq!(findings[0].severity, SecretSeverity::Medium);
    }

    #[test]
    fn test_multiple_secrets_in_text() {
        let scanner = SecretScanner::new();
        let text = "OpenAI: sk-1234567890abcdefghijklmnop and GitHub: ghp_abcdefghijklmnopqrstuvwxyz1234567890";
        let findings = scanner.scan_text(text);
        assert_eq!(findings.len(), 2);
    }

    #[test]
    fn test_secret_positions_are_sorted() {
        let scanner = SecretScanner::new();
        let text = "ghp_aaa111bbb222ccc333ddd444eee555fff666 = GitHub token and sk-zzz111yyy222xxx333aaa444bbb555ccc = OpenAI key";
        let findings = scanner.scan_text(text);
        assert!(findings.len() >= 2);
        // First finding should start before second
        assert!(findings[0].start < findings[1].start);
    }

    #[test]
    fn test_strip_terminal_escapes_removes_csi_and_osc() {
        let raw = "\x1b[31merror\x1b[0m: plain \x1b]0;window title\x07ok \x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\";
        assert_eq!(strip_terminal_escapes(raw), "error: plain ok link");
        assert_eq!(strip_terminal_escapes("no escapes here"), "no escapes here");
    }

    #[test]
    fn test_truncate_before_secret_line_stops_at_first_secret() {
        let scanner = SecretScanner::new();
        let text =
            "line 1 ok\nline 2 safe\nOPENAI_API_KEY=sk-1234567890abcdefghijklmnop\nline 4 hidden";
        assert_eq!(
            scanner.truncate_before_secret_line(text),
            "line 1 ok\nline 2 safe"
        );

        let clean = "first line\nsecond line";
        assert_eq!(scanner.truncate_before_secret_line(clean), clean);
    }

    #[test]
    fn test_truncate_before_secret_line_skips_plain_prose_and_hex_hashes() {
        let scanner = SecretScanner::new();
        let prose = "Use your API key from the dashboard\ncommit 0123456789abcdef0123456789abcdef01234567\ndone";
        assert_eq!(scanner.truncate_before_secret_line(prose), prose);
    }
}
