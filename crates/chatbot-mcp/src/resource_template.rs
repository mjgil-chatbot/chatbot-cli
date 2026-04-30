//! Resource template resolution for MCP resources.
//!
//! Handles parsing URI templates and substituting variables to fetch resources.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ResourceError {
    #[error("Template parse error: {0}")]
    Parse(String),
    #[error("Missing variable: {0}")]
    MissingVariable(String),
    #[error("Invalid URI: {0}")]
    InvalidUri(String),
    #[error("Resource fetch failed: {0}")]
    FetchFailed(String),
}

/// A parsed resource template with variable names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResourceTemplate {
    /// The scheme (e.g., "file", "http", "https").
    pub scheme: String,
    /// The template path with {var} placeholders.
    pub template: String,
    /// Ordered list of variable names in the template.
    pub variables: Vec<String>,
}

impl ResourceTemplate {
    /// Parse a URI template string into a ResourceTemplate.
    ///
    /// Examples:
    /// - `file://{workspace}/src/{file}` -> ResourceTemplate with scheme "file" and variables ["workspace", "file"]
    /// - `https://api.example.com/data/{id}` -> ResourceTemplate with scheme "https" and variables ["id"]
    pub fn parse(uri_template: &str) -> Result<Self, ResourceError> {
        let uri_template = uri_template.trim();

        // Must start with scheme://
        let scheme_end = uri_template
            .find("://")
            .ok_or_else(|| ResourceError::Parse("Missing scheme separator '://'".to_string()))?;

        let scheme = uri_template[..scheme_end].to_string();
        if scheme.is_empty() {
            return Err(ResourceError::Parse("Empty scheme".to_string()));
        }

        // Check for valid scheme characters per RFC 3986
        // Scheme must start with a letter and contain only letters, digits, +, -, .
        let first_char = scheme.chars().next();
        if first_char.is_none() || !first_char.unwrap().is_ascii_alphabetic() {
            return Err(ResourceError::Parse(
                "Scheme must start with a letter".to_string(),
            ));
        }
        if !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
        {
            return Err(ResourceError::Parse(format!(
                "Invalid scheme characters: {}",
                scheme
            )));
        }

        let path_part = &uri_template[scheme_end + 3..];
        if path_part.is_empty() {
            return Err(ResourceError::Parse("Empty path".to_string()));
        }

        // Extract variable names from {var} patterns
        let mut variables = Vec::new();
        let mut in_brace = false;
        let mut current_var = String::new();

        for c in path_part.chars() {
            match c {
                '{' if !in_brace => {
                    in_brace = true;
                    current_var.clear();
                }
                '}' if in_brace => {
                    in_brace = false;
                    if current_var.is_empty() {
                        return Err(ResourceError::Parse("Empty variable name".to_string()));
                    }
                    if !current_var
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        return Err(ResourceError::Parse(format!(
                            "Invalid variable name: {}",
                            current_var
                        )));
                    }
                    variables.push(current_var.clone());
                }
                _ if in_brace => {
                    current_var.push(c);
                }
                _ => {}
            }
        }

        if in_brace {
            return Err(ResourceError::Parse("Unclosed variable brace".to_string()));
        }

        Ok(Self {
            scheme,
            template: path_part.to_string(),
            variables,
        })
    }

    /// Substitute variables into the template and return the resolved URI.
    ///
    /// # Arguments
    /// * `vars` - A map of variable names to values
    ///
    /// # Errors
    /// Returns an error if a required variable is missing from the vars map.
    pub fn substitute(&self, vars: &HashMap<String, String>) -> Result<String, ResourceError> {
        let mut result = self.template.clone();

        for var_name in &self.variables {
            let value = vars
                .get(var_name)
                .ok_or_else(|| ResourceError::MissingVariable(var_name.clone()))?;

            // Replace {var_name} with the actual value
            let placeholder = format!("{{{}}}", var_name);
            result = result.replace(&placeholder, value);
        }

        Ok(format!("{}://{}", self.scheme, result))
    }

    /// Check if all required variables are provided.
    pub fn has_all_variables(&self, vars: &HashMap<String, String>) -> bool {
        self.variables.iter().all(|v| vars.contains_key(v))
    }
}

/// Resource URI with optional template variables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceUri {
    /// The URI string (may be a template or fully resolved).
    pub uri: String,
    /// Parsed template (if it's a template).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<ResourceTemplate>,
}

impl ResourceUri {
    /// Create a new ResourceUri from a string.
    pub fn new(uri: &str) -> Self {
        let template = ResourceTemplate::parse(uri).ok();
        Self {
            uri: uri.to_string(),
            template,
        }
    }

    /// Create a ResourceUri with a known template.
    pub fn with_template(uri: &str, template: ResourceTemplate) -> Self {
        Self {
            uri: uri.to_string(),
            template: Some(template),
        }
    }

    /// Check if this URI is a template (has unresolved variables).
    pub fn is_template(&self) -> bool {
        self.template
            .as_ref()
            .map(|t| !t.variables.is_empty())
            .unwrap_or(false)
    }

    /// Resolve the template with the given variables.
    pub fn resolve(&self, vars: &HashMap<String, String>) -> Result<String, ResourceError> {
        match &self.template {
            Some(t) => t.substitute(vars),
            None => Ok(self.uri.clone()),
        }
    }
}

/// Resource template context for substitution.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TemplateContext {
    /// Variables for template substitution.
    variables: HashMap<String, String>,
}

impl TemplateContext {
    /// Create a new empty context.
    pub fn new() -> Self {
        Self {
            variables: HashMap::new(),
        }
    }

