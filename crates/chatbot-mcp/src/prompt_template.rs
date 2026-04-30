//! Prompt template handling for MCP prompt templates.
//!
//! Handles parsing and rendering of prompt templates with variable substitution.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PromptError {
    #[error("Template parse error: {0}")]
    Parse(String),
    #[error("Missing variable: {0}")]
    MissingVariable(String),
    #[error("Render error: {0}")]
    Render(String),
}

/// A prompt template with variables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptTemplate {
    /// Template name.
    pub name: String,
    /// Template description.
    pub description: String,
    /// The template arguments schema.
    pub arguments: Vec<TemplateArgument>,
    /// The template text with {var} placeholders.
    pub template: String,
    /// Ordered list of variable names found in the template.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<String>,
}

/// A template argument definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateArgument {
    /// Argument name.
    pub name: String,
    /// Argument description.
    pub description: String,
    /// Whether the argument is required.
    pub required: bool,
    /// Default value if not required.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

impl PromptTemplate {
    /// Parse a prompt template string into a PromptTemplate.
    ///
    /// The template text can contain {var} placeholders that will be substituted.
    pub fn parse(name: &str, description: &str, template_text: &str) -> Result<Self, PromptError> {
        let variables = Self::extract_variables(template_text)?;

        Ok(Self {
            name: name.to_string(),
            description: description.to_string(),
            arguments: Vec::new(),
            template: template_text.to_string(),
            variables,
        })
    }

    /// Parse a prompt template with arguments.
    pub fn parse_with_args(
        name: &str,
        description: &str,
        template_text: &str,
        arguments: Vec<TemplateArgument>,
    ) -> Result<Self, PromptError> {
        let variables = Self::extract_variables(template_text)?;

        // Validate that all argument names are used in the template or have defaults
        for arg in &arguments {
            if !arg.required && arg.default.is_none() && !variables.contains(&arg.name) {
                // Warning: optional argument without default and not in template
            }
        }

        Ok(Self {
            name: name.to_string(),
            description: description.to_string(),
            arguments,
            template: template_text.to_string(),
            variables,
        })
    }

    /// Extract variable names from {var} patterns in the template.
    fn extract_variables(template_text: &str) -> Result<Vec<String>, PromptError> {
        let mut variables = Vec::new();
        let mut in_brace = false;
        let mut current_var = String::new();

        for c in template_text.chars() {
            match c {
                '{' if !in_brace => {
                    in_brace = true;
                    current_var.clear();
                }
                '}' if in_brace => {
                    in_brace = false;
                    if current_var.is_empty() {
                        return Err(PromptError::Parse("Empty variable name".to_string()));
                    }
                    if !current_var
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        return Err(PromptError::Parse(format!(
                            "Invalid variable name: {}",
                            current_var
                        )));
                    }
                    if !variables.contains(&current_var) {
                        variables.push(current_var.clone());
                    }
                }
                _ if in_brace => {
                    current_var.push(c);
                }
                _ => {}
            }
        }

        if in_brace {
            return Err(PromptError::Parse("Unclosed variable brace".to_string()));
        }

        Ok(variables)
    }

    /// Render the template with the given variables.
    ///
    /// # Arguments
    /// * `vars` - A map of variable names to values
    ///
    /// # Errors
    /// Returns an error if a required variable is missing from the vars map.
    pub fn render(&self, vars: &HashMap<String, String>) -> Result<String, PromptError> {
        let mut result = self.template.clone();

        for var_name in &self.variables {
            let value = vars
                .get(var_name)
                .ok_or_else(|| PromptError::MissingVariable(var_name.clone()))?;

            let placeholder = format!("{{{}}}", var_name);
            result = result.replace(&placeholder, value);
        }

        Ok(result)
    }

    /// Render the template with a subset of variables, using defaults for missing ones.
    ///
    /// # Arguments
    /// * `vars` - A map of variable names to values
    /// * `defaults` - A map of default values for missing variables
    ///
    /// # Errors
    /// Returns an error if a required variable is missing and has no default.
    pub fn render_with_defaults(
        &self,
        vars: &HashMap<String, String>,
        defaults: &HashMap<String, String>,
    ) -> Result<String, PromptError> {
        let mut result = self.template.clone();

        for var_name in &self.variables {
            let value = vars
                .get(var_name)
                .or_else(|| defaults.get(var_name))
                .ok_or_else(|| PromptError::MissingVariable(var_name.clone()))?;

            let placeholder = format!("{{{}}}", var_name);
            result = result.replace(&placeholder, value);
        }

        Ok(result)
    }

    /// Check if all required variables are provided.
    pub fn has_required_variables(&self, vars: &HashMap<String, String>) -> bool {
        self.variables.iter().all(|v| vars.contains_key(v))
    }

    /// Get the set of missing variables.
    pub fn missing_variables(&self, vars: &HashMap<String, String>) -> Vec<String> {
        self.variables
            .iter()
            .filter(|v| !vars.contains_key(*v))
            .cloned()
            .collect()
    }
}

