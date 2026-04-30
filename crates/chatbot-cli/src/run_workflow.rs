use anyhow::{bail, Context, Result};
use chatbot_core::{agent::AgentError, McpRouter};
use chatbot_provider_api::ToolDefinition;
use chatbot_safety::PermissionProfile;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::{process::Command, sync::Mutex};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    entrypoint: PathBuf,
    actions: Vec<String>,
    instructions: String,
    #[serde(default)]
    inspect_before_action: bool,
    round_limit: Option<usize>,
}

pub(crate) struct Workflow {
    name: String,
    directory: PathBuf,
    entrypoint: PathBuf,
    actions: Vec<String>,
    instructions: String,
    session: String,
    inspect_before_action: bool,
    round_limit: Option<usize>,
    turn: Mutex<WorkflowTurn>,
}

#[derive(Default)]
struct WorkflowTurn {
    inspected: Option<Instant>,
    last_inspection: Option<Value>,
    identical_inspections: u8,
    stop_reason: Option<String>,
}

impl Workflow {
    pub fn load(
        directory: &Path,
        skills: &[String],
        session: &str,
        authorized_workflow: Option<&str>,
        permission_profile: &str,
    ) -> Result<Option<Self>> {
        if skills.is_empty() && authorized_workflow.is_none() {
            return Ok(None);
        }
        let directory = directory.canonicalize()?;
        let mut workflow = None;
        for skill in skills {
            if !skill
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            {
                continue;
            }
            let path = directory.join(format!(".chatbot/workflows/{skill}.toml"));
            let path = match path.canonicalize() {
                Ok(path) if path.starts_with(&directory) => path,
                Ok(_) => bail!("Workflow manifest must be inside the workspace"),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            if workflow.is_some() {
                bail!("Select one workflow skill per run");
            }
            if authorized_workflow != Some(skill.as_str()) {
                bail!("Running workflow '{skill}' requires --allow-workflow {skill}");
            }
            if PermissionProfile::parse(permission_profile) != Some(PermissionProfile::FullAccess) {
                bail!("Running workflow '{skill}' requires the full-access permission profile");
            }
            let manifest: Manifest = toml::from_str(&std::fs::read_to_string(&path)?)
                .with_context(|| format!("Invalid workflow manifest {}", path.display()))?;
            let entrypoint = directory.join(manifest.entrypoint).canonicalize()?;
            if !entrypoint.starts_with(&directory)
                || !entrypoint.is_file()
                || manifest.actions.is_empty()
            {
                bail!("Workflow must provide a workspace executable and at least one action");
            }
            if manifest
                .round_limit
                .is_some_and(|limit| !(1..=60).contains(&limit))
            {
                bail!("Workflow round_limit must be from 1 to 60");
            }
            workflow = Some(Self {
                name: skill.clone(),
                directory: directory.clone(),
                entrypoint,
                actions: manifest.actions,
                instructions: manifest.instructions,
                session: session.to_owned(),
                inspect_before_action: manifest.inspect_before_action,
                round_limit: manifest.round_limit,
                turn: Mutex::new(WorkflowTurn::default()),
            });
        }
        if let Some(name) = authorized_workflow {
            if workflow.is_none() {
                bail!(
                    "The authorized workflow '{name}' was not selected or its manifest is missing"
                );
            }
        }
        Ok(workflow)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tools(&self) -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "WorkflowInspect".into(),
                description: "Read the current screen, available actions and durable checkpoint. Sends no input.".into(),
                parameters: json!({"type":"object", "properties":{}, "additionalProperties":false}),
            },
            ToolDefinition {
                name: "WorkflowAction".into(),
                description: self.instructions.clone(),
                parameters: json!({
                    "type":"object", "additionalProperties":false, "required":["action"],
                    "properties":{"action":{"type":"string","enum":self.actions},
                                  "parameters":{"type":"object","description":"Arguments described by WorkflowInspect"}}
                }),
            },
        ]
    }

    async fn invoke(&self, request: Value) -> Result<Value> {
        let environment = [
            "PATH",
            "HOME",
            "USERPROFILE",
            "TMPDIR",
            "TMP",
            "TEMP",
            "LANG",
            "LC_ALL",
            "LC_CTYPE",
            "SystemRoot",
            "ANDROID_HOME",
            "ANDROID_SDK_ROOT",
        ]
        .into_iter()
        .filter_map(|key| std::env::var_os(key).map(|value| (key, value)));
        let mut child = Command::new(&self.entrypoint)
            .current_dir(&self.directory)
            .env_clear()
            .envs(environment)
            .arg(request.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        // Keep the pipe open until this call finishes. Device workflows can
        // stop before another input when the CLI disappears or is cancelled.
        let _cancel_pipe = child.stdin.take();
        let output = tokio::time::timeout(Duration::from_secs(450), child.wait_with_output())
            .await
            .context("Workflow exceeded its time limit")??;
        if !output.status.success() {
            bail!(
                "Workflow exited with {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
                    .chars()
                    .take(800)
                    .collect::<String>()
            );
        }
        let result: Value =
            serde_json::from_slice(&output.stdout).context("Invalid workflow response")?;
        if result.get("ok").and_then(Value::as_bool).is_none() {
            bail!("Workflow response is missing its status");
        }
        Ok(result)
    }
}

