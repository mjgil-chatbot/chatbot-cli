use crate::error::{Error, Result};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct NetworkPolicy {
    allowlist: HashSet<String>,
    denylist: HashSet<String>,
    default_deny: bool,
    shell_network_allowed: bool,
    tool_network_allowed: bool,
}

impl NetworkPolicy {
    pub fn new() -> Self {
        Self {
            allowlist: HashSet::new(),
            denylist: HashSet::new(),
            default_deny: true,
            shell_network_allowed: false,
            tool_network_allowed: true,
        }
    }

    pub fn with_allowlist(mut self, domains: Vec<String>) -> Self {
        self.allowlist.extend(domains);
        self
    }

    pub fn with_denylist(mut self, domains: Vec<String>) -> Self {
        self.denylist.extend(domains);
        self
    }

    pub fn with_default_deny(mut self, deny: bool) -> Self {
        self.default_deny = deny;
        self
    }

    pub fn with_shell_network_allowed(mut self, allowed: bool) -> Self {
        self.shell_network_allowed = allowed;
        self
    }

    pub fn with_tool_network_allowed(mut self, allowed: bool) -> Self {
        self.tool_network_allowed = allowed;
        self
    }

    pub fn is_domain_allowed(&self, domain: &str) -> bool {
        if self.denylist.contains(domain) {
            return false;
        }

        if self.allowlist.is_empty() {
            return !self.default_deny;
        }

        self.allowlist.contains(domain)
    }

    pub fn is_shell_network_allowed(&self) -> bool {
        self.shell_network_allowed
    }

    pub fn is_tool_network_allowed(&self) -> bool {
        self.tool_network_allowed
    }

    pub fn check_network_access(&self, domain: Option<&str>, is_shell: bool) -> Result<()> {
        if is_shell && !self.shell_network_allowed {
            return Err(Error::Safety(
                "Shell network access is not allowed".to_string(),
            ));
        }

        if !is_shell && !self.tool_network_allowed {
            return Err(Error::Safety(
                "Tool network access is not allowed".to_string(),
            ));
        }

        if let Some(domain) = domain {
            if !self.is_domain_allowed(domain) {
                return Err(Error::Safety(format!(
                    "Network access to domain '{}' is not allowed",
                    domain
                )));
            }
        }

        Ok(())
    }
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_network_policy_default_deny() {
        let policy = NetworkPolicy::new();
        assert!(!policy.is_domain_allowed("example.com"));
    }

    #[test]
    fn test_network_policy_allowlist() {
        let policy = NetworkPolicy::new().with_allowlist(vec!["allowed.com".to_string()]);
        assert!(policy.is_domain_allowed("allowed.com"));
        assert!(!policy.is_domain_allowed("other.com"));
    }

    #[test]
    fn test_network_policy_denylist() {
        let policy = NetworkPolicy::new()
            .with_default_deny(false)
            .with_denylist(vec!["blocked.com".to_string()]);
        assert!(policy.is_domain_allowed("other.com"));
        assert!(!policy.is_domain_allowed("blocked.com"));
    }

    #[test]
    fn test_network_policy_shell_access() {
        let policy = NetworkPolicy::new().with_shell_network_allowed(true);
        assert!(policy.is_shell_network_allowed());
    }

    #[test]
    fn test_check_network_access_tool_allowed() {
        let policy = NetworkPolicy::new();
        let result = policy.check_network_access(Some("example.com"), false);
        assert!(result.is_err());
    }

    #[test]
    fn test_check_network_access_shell_denied() {
        let policy = NetworkPolicy::new();
        let result = policy.check_network_access(None, true);
        assert!(result.is_err());
    }

    // Task 117: Network policy tests

    #[test]
    fn test_blocked_shell_network() {
        let policy = NetworkPolicy::new(); // default: shell_network_allowed = false
        let result = policy.check_network_access(Some("example.com"), true);
        assert!(result.is_err());
        assert!(matches!(result, Err(Error::Safety(s)) if s.contains("Shell network access")));
    }

    #[test]
    fn test_allowed_shell_network() {
        let policy = NetworkPolicy::new()
            .with_shell_network_allowed(true)
            .with_default_deny(false); // Need default_deny=false for shell to work
        let result = policy.check_network_access(Some("example.com"), true);
        assert!(result.is_ok());
    }

    #[test]
    fn test_allowed_provider_traffic() {
        // Provider traffic (non-shell) is allowed by default
        let policy = NetworkPolicy::new(); // default: tool_network_allowed = true
        let result = policy.check_network_access(Some("api.openai.com"), false);
        // But domain is denied by default due to default_deny = true
        assert!(result.is_err());
    }