/// Prompt renderer with context management.
#[derive(Debug, Clone, Default)]
pub struct PromptRenderer {
    /// Registered templates.
    templates: HashMap<String, PromptTemplate>,
    /// Default values for rendering.
    defaults: HashMap<String, String>,
}

impl PromptRenderer {
    /// Create a new prompt renderer.
    pub fn new() -> Self {
        Self {
            templates: HashMap::new(),
            defaults: HashMap::new(),
        }
    }

    /// Register a template.
    pub fn register_template(mut self, template: PromptTemplate) -> Self {
        self.templates.insert(template.name.clone(), template);
        self
    }

    /// Add a default value for rendering.
    pub fn with_default(mut self, key: &str, value: &str) -> Self {
        self.defaults.insert(key.to_string(), value.to_string());
        self
    }

    /// Add multiple default values.
    pub fn with_defaults(mut self, defaults: &HashMap<String, String>) -> Self {
        self.defaults.extend(defaults.clone());
        self
    }

    /// Get a template by name.
    pub fn get_template(&self, name: &str) -> Option<&PromptTemplate> {
        self.templates.get(name)
    }

    /// Render a template by name.
    pub fn render(
        &self,
        name: &str,
        vars: &HashMap<String, String>,
    ) -> Result<String, PromptError> {
        let template = self
            .templates
            .get(name)
            .ok_or_else(|| PromptError::Render(format!("Template not found: {}", name)))?;

        template.render_with_defaults(vars, &self.defaults)
    }