#[async_trait::async_trait]
impl McpRouter for Workflow {
    async fn route(&self, tool: &str, args: Value) -> Result<String, AgentError> {
        let mut turn = self.turn.lock().await;
        let blocked = |reason: &str| Ok(json!({"ok":false,"blocker":reason}).to_string());
        if let Some(reason) = &turn.stop_reason {
            return blocked(reason);
        }
        let Some(args) = args.as_object() else {
            return blocked("Expected a JSON object");
        };
        let request = match tool {
            "WorkflowInspect" if args.is_empty() => {
                turn.inspected = None;
                json!({"operation":"inspect", "session":self.session})
            }
            "WorkflowAction" => {
                let Some(action) = args
                    .get("action")
                    .and_then(Value::as_str)
                    .filter(|action| self.actions.iter().any(|item| item == *action))
                else {
                    return blocked("Action is unavailable");
                };
                let parameters = args.get("parameters").cloned().unwrap_or_else(|| json!({}));
                if !parameters.is_object()
                    || args
                        .keys()
                        .any(|key| !matches!(key.as_str(), "action" | "parameters"))
                {
                    return blocked("Expected action and a parameters object");
                }
                let has_fresh_inspection = turn
                    .inspected
                    .take()
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(90));
                if !self.inspect_before_action && !has_fresh_inspection {
                    return blocked("Call WorkflowInspect before taking an action");
                }
                let inspection = self
                    .invoke(json!({"operation":"inspect", "session":self.session}))
                    .await
                    .unwrap_or_else(|error| json!({"ok":false,"blocker":error.to_string()}));
                if inspection["ok"] == false {
                    let reason = inspection["blocker"]
                        .as_str()
                        .unwrap_or("The workflow inspection is blocked.");
                    turn.stop_reason = Some(format!("Workflow paused. {reason}"));
                    return Ok(inspection.to_string());
                }
                if inspection["resume_only"] == true
                    && inspection["resume"] != json!({"action":action, "parameters":parameters})
                {
                    return Ok(json!({
                        "ok":false,
                        "blocker":"Resume with the exact pending workflow action",
                        "resume":inspection["resume"]
                    })
                    .to_string());
                }
                if !inspection["available_actions"]
                    .as_array()
                    .is_some_and(|actions| {
                        actions
                            .iter()
                            .any(|available| available.as_str() == Some(action))
                    })
                {
                    return Ok(json!({
                        "ok":false,
                        "blocker":"The action is unavailable on the current screen",
                        "inspection":inspection
                    })
                    .to_string());
                }
                json!({"operation":"action", "action":action, "parameters":parameters, "session":self.session})
            }
            _ => return blocked("Unknown workflow tool or arguments"),
        };
        let result = self
            .invoke(request)
            .await
            .unwrap_or_else(|error| json!({"ok":false,"blocker":error.to_string()}));
        if result["ok"].as_bool() == Some(false) {
            if !self.inspect_before_action || result["retryable"] != true {
                let reason = result["blocker"]
                    .as_str()
                    .unwrap_or("The workflow returned a blocked result.");
                turn.stop_reason = Some(format!("Workflow paused. {reason}"));
            }
        } else if tool == "WorkflowInspect" {
            turn.inspected = Some(Instant::now());
            if turn.last_inspection.as_ref() == Some(&result) {
                turn.identical_inspections += 1;
            } else {
                turn.last_inspection = Some(result.clone());
                turn.identical_inspections = 1;
            }
            if turn.identical_inspections >= 3 {
                let screen = result["screen"]["kind"].as_str().unwrap_or("unknown");
                turn.stop_reason = Some(format!(
                    "Workflow paused after three identical inspections. The screen is {screen} and the checkpoint has not changed."
                ));
            }
        } else {
            turn.last_inspection = None;
            turn.identical_inspections = 0;
        }
        Ok(result.to_string())
    }

    async fn workflow_stop_reason(&self) -> Option<String> {
        self.turn.lock().await.stop_reason.clone()
    }

    fn workflow_round_limit(&self) -> usize {
        self.round_limit.unwrap_or(12)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use chatbot_core::ToolExecutor;
    use std::{fs, os::unix::fs::PermissionsExt};

    fn fixture_workflow(script: &str) -> (tempfile::TempDir, Workflow) {
        let temporary = tempfile::tempdir().unwrap();
        let directory = temporary.path();
        fs::create_dir_all(directory.join(".chatbot/workflows")).unwrap();
        fs::write(
            directory.join(".chatbot/workflows/fixture.toml"),
            "entrypoint='fixture.sh'\nactions=['advance']\ninstructions='Fixture'\n",
        )
        .unwrap();
        let entrypoint = directory.join("fixture.sh");
        fs::write(&entrypoint, script).unwrap();
        fs::set_permissions(&entrypoint, fs::Permissions::from_mode(0o700)).unwrap();
        let workflow = Workflow::load(
            directory,
            &["fixture".into()],
            "test",
            Some("fixture"),
            "full-access",
        )
        .unwrap()
        .unwrap();
        (temporary, workflow)
    }

    #[test]
    fn workflow_requires_matching_authorization_and_full_access() {
        let (temporary, _) = fixture_workflow("#!/bin/sh\nexit 0\n");
        let skills = ["fixture".to_owned()];
        for (authorization, profile, expected) in [
            (None, "full-access", "--allow-workflow fixture"),
            (Some("another"), "full-access", "--allow-workflow fixture"),
            (
                Some("fixture"),
                "read-only",
                "full-access permission profile",
            ),
            (
                Some("fixture"),
                "workspace-write",
                "full-access permission profile",
            ),
        ] {
            let result = Workflow::load(temporary.path(), &skills, "test", authorization, profile);
            assert!(result.err().unwrap().to_string().contains(expected));
        }
        let result = Workflow::load(
            temporary.path(),
            &[],
            "test",
            Some("fixture"),
            "full-access",
        );
        assert!(result
            .err()
            .unwrap()
            .to_string()
            .contains("was not selected"));
    }

    #[tokio::test]
    async fn action_rechecks_availability_before_launching() {
        let (temporary, workflow) = fixture_workflow(
            r#"#!/bin/sh
case "$1" in
  *'"operation":"action"'*)
    touch action-ran
    printf '%s\n' '{"ok":true}' ;;
  *)
    if [ -f inspected ]; then
      printf '%s\n' '{"ok":true,"available_actions":[]}'
    else
      touch inspected
      printf '%s\n' '{"ok":true,"available_actions":["advance"]}'
    fi ;;
esac
"#,
        );
        workflow.route("WorkflowInspect", json!({})).await.unwrap();
        let result = workflow
            .route("WorkflowAction", json!({"action":"advance"}))
            .await
            .unwrap();
        assert!(result.contains("unavailable on the current screen"));
        assert!(!temporary.path().join("action-ran").exists());
    }

    #[tokio::test]
    async fn restricted_executor_requires_fresh_inspection_and_rejects_unadvertised_tools() {
        let (_temporary, workflow) =
            fixture_workflow("#!/bin/sh\nprintf '%s\\n' '{\"ok\":true,\"fixture_ran\":true,\"available_actions\":[\"advance\"]}'\n");
        let tools = workflow.tools();
        let executor =
            ToolExecutor::new().with_restricted_tools(std::sync::Arc::new(workflow), tools);
        assert_eq!(executor.get_tool_definitions().len(), 2);
        let args = json!({"action":"advance"});
        for tool in ["Shell", "mcp_shell", "ReadFile"] {
            assert!(matches!(
                executor.execute(tool, json!({})).await,
                Err(AgentError::ToolNotFound(_))
            ));
        }
        assert!(executor
            .execute("WorkflowAction", args.clone())
            .await
            .unwrap()
            .contains("Call WorkflowInspect"));
        assert!(executor
            .execute("WorkflowInspect", json!({}))
            .await
            .unwrap()
            .contains("fixture_ran"));
        assert!(executor
            .execute("WorkflowAction", args.clone())
            .await
            .unwrap()
            .contains("fixture_ran"));
        assert!(executor
            .execute("WorkflowAction", args)
            .await
            .unwrap()
            .contains("Call WorkflowInspect"));
    }

    #[tokio::test]
    async fn opted_in_action_inspects_and_enforces_the_saved_resume_request() {
        let (temporary, mut workflow) = fixture_workflow(
            r#"#!/bin/sh
case "$1" in
  *'"operation":"action"'*)
    printf '%s\n' 'action' >> calls.log
    printf '%s\n' '{"ok":true,"executed":true}' ;;
  *)
    printf '%s\n' 'inspect' >> calls.log
    printf '%s\n' '{"ok":true,"available_actions":["advance"],"resume_only":true,"resume":{"action":"advance","parameters":{"batch":"saved"}}}' ;;
