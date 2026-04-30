use crate::error::{Error, Result};
use serde::{Deserialize, Deserializer, Serialize};

/// Payload for the `AskUserQuestion` tool.
///
/// Every field except `question` is optional so that a payload which omits an
/// optional property still reaches the tool, which reports a domain error
/// instead of the call failing to deserialize.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskUserQuestionOptions {
    #[serde(default)]
    pub question: String,
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub options: Vec<QuestionOption>,
    #[serde(default)]
    pub multi_select: bool,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

/// A single answer choice.
///
/// The canonical form is an object with a `label`, an optional `value` (which
/// defaults to the label) and an optional `description`. A bare string is
/// accepted as shorthand for `{ "label": <string>, "value": <string> }` so a
/// call that follows the older string-only schema still deserializes.
#[derive(Debug, Clone, Serialize)]
pub struct QuestionOption {
    pub label: String,
    pub value: String,
    pub description: Option<String>,
}

impl<'de> Deserialize<'de> for QuestionOption {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = serde_json::Value::deserialize(deserializer)?;
        match raw {
            serde_json::Value::String(label) => Ok(QuestionOption {
                value: label.clone(),
                label,
                description: None,
            }),
            serde_json::Value::Object(fields) => {
                let label = fields
                    .get("label")
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| {
                        serde::de::Error::custom("question option object requires a `label`")
                    })?
                    .to_string();
                let value = fields
                    .get("value")
                    .and_then(|value| value.as_str())
                    .unwrap_or(&label)
                    .to_string();
                let description = fields
                    .get("description")
                    .and_then(|value| value.as_str())
                    .map(|value| value.to_string());
                Ok(QuestionOption {
                    label,
                    value,
                    description,
                })
            }
            other => Err(serde::de::Error::custom(format!(
                "question option must be an object or a string, got {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskUserQuestionResult {
    pub success: bool,
    pub selected: Vec<String>,
    pub question: String,
    pub error: Option<String>,
}

pub struct AskUserQuestionTool {
    interactive_mode: bool,
    default_timeout: u64,
}

impl AskUserQuestionTool {
    pub fn new() -> Self {
        Self {
            interactive_mode: true,
            default_timeout: 300,
        }
    }

    pub fn with_interactive_mode(mut self, interactive: bool) -> Self {
        self.interactive_mode = interactive;
        self
    }

    pub fn with_timeout(mut self, seconds: u64) -> Self {
        self.default_timeout = seconds;
        self
    }

    pub fn ask_user_question(
        &self,
        options: &AskUserQuestionOptions,
    ) -> Result<AskUserQuestionResult> {
        if !self.interactive_mode {
            return Ok(AskUserQuestionResult {
                success: false,
                selected: vec![],
                question: options.question.clone(),
                error: Some("Cannot ask questions in non-interactive (headless) mode".to_string()),
            });
        }

        if options.question.trim().is_empty() {
            return Err(Error::IoError("Question cannot be empty".to_string()));
        }

        if options.options.is_empty() {
            return Err(Error::IoError(
                "At least one option must be provided".to_string(),
            ));
        }

        if options.options.len() > 4 {
            return Err(Error::IoError("Maximum 4 options allowed".to_string()));
        }

        Ok(AskUserQuestionResult {
            success: true,
            selected: vec![],
            question: options.question.clone(),
            error: None,
        })
    }
}

impl Default for AskUserQuestionTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ask_user_question_tool_new() {
        let tool = AskUserQuestionTool::new();
        assert!(tool.interactive_mode);
    }

    #[test]
    fn test_ask_user_question_in_interactive_mode() {
        let tool = AskUserQuestionTool::new();
        let result = tool
            .ask_user_question(&AskUserQuestionOptions {
                question: "What would you like to do?".to_string(),
                header: Some("Action".to_string()),
                options: vec![
                    QuestionOption {
                        label: "Option A".to_string(),
                        value: "a".to_string(),
                        description: Some("First option".to_string()),
                    },
                    QuestionOption {
                        label: "Option B".to_string(),
                        value: "b".to_string(),
                        description: None,
                    },
                ],
                multi_select: false,
                timeout_secs: None,
            })
            .unwrap();
        assert!(result.success);
    }

    #[test]
    fn test_ask_user_question_in_headless_mode() {
        let tool = AskUserQuestionTool::new().with_interactive_mode(false);
        let result = tool
            .ask_user_question(&AskUserQuestionOptions {
                question: "What would you like to do?".to_string(),
                header: None,
                options: vec![QuestionOption {
                    label: "Option A".to_string(),
                    value: "a".to_string(),
                    description: None,
                }],
                multi_select: false,
                timeout_secs: None,
            })
            .unwrap();
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_ask_user_question_empty_question() {
        let tool = AskUserQuestionTool::new();
        let result = tool.ask_user_question(&AskUserQuestionOptions {
            question: "".to_string(),
            header: None,
            options: vec![QuestionOption {
                label: "Option".to_string(),
                value: "opt".to_string(),
                description: None,
            }],
            multi_select: false,
            timeout_secs: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_ask_user_question_no_options() {
        let tool = AskUserQuestionTool::new();
        let result = tool.ask_user_question(&AskUserQuestionOptions {
            question: "Question?".to_string(),
            header: None,
            options: vec![],
            multi_select: false,
            timeout_secs: None,
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_ask_user_question_too_many_options() {
        let tool = AskUserQuestionTool::new();
        let result = tool.ask_user_question(&AskUserQuestionOptions {
            question: "Question?".to_string(),
            header: None,
            options: vec![
                QuestionOption {
                    label: "A".to_string(),
                    value: "a".to_string(),
                    description: None,
                },
                QuestionOption {
                    label: "B".to_string(),
                    value: "b".to_string(),
                    description: None,
                },
                QuestionOption {
                    label: "C".to_string(),
                    value: "c".to_string(),
                    description: None,
                },
                QuestionOption {
                    label: "D".to_string(),
                    value: "d".to_string(),
                    description: None,
                },
                QuestionOption {
                    label: "E".to_string(),
                    value: "e".to_string(),
                    description: None,
                },
            ],
            multi_select: false,
            timeout_secs: None,
        });
        assert!(result.is_err());
    }

    /// The JSON schema advertised to providers describes ``options`` as an array of
    /// plain strings. A payload that matches that advertised shape must deserialize
    /// and execute, otherwise every schema-conforming ``AskUserQuestion`` call fails
    /// with a serde error before the tool ever runs.
    #[test]
    fn test_ask_user_question_accepts_plain_string_options_from_advertised_schema() {
        let arguments = serde_json::json!({
            "question": "Commit and restart?",
            "options": ["Commit only", "Restart only", "Hold"]
        });
        let opts: AskUserQuestionOptions =
            serde_json::from_value(arguments).expect("advertised schema payload must deserialize");
        assert_eq!(opts.options.len(), 3);
        assert_eq!(opts.options[0].label, "Commit only");
        assert_eq!(opts.options[0].value, "Commit only");
        assert!(!opts.multi_select);

        let tool = AskUserQuestionTool::new();
        let result = tool
            .ask_user_question(&opts)
            .expect("tool must accept payload");
        assert!(result.success);
    }

    /// ``multi_select`` is required by the struct but absent from the advertised
    /// schema, so it must default rather than reject an otherwise valid payload.
    #[test]
    fn test_ask_user_question_multi_select_defaults_when_omitted() {
        let opts: AskUserQuestionOptions = serde_json::from_value(serde_json::json!({
            "question": "Pick one",
            "options": [{"label": "A", "value": "a"}]
        }))
        .expect("missing multi_select must default, not error");
        assert!(!opts.multi_select);
        assert_eq!(opts.options[0].value, "a");
    }

    /// ``value`` and ``description`` are optional in the documentation, and a
    /// label-only option must still deserialize with a usable value.
    #[test]
    fn test_ask_user_question_label_only_option_defaults_value() {
        let opts: AskUserQuestionOptions = serde_json::from_value(serde_json::json!({
            "question": "Pick one",
            "options": [{"label": "Ship it"}]
        }))
        .expect("label-only option must deserialize");
        assert_eq!(opts.options[0].label, "Ship it");
        assert_eq!(opts.options[0].value, "Ship it");
        assert!(opts.options[0].description.is_none());
    }

    /// Both accepted shapes must coexist: object options keep their explicit
    /// ``value`` instead of being overwritten by the label fallback.
    #[test]
    fn test_ask_user_question_object_option_preserves_explicit_value() {
        let opts: AskUserQuestionOptions = serde_json::from_value(serde_json::json!({
            "question": "Pick one",
            "options": [{"label": "Ship it", "value": "ship", "description": "Go live"}]
        }))
        .expect("object option must deserialize");
        assert_eq!(opts.options[0].label, "Ship it");
        assert_eq!(opts.options[0].value, "ship");
        assert_eq!(opts.options[0].description.as_deref(), Some("Go live"));
    }

    /// An option that is neither an object nor a string must fail with a message
    /// that names the accepted shapes instead of a bare serde type error.
    #[test]
    fn test_ask_user_question_option_rejects_unsupported_shape() {
        let error = serde_json::from_value::<AskUserQuestionOptions>(serde_json::json!({
            "question": "Pick one",
            "options": [42]
        }))
        .expect_err("a numeric option must be rejected");
        assert!(
            error
                .to_string()
                .contains("question option must be an object or a string"),
            "unexpected error: {error}"
        );
    }

    /// An option object without a ``label`` has no usable answer and must be
    /// rejected with a message that names the missing field.
    #[test]
    fn test_ask_user_question_option_requires_label() {
        let error = serde_json::from_value::<AskUserQuestionOptions>(serde_json::json!({
            "question": "Pick one",
            "options": [{"value": "ship"}]
        }))
        .expect_err("an option without a label must be rejected");
        assert!(
            error.to_string().contains("requires a `label`"),
            "unexpected error: {error}"
        );
    }
}
