use anyhow::Result;
use std::path::PathBuf;

pub struct AgentManager {
    agents_dir: PathBuf,
}

impl AgentManager {
    pub fn new(agents_dir: PathBuf) -> Self {
        Self { agents_dir }
    }

    pub fn list(&self) -> Result<Vec<AgentInfo>> {
        if !self.agents_dir.exists() {
            return Ok(vec![]);
        }

        let mut agents = Vec::new();
        for entry in std::fs::read_dir(&self.agents_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("agent.toml");
                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = toml::from_str::<AgentManifest>(&content) {
                            agents.push(AgentInfo {
                                name: manifest.name.unwrap_or_else(|| {
                                    path.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string()
                                }),
                                version: manifest.version,
                                description: manifest.description,
                                capabilities: manifest.capabilities,
                            });
                        }
                    }
                } else {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    agents.push(AgentInfo {
                        name,
                        version: None,
                        description: None,
                        capabilities: vec![],
                    });
                }
            }
        }

        Ok(agents)
    }

    pub fn run(&self, name: &str, task: &str) -> Result<RunResult> {
        let agent_path = self.agents_dir.join(name);
        if !agent_path.exists() {
            return Ok(RunResult {
                name: name.to_string(),
                success: false,
                error: Some(format!("Agent '{}' not found", name)),
                output: None,
            });
        }

        println!("Running agent '{}' with task: {}", name, task);
        println!("Note: Full agent execution requires core integration");

        Ok(RunResult {
            name: name.to_string(),
            success: true,
            error: None,
            output: Some(format!("Agent '{}' task queued: {}", name, task)),
        })
    }

    pub fn show(&self, name: &str) -> Result<ShowResult> {
        let agent_path = self.agents_dir.join(name);
        if !agent_path.exists() {
            return Ok(ShowResult {
                name: name.to_string(),
                success: false,
                error: Some(format!("Agent '{}' not found", name)),
                manifest: None,
            });
        }

        let manifest_path = agent_path.join("agent.toml");
        if manifest_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                if let Ok(manifest) = toml::from_str::<AgentManifest>(&content) {
                    return Ok(ShowResult {
                        name: name.to_string(),
                        success: true,
                        error: None,
                        manifest: Some(manifest),
                    });
                }
            }
        }

        Ok(ShowResult {
            name: name.to_string(),
            success: true,
            error: None,
            manifest: None,
        })
    }
}

#[derive(Debug, Clone)]
pub struct AgentInfo {
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub name: String,
    pub success: bool,
    pub error: Option<String>,
    pub output: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ShowResult {
    pub name: String,
    pub success: bool,
    pub error: Option<String>,
    pub manifest: Option<AgentManifest>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct AgentManifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub capabilities: Vec<String>,
}

pub fn execute_agents_list() -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let manager = AgentManager::new(app_dirs.agents);
        match manager.list() {
            Ok(agents) => {
                if agents.is_empty() {
                    println!("No agents available");
                    return 0;
                }
                println!("Available Agents:");
                for agent in agents {
                    println!("  Name: {}", agent.name);
                    if let Some(version) = &agent.version {
                        println!("    Version: {}", version);
                    }
                    if let Some(desc) = &agent.description {
                        println!("    Description: {}", desc);
                    }
                    if !agent.capabilities.is_empty() {
                        println!("    Capabilities: {:?}", agent.capabilities);
                    }
                    println!();
                }
                0
            }
            Err(e) => {
                eprintln!("Failed to list agents: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_agents_run(name: &str, task: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let manager = AgentManager::new(app_dirs.agents);
        match manager.run(name, task) {
            Ok(result) => {
                if result.success {
                    println!("Agent '{}' started", result.name);
                    if let Some(output) = &result.output {
                        println!("  {}", output);
                    }
                    0
                } else {
                    eprintln!("Failed to run agent: {}", result.error.unwrap_or_default());
                    1
                }
            }
            Err(e) => {
                eprintln!("Error running agent: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

pub fn execute_agents_show(name: &str) -> i32 {
    if let Ok(app_dirs) = crate::app_dirs::AppDirs::new() {
        let manager = AgentManager::new(app_dirs.agents);
        match manager.show(name) {
            Ok(result) => {
                if result.success {
                    println!("Agent: {}", result.name);
                    if let Some(manifest) = &result.manifest {
                        if let Some(version) = &manifest.version {
                            println!("  Version: {}", version);
                        }
                        if let Some(desc) = &manifest.description {
                            println!("  Description: {}", desc);
                        }
                        if !manifest.capabilities.is_empty() {
                            println!("  Capabilities:");
                            for cap in &manifest.capabilities {
                                println!("    - {}", cap);
                            }
                        }
                    }
                    0
                } else {
                    eprintln!("Failed to show agent: {}", result.error.unwrap_or_default());
                    1
                }
            }
            Err(e) => {
                eprintln!("Error showing agent: {}", e);
                1
            }
        }
    } else {
        eprintln!("Failed to get app directories");
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_info() {
        let info = AgentInfo {
            name: "code-review".to_string(),
            version: Some("1.0.0".to_string()),
            description: Some("Reviews code changes".to_string()),
            capabilities: vec!["review".to_string(), "suggest".to_string()],
        };
        assert_eq!(info.name, "code-review");
        assert_eq!(info.capabilities.len(), 2);
    }

    #[test]
    fn test_run_result_success() {
        let result = RunResult {
            name: "test-agent".to_string(),
            success: true,
            error: None,
            output: Some("Task queued".to_string()),
        };
        assert!(result.success);
        assert!(result.output.is_some());
    }

    #[test]
    fn test_run_result_failure() {
        let result = RunResult {
            name: "test-agent".to_string(),
            success: false,
            error: Some("Agent not found".to_string()),
            output: None,
        };
        assert!(!result.success);
        assert!(result.error.is_some());
    }

    #[test]
    fn test_show_result() {
        let result = ShowResult {
            name: "test-agent".to_string(),
            success: true,
            error: None,
            manifest: None,
        };
        assert!(result.success);
    }
}