esac
"#,
        );
        workflow.inspect_before_action = true;
        workflow.round_limit = Some(24);
        assert_eq!(workflow.workflow_round_limit(), 24);
        let mismatch = workflow
            .route(
                "WorkflowAction",
                json!({"action":"advance","parameters":{"batch":"new"}}),
            )
            .await
            .unwrap();
        assert!(mismatch.contains("Resume with the exact pending workflow action"));
        let matched = workflow
            .route(
                "WorkflowAction",
                json!({"action":"advance","parameters":{"batch":"saved"}}),
            )
            .await
            .unwrap();
        assert!(matched.contains("\"executed\":true"));
        assert_eq!(
            fs::read_to_string(temporary.path().join("calls.log")).unwrap(),
            "inspect\ninspect\naction\n"
        );
    }

    #[tokio::test]
    async fn opted_in_workflow_can_correct_an_action_rejected_before_input() {
        let (_temporary, mut workflow) = fixture_workflow(
            r#"#!/bin/sh
case "$1" in
  *'"batch":"reused"'*) printf '%s\n' '{"ok":false,"retryable":true,"blocker":"Choose a fresh batch"}' ;;
  *'"operation":"action"'*) printf '%s\n' '{"ok":true,"executed":true}' ;;
  *) printf '%s\n' '{"ok":true,"available_actions":["advance"]}' ;;