    /// List all registered template names.
    pub fn template_names(&self) -> Vec<&str> {
        self.templates.keys().map(|s| s.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_template() {
        let template =
            PromptTemplate::parse("greet", "Greeting template", "Hello, {name}!").unwrap();
        assert_eq!(template.name, "greet");
        assert_eq!(template.variables, vec!["name"]);
    }

    #[test]
    fn test_parse_multiple_variables() {
        let template = PromptTemplate::parse(
            "format",
            "Format data",
            "The {item} costs ${price} and is available at {location}.",
        )
        .unwrap();
        assert_eq!(template.variables, vec!["item", "price", "location"]);
    }

    #[test]
    fn test_parse_no_variables() {
        let template = PromptTemplate::parse("static", "Static text", "Hello, World!").unwrap();
        assert!(template.variables.is_empty());
    }

    #[test]
    fn test_parse_invalid_variable_name() {
        let result = PromptTemplate::parse("bad", "Bad template", "Hello, {invalid.name}!");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_unclosed_brace() {
        let result = PromptTemplate::parse("bad", "Bad template", "Hello, {unclosed");
        assert!(result.is_err());
    }

    #[test]
    fn test_render_simple() {
        let template = PromptTemplate::parse("greet", "Greeting", "Hello, {name}!").unwrap();
        let vars: HashMap<String, String> = [("name".to_string(), "World".to_string())]
            .into_iter()
            .collect();

        let result = template.render(&vars).unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn test_render_multiple_variables() {
        let template = PromptTemplate::parse(
            "format",
            "Format",
            "{greeting}, {name}! You have {count} messages.",
        )
        .unwrap();
        let vars: HashMap<String, String> = [
            ("greeting".to_string(), "Hello".to_string()),
            ("name".to_string(), "Alice".to_string()),
            ("count".to_string(), "5".to_string()),
        ]
        .into_iter()
        .collect();

        let result = template.render(&vars).unwrap();
        assert_eq!(result, "Hello, Alice! You have 5 messages.");
    }

    #[test]
    fn test_render_missing_variable() {
        let template = PromptTemplate::parse("greet", "Greeting", "Hello, {name}!").unwrap();
        let vars: HashMap<String, String> = HashMap::new(); // Missing name

        let result = template.render(&vars);
        assert!(matches!(result, Err(PromptError::MissingVariable(_))));
    }

    #[test]
    fn test_render_no_variables() {
        let template = PromptTemplate::parse("static", "Static", "Hello, World!").unwrap();
        let vars: HashMap<String, String> = HashMap::new();

        let result = template.render(&vars).unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn test_render_with_defaults() {
        let template = PromptTemplate::parse("greet", "Greeting", "Hello, {name}!").unwrap();
        let vars: HashMap<String, String> = HashMap::new();
        let defaults: HashMap<String, String> = [("name".to_string(), "Guest".to_string())]
            .into_iter()
            .collect();

        let result = template.render_with_defaults(&vars, &defaults).unwrap();
        assert_eq!(result, "Hello, Guest!");
    }

    #[test]
    fn test_render_with_defaults_overrides() {
        let template = PromptTemplate::parse("greet", "Greeting", "Hello, {name}!").unwrap();
        let vars: HashMap<String, String> = [("name".to_string(), "Alice".to_string())]
            .into_iter()
            .collect();
        let defaults: HashMap<String, String> = [("name".to_string(), "Guest".to_string())]
            .into_iter()
            .collect();

        let result = template.render_with_defaults(&vars, &defaults).unwrap();
        assert_eq!(result, "Hello, Alice!"); // vars takes precedence
    }

    #[test]
    fn test_has_required_variables() {
        let template = PromptTemplate::parse("test", "Test", "{a}, {b}, {c}").unwrap();
        let vars: HashMap<String, String> = [
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
        ]
        .into_iter()
        .collect();

        assert!(!template.has_required_variables(&vars));

        let vars_full: HashMap<String, String> = [
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
            ("c".to_string(), "3".to_string()),
        ]
        .into_iter()
        .collect();

        assert!(template.has_required_variables(&vars_full));
    }

    #[test]
    fn test_missing_variables() {
        let template = PromptTemplate::parse("test", "Test", "{a}, {b}, {c}").unwrap();
        let vars: HashMap<String, String> =
            [("a".to_string(), "1".to_string())].into_iter().collect();

        let missing = template.missing_variables(&vars);
        assert_eq!(missing, vec!["b", "c"]);
    }

    #[test]
    fn test_prompt_renderer_register_and_render() {
        let template = PromptTemplate::parse("greet", "Greeting", "Hello, {name}!").unwrap();
        let renderer = PromptRenderer::new()
            .register_template(template)
            .with_default("name", "World");

        let result = renderer.render("greet", &HashMap::new()).unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn test_prompt_renderer_unknown_template() {
        let renderer = PromptRenderer::new();
        let result = renderer.render("unknown", &HashMap::new());
        assert!(matches!(result, Err(PromptError::Render(_))));
    }

    #[test]
    fn test_template_with_arguments() {
        let args = vec![
            TemplateArgument {
                name: "name".to_string(),
                description: "Name to greet".to_string(),
                required: true,
                default: None,
            },
            TemplateArgument {
                name: "title".to_string(),
                description: "Optional title".to_string(),
                required: false,
                default: Some("Mr.".to_string()),
            },
        ];

        let template = PromptTemplate::parse_with_args(
            "formal_greet",
            "Formal greeting",
            "Hello, {title} {name}!",
            args,
        )
        .unwrap();

        assert_eq!(template.arguments.len(), 2);
        assert_eq!(template.variables, vec!["title", "name"]);
    }

    #[test]
    fn test_duplicate_variable_names() {
        // Same variable used twice should only appear once in variables list
        let template =
            PromptTemplate::parse("duplicate", "Test", "{name} said hello to {name}").unwrap();
        assert_eq!(template.variables.len(), 1);
        assert_eq!(template.variables[0], "name");
    }

    #[test]
    fn test_variable_with_underscore_only() {
        let template = PromptTemplate::parse(
            "complex",
            "Complex variables",
            "User {user_id} with token {access_token}",
        )
        .unwrap();
        assert_eq!(template.variables, vec!["user_id", "access_token"]);
    }
}