    /// Add a variable to the context.
    pub fn with_var(mut self, key: &str, value: &str) -> Self {
        self.variables.insert(key.to_string(), value.to_string());
        self
    }

    /// Add multiple variables to the context.
    pub fn with_vars(mut self, vars: &HashMap<String, String>) -> Self {
        self.variables.extend(vars.clone());
        self
    }

    /// Get a variable value.
    pub fn get(&self, key: &str) -> Option<&String> {
        self.variables.get(key)
    }

    /// Get all variables.
    pub fn variables(&self) -> &HashMap<String, String> {
        &self.variables
    }

    /// Check if context has all required variables for a template.
    pub fn has_required(&self, template: &ResourceTemplate) -> bool {
        template.has_all_variables(&self.variables)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_template() {
        let template = ResourceTemplate::parse("file://{workspace}/src/main.rs").unwrap();
        assert_eq!(template.scheme, "file");
        assert_eq!(template.template, "{workspace}/src/main.rs");
        assert_eq!(template.variables, vec!["workspace"]);
    }

    #[test]
    fn test_parse_multiple_variables() {
        let template =
            ResourceTemplate::parse("https://api.example.com/{version}/users/{id}/data").unwrap();
        assert_eq!(template.scheme, "https");
        assert_eq!(template.variables, vec!["version", "id"]);
    }

    #[test]
    fn test_parse_no_variables() {
        let template = ResourceTemplate::parse("file:///home/user/readme.md").unwrap();
        assert_eq!(template.scheme, "file");
        assert!(template.variables.is_empty());
    }

    #[test]
    fn test_parse_invalid_scheme() {
        let result = ResourceTemplate::parse("123://example.com/path");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_missing_scheme_separator() {
        let result = ResourceTemplate::parse("file/example.com/path");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_empty_variable_name() {
        let result = ResourceTemplate::parse("file://{}");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_unclosed_brace() {
        let result = ResourceTemplate::parse("file://{unclosed/path");
        assert!(result.is_err());
    }

    #[test]
    fn test_substitute_single_variable() {
        let template = ResourceTemplate::parse("file://{workspace}/src/main.rs").unwrap();
        let vars: HashMap<String, String> = [("workspace".to_string(), "/home/user".to_string())]
            .into_iter()
            .collect();

        let result = template.substitute(&vars).unwrap();
        assert_eq!(result, "file:///home/user/src/main.rs");
    }

    #[test]
    fn test_substitute_multiple_variables() {
        let template = ResourceTemplate::parse("https://{host}:{port}/api/{version}").unwrap();
        let vars: HashMap<String, String> = [
            ("host".to_string(), "api.example.com".to_string()),
            ("port".to_string(), "8080".to_string()),
            ("version".to_string(), "v2".to_string()),
        ]
        .into_iter()
        .collect();

        let result = template.substitute(&vars).unwrap();
        assert_eq!(result, "https://api.example.com:8080/api/v2");
    }

    #[test]
    fn test_substitute_missing_variable() {
        let template = ResourceTemplate::parse("file://{workspace}/src/main.rs").unwrap();
        let vars: HashMap<String, String> = HashMap::new(); // Empty - missing workspace

        let result = template.substitute(&vars);
        assert!(matches!(result, Err(ResourceError::MissingVariable(_))));
    }

    #[test]
    fn test_substitute_no_variables() {
        let template = ResourceTemplate::parse("file:///home/user/readme.md").unwrap();
        let vars = HashMap::new();

        let result = template.substitute(&vars).unwrap();
        assert_eq!(result, "file:///home/user/readme.md");
    }

    #[test]
    fn test_resource_uri_new() {
        let uri = ResourceUri::new("file://{workspace}/test.txt");
        assert!(uri.is_template());
        assert!(uri.template.is_some());
    }

    #[test]
    fn test_resource_uri_resolve() {
        let uri = ResourceUri::new("file://{workspace}/test.txt");
        let vars: HashMap<String, String> = [("workspace".to_string(), "/tmp".to_string())]
            .into_iter()
            .collect();

        let result = uri.resolve(&vars).unwrap();
        assert_eq!(result, "file:///tmp/test.txt");
    }

    #[test]
    fn test_resource_uri_not_template() {
        let uri = ResourceUri::new("file:///home/user/test.txt");
        assert!(!uri.is_template());
    }

    #[test]
    fn test_template_context_with_vars() {
        let ctx = TemplateContext::new()
            .with_var("workspace", "/home/user")
            .with_var("file", "test.txt");

        assert_eq!(ctx.get("workspace"), Some(&"/home/user".to_string()));
        assert_eq!(ctx.get("missing"), None);
    }

    #[test]
    fn test_template_context_has_required() {
        let template = ResourceTemplate::parse("file://{workspace}/{file}").unwrap();
        let ctx = TemplateContext::new()
            .with_var("workspace", "/home")
            .with_var("file", "test.txt");

        assert!(ctx.has_required(&template));

        let partial_ctx = TemplateContext::new().with_var("workspace", "/home");
        assert!(!partial_ctx.has_required(&template));
    }

    #[test]
    fn test_complex_template_substitution() {
        // Test with variable containing special characters that need escaping
        let template = ResourceTemplate::parse("https://{host}/path/{file}").unwrap();
        let vars: HashMap<String, String> = [
            ("host".to_string(), "example.com".to_string()),
            ("file".to_string(), "test with spaces.txt".to_string()),
        ]
        .into_iter()
        .collect();

        let result = template.substitute(&vars).unwrap();
        assert_eq!(result, "https://example.com/path/test with spaces.txt");
    }
}