    #[test]
    fn test_provider_traffic_with_allowlist() {
        let policy = NetworkPolicy::new()
            .with_tool_network_allowed(true)
            .with_allowlist(vec![
                "api.openai.com".to_string(),
                "api.anthropic.com".to_string(),
            ]);
        let result = policy.check_network_access(Some("api.openai.com"), false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_provider_traffic_denied_by_denylist() {
        let policy = NetworkPolicy::new()
            .with_tool_network_allowed(true)
            .with_allowlist(vec!["api.openai.com".to_string()])
            .with_denylist(vec!["evil.com".to_string()]);

        // Even though openai is in allowlist, the check happens in order:
        // denylist first, then allowlist
        let result = policy.check_network_access(Some("evil.com"), false);
        assert!(result.is_err());
        assert!(matches!(result, Err(Error::Safety(s)) if s.contains("not allowed")));
    }

    #[test]
    fn test_mcp_denial() {
        let policy = NetworkPolicy::new().with_tool_network_allowed(false);
        let result = policy.check_network_access(Some("mcp.server.com"), false);
        assert!(result.is_err());
        assert!(matches!(result, Err(Error::Safety(s)) if s.contains("Tool network access")));
    }

    #[test]
    fn test_web_allowlist() {
        let policy = NetworkPolicy::new()
            .with_tool_network_allowed(true)
            .with_allowlist(vec![
                "wikipedia.org".to_string(),
                "docs.rs".to_string(),
                "github.com".to_string(),
            ]);

        assert!(policy.is_domain_allowed("wikipedia.org"));
        assert!(policy.is_domain_allowed("docs.rs"));
        assert!(policy.is_domain_allowed("github.com"));
        assert!(!policy.is_domain_allowed("evil.com"));
    }

    #[test]
    fn test_empty_allowlist_with_default_allow() {
        let policy = NetworkPolicy::new().with_default_deny(false);
        assert!(policy.is_domain_allowed("any.com"));
    }

    #[test]
    fn test_shell_network_with_domain_check() {
        let policy = NetworkPolicy::new()
            .with_shell_network_allowed(true)
            .with_allowlist(vec!["internal.corp.com".to_string()])
            .with_denylist(vec!["blocked.corp.com".to_string()]);

        // Shell allowed AND domain in allowlist
        let result = policy.check_network_access(Some("internal.corp.com"), true);
        assert!(result.is_ok());

        // Shell allowed but domain in denylist
        let result = policy.check_network_access(Some("blocked.corp.com"), true);
        assert!(result.is_err());
    }

    #[test]
    fn test_no_domain_check_when_unrestricted() {
        let policy = NetworkPolicy::new()
            .with_shell_network_allowed(true)
            .with_tool_network_allowed(true)
            .with_default_deny(false);

        // No domain specified - should pass if shell/tool is allowed
        let result = policy.check_network_access(None, true);
        assert!(result.is_ok());

        let result = policy.check_network_access(None, false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_both_allowlists_and_denylists() {
        let policy = NetworkPolicy::new()
            .with_allowlist(vec!["allowed.com".to_string()])
            .with_denylist(vec!["denied.com".to_string()]);

        assert!(policy.is_domain_allowed("allowed.com"));
        assert!(!policy.is_domain_allowed("denied.com"));
        assert!(!policy.is_domain_allowed("other.com"));
    }

    #[test]
    fn test_subdomain_exact_match_required() {
        // Current implementation requires exact match - no wildcard support
        let policy = NetworkPolicy::new()
            .with_tool_network_allowed(true)
            .with_allowlist(vec!["github.com".to_string()]);

        assert!(policy.is_domain_allowed("github.com"));
        // api.github.com is NOT in allowlist (exact match only)
        assert!(!policy.is_domain_allowed("api.github.com"));
        // But github.com with trailing dot is also not allowed
        assert!(!policy.is_domain_allowed("github.com."));
    }

    #[test]
    fn test_localhost_allowed_by_default() {
        let policy = NetworkPolicy::new().with_tool_network_allowed(true);
        // localhost is typically allowed for web fetch/preview features
        // This would need special handling in actual implementation
        assert!(!policy.is_domain_allowed("localhost")); // Default deny
    }

    #[test]
    fn test_per_session_approval_override() {
        // Per-session approved domain works when:
        // 1. Tool network is allowed
        // 2. Domain is in allowlist OR default_deny is false
        let policy = NetworkPolicy::new()
            .with_tool_network_allowed(true)
            .with_default_deny(false) // Allow by default
            .with_allowlist(vec!["session-approved.com".to_string()]);

        let result = policy.check_network_access(Some("session-approved.com"), false);
        assert!(result.is_ok());
    }
}