esac
"#,
        );
        workflow.inspect_before_action = true;
        let blocked = workflow
            .route(
                "WorkflowAction",
                json!({"action":"advance","parameters":{"batch":"reused"}}),
            )
            .await
            .unwrap();
        assert!(blocked.contains("Choose a fresh batch"));
        assert!(workflow.workflow_stop_reason().await.is_none());
        let corrected = workflow
            .route(
                "WorkflowAction",
                json!({"action":"advance","parameters":{"batch":"fresh"}}),
            )
            .await
            .unwrap();
        assert!(corrected.contains("\"executed\":true"));
    }

    #[tokio::test]
    async fn workflow_blocker_prevents_further_action_and_preserves_its_reason() {
        let (temporary, workflow) = fixture_workflow(
            r#"#!/bin/sh
case "$1" in
  *'"operation":"action"'*)
    printf '%s\n' 'action' >> calls.log
    printf '%s\n' '{"ok":false,"blocker":"Pending wake_camp input"}' ;;
  *) printf '%s\n' '{"ok":true,"screen":{"kind":"camp_idle"},"available_actions":["advance"]}' ;;
esac
"#,
        );
        workflow.route("WorkflowInspect", json!({})).await.unwrap();
        let action = json!({"action":"advance"});
        workflow
            .route("WorkflowAction", action.clone())
            .await
            .unwrap();
        assert_eq!(
            workflow.workflow_stop_reason().await.as_deref(),
            Some("Workflow paused. Pending wake_camp input")
        );
        workflow.route("WorkflowInspect", json!({})).await.unwrap();
        workflow.route("WorkflowAction", action).await.unwrap();
        assert_eq!(
            fs::read_to_string(temporary.path().join("calls.log")).unwrap(),
            "action\n"
        );
    }

    #[tokio::test]
    async fn workflow_stops_after_three_unchanged_inspections() {
        let (_temporary, workflow) = fixture_workflow(
            "#!/bin/sh\nprintf '%s\\n' '{\"ok\":true,\"screen\":{\"kind\":\"camp_idle\"}}'\n",
        );
        for _ in 0..2 {
            workflow.route("WorkflowInspect", json!({})).await.unwrap();
            assert!(workflow.workflow_stop_reason().await.is_none());
        }
        workflow.route("WorkflowInspect", json!({})).await.unwrap();
        let reason = workflow.workflow_stop_reason().await.unwrap();
        assert!(reason.contains("three identical inspections"));
        assert!(reason.contains("camp_idle"));
    }
}
