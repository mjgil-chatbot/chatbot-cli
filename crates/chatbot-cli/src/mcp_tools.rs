use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use chatbot_core::agent::AgentError;
use chatbot_core::tool_executor::McpRouter;
use chatbot_mcp::Transport;
use chatbot_provider_api::ToolDefinition;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use tokio::task::JoinSet;
use tokio::time::timeout;

const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);
const CALL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct McpConfig {
    #[serde(default)]
    mcp_servers: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct ServerConfig {
    #[serde(rename = "type", default)]
    transport: Option<String>,
    command: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolList {
    tools: Vec<ServerTool>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerTool {
    name: String,
    #[serde(default)]
    description: Option<String>,
    input_schema: Value,
}

type Connection = Arc<Mutex<Option<Transport>>>;

pub(crate) struct ConfiguredMcpTools {
    definitions: Vec<ToolDefinition>,
    routes: HashMap<String, (Connection, String)>,
}

impl ConfiguredMcpTools {
    pub(crate) async fn load(fff_only: bool) -> Option<Self> {
        if fff_only {
            let spec = std::env::var("CHATBOT_FFF_MCP_CONFIG").ok()?;
            let config = match serde_json::from_str(&spec) {
                Ok(config) => config,
                Err(error) => {
                    eprintln!("MCP configuration for fff: {error}");
                    return None;
                }
            };
            return Self::discover_servers(BTreeMap::from([("fff".into(), config)])).await;
        }
        let path = std::env::var_os("CHATBOT_MCP_CONFIG")?;
        let config = match read_config(Path::new(&path)) {
            Ok(config) => config,
            Err(error) => {
                eprintln!("MCP configuration: {error:#}");
                return None;
            }
        };

        Self::discover_servers(config.mcp_servers).await
    }

    async fn discover_servers(specs: BTreeMap<String, Value>) -> Option<Self> {
        let mut discoveries = JoinSet::new();
        for (name, config) in specs {
            discoveries.spawn(async move {
                let result = timeout(DISCOVERY_TIMEOUT, discover(config))
                    .await
                    .context("tool discovery timed out")
                    .and_then(|result| result);
                (name, result)
            });
        }

        let mut servers = BTreeMap::new();
        while let Some(discovery) = discoveries.join_next().await {
            match discovery {
                Ok((name, Ok(server))) => {
                    servers.insert(name, server);
                }
                Ok((name, Err(error))) => eprintln!("MCP server {name}: {error:#}"),
                Err(error) => eprintln!("MCP tool discovery: {error}"),
            }
        }

        let mut definitions = Vec::new();
        let mut routes = HashMap::new();
        for (server, (connection, tools)) in servers {
            let connection = Arc::new(Mutex::new(Some(connection)));
            for tool in tools {
                let name = qualified_name(&server, &tool.name);
                if routes.contains_key(&name) {
                    continue;
                }
                routes.insert(name.clone(), (Arc::clone(&connection), tool.name));
                definitions.push(ToolDefinition {
                    name,
                    description: tool.description.unwrap_or_default(),
                    parameters: tool.input_schema,
                });
            }
        }
        (!definitions.is_empty()).then_some(Self {
            definitions,
            routes,
        })
    }

    pub(crate) fn tool_names(&self) -> Vec<&str> {
        self.definitions
            .iter()
            .map(|tool| tool.name.as_str())
            .collect()
    }
}

fn read_config(path: &Path) -> Result<McpConfig> {
    let contents = match std::fs::read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(McpConfig::default());
        }
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    serde_json::from_slice(&contents).with_context(|| format!("parse {}", path.display()))
}

async fn discover(config: Value) -> Result<(Transport, Vec<ServerTool>)> {
    let config: ServerConfig = serde_json::from_value(config).context("expected a stdio server")?;
    anyhow::ensure!(
        matches!(config.transport.as_deref(), None | Some("stdio")),
        "expected a stdio server"
    );

    let env = config.env.into_iter().collect::<Vec<_>>();
    let mut connection = Transport::connect(&config.command, &config.args, &env).await?;
    let initialize = connection.initialize(crate::NAME, crate::VERSION).await?;
    connection.notify_initialized().await?;
    let mut tools = Vec::new();
    if initialize.pointer("/capabilities/tools").is_none() {
        return Ok((connection, tools));
    }
    let mut cursors = HashSet::new();
    let mut cursor = None;
    loop {
        let params = cursor.map(|cursor| json!({"cursor": cursor}));
        let page: ToolList =
            serde_json::from_value(connection.send_request("tools/list", params).await?)?;
        tools.extend(page.tools);
        let Some(next) = page.next_cursor else {
            return Ok((connection, tools));
        };
        anyhow::ensure!(
            cursors.insert(next.clone()),
            "tools/list repeated its cursor"
        );
        cursor = Some(next);
    }
}

fn qualified_name(server: &str, tool: &str) -> String {
    let name = format!("mcp__{server}__{tool}");
    let valid = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-';
    if name.len() <= 64 && name.chars().all(valid) && !server.contains("__") {
        return name;
    }
    let prefix: String = name
        .chars()
        .map(|ch| if valid(ch) { ch } else { '_' })
        .take(51)
        .collect();
    let hash = hex::encode(Sha256::digest(
        serde_json::to_vec(&(server, tool)).expect("strings serialize"),
    ));
    format!("{prefix}_{}", &hash[..12])
}

#[async_trait::async_trait]
impl McpRouter for ConfiguredMcpTools {
    fn tool_definitions(&self) -> &[ToolDefinition] {
        &self.definitions
    }

    async fn route(&self, name: &str, arguments: Value) -> Result<String, AgentError> {
        let (connection, tool) = self
            .routes
            .get(name)
            .ok_or_else(|| AgentError::ToolNotFound(name.to_owned()))?;
        let mut connection = connection.lock().await;
        let transport = connection.as_mut().ok_or_else(|| {
            AgentError::ToolExecution(format!("MCP server for {name} disconnected"))
        })?;
        let result = match timeout(CALL_TIMEOUT, transport.call_tool(tool, arguments)).await {
            Ok(result) => result.map_err(|error| AgentError::ToolExecution(error.to_string()))?,
            Err(_) => {
                connection.take();
                return Err(AgentError::ToolExecution(format!(
                    "MCP tool {name} timed out"
                )));
            }
        };

        let output = match result.get("content").and_then(Value::as_array) {
            Some(content) if result.get("structuredContent").is_none() => {
                let text: Option<Vec<&str>> = content
                    .iter()
                    .map(|item| {
                        (item.get("type").and_then(Value::as_str) == Some("text"))
                            .then(|| item.get("text").and_then(Value::as_str))
                            .flatten()
                    })
                    .collect();
                text.map_or_else(|| result.to_string(), |parts| parts.join("\n"))
            }
            _ => result.to_string(),
        };
        if result.get("isError") == Some(&Value::Bool(true)) {
            return Err(AgentError::ToolExecution(output));
        }
        Ok(output)
    }
}
