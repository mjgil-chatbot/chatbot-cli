//! Workspace dependency graph audit for the CLI's layer boundaries.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn read_cargo_toml(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("Failed to read {:?}: {}", path, e))
}

struct DepRule {
    allowed: Vec<&'static str>,
    forbidden: Vec<&'static str>,
}

fn load_rules() -> HashMap<&'static str, DepRule> {
    let mut m: HashMap<&'static str, DepRule> = HashMap::new();

    m.insert(
        "chatbot-cli",
        DepRule {
            allowed: vec![
                "chatbot-runtime",
                "chatbot-config",
                "chatbot-context",
                "chatbot-state",
                "chatbot-skills",
                "chatbot-mcp",
                "chatbot-provider-catalog",
                "chatbot-provider-api",
                "chatbot-safety",
                "chatbot-tui",
                "chatbot-web",
                "chatbot-system",
            ],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-runtime",
        DepRule {
            allowed: vec![
                "chatbot-core",
                "chatbot-provider-api",
                "chatbot-provider-catalog",
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
                "chatbot-tools",
                "chatbot-safety",
                "chatbot-state",
                "chatbot-mcp",
                "chatbot-context",
            ],
            forbidden: vec!["chatbot-cli", "chatbot-tui", "chatbot-web"],
        },
    );
    m.insert(
        "chatbot-core",
        DepRule {
            allowed: vec!["chatbot-provider-api", "chatbot-context"],
            forbidden: vec![
                "chatbot-cli",
                "chatbot-tui",
                "chatbot-web",
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-provider-api",
        DepRule {
            allowed: vec![],
            forbidden: vec![
                "chatbot-runtime",
                "chatbot-tools",
                "chatbot-state",
                "chatbot-safety",
            ],
        },
    );
    m.insert(
        "chatbot-provider-catalog",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-provider-openai-compat",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-claude-compat",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-gemini",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-codex-compat",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-azure",
        DepRule {
            allowed: vec!["chatbot-provider-api", "chatbot-provider-openai-compat"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-bedrock",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-provider-vertex",
        DepRule {
            allowed: vec!["chatbot-provider-api"],
            forbidden: vec!["chatbot-cli", "chatbot-tools", "chatbot-state"],
        },
    );
    m.insert(
        "chatbot-config",
        DepRule {
            allowed: vec!["chatbot-provider-catalog", "chatbot-safety"],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-state",
        DepRule {
            allowed: vec!["chatbot-core"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-safety",
        DepRule {
            allowed: vec!["chatbot-core"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-tools",
        DepRule {
            allowed: vec!["chatbot-safety", "chatbot-context"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-context",
        DepRule {
            allowed: vec![],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-mcp",
        DepRule {
            allowed: vec!["chatbot-provider-api", "chatbot-safety"],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-protocol",
        DepRule {
            allowed: vec!["chatbot-core"],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-tui",
        DepRule {
            allowed: vec!["chatbot-runtime", "chatbot-state", "chatbot-core"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-web",
        DepRule {
            allowed: vec!["chatbot-runtime", "chatbot-state", "chatbot-core"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-skills",
        DepRule {
            allowed: vec!["chatbot-runtime", "chatbot-tools", "chatbot-safety"],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-system",
        DepRule {
            allowed: vec!["chatbot-runtime", "chatbot-state"],
            forbidden: vec![
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
        },
    );
    m.insert(
        "chatbot-eval",
        DepRule {
            allowed: vec![
                "chatbot-test-support",
                "chatbot-cli",
                "chatbot-core",
                "chatbot-runtime",
            ],
            forbidden: vec![],
        },
    );
    m.insert(
        "chatbot-test-support",
        DepRule {
            allowed: vec![
                "chatbot-cli",
                "chatbot-core",
                "chatbot-runtime",
                "chatbot-config",
                "chatbot-state",
                "chatbot-safety",
                "chatbot-tools",
                "chatbot-context",
                "chatbot-provider-api",
                "chatbot-provider-catalog",
                "chatbot-mcp",
                "chatbot-protocol",
                "chatbot-tui",
                "chatbot-web",
                "chatbot-skills",
                "chatbot-system",
                "chatbot-models",
                "chatbot-provider-claude-compat",
                "chatbot-provider-codex-compat",
                "chatbot-provider-gemini",
                "chatbot-provider-openai-compat",
                "chatbot-provider-azure",
                "chatbot-provider-bedrock",
                "chatbot-provider-vertex",
            ],
            forbidden: vec![],
        },
    );

    m
}

fn workspace_members(root: &Path) -> Vec<(String, PathBuf)> {
    let content = read_cargo_toml(&root.join("Cargo.toml"));

    let mut members = Vec::new();
    let mut in_members = false;
    let mut brace_depth = 0usize;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("members") && trimmed.contains('[') {
            in_members = true;
            continue;
        }
        if in_members {
            if trimmed.contains('[') {
                brace_depth += trimmed.matches('[').count();
            }
            if trimmed.contains(']') {
                brace_depth = brace_depth.saturating_sub(trimmed.matches(']').count());
                if brace_depth == 0 && trimmed.ends_with(']') {
                    break;
                }
            }
            if trimmed.starts_with('"') || trimmed.starts_with("  \"") {
                let path_str = trimmed.trim().trim_matches(',').trim_matches('"');
                let cargo_path = root.join(path_str).join("Cargo.toml");
                if cargo_path.exists() {
                    let cargo_content = read_cargo_toml(&cargo_path);
                    let name = cargo_content
                        .lines()
                        .find(|l| l.trim().starts_with("name"))
                        .map(|l| {
                            l.trim()
                                .split('=')
                                .nth(1)
                                .unwrap_or("")
                                .trim()
                                .trim_matches('"')
                                .to_string()
                        })
                        .unwrap_or_default();
                    if !name.is_empty() {
                        members.push((name, cargo_path));
                    }
                }
            }
        }
    }
    members
}

fn extract_path_deps(cargo_content: &str, crate_path: &Path) -> Vec<(String, PathBuf)> {
    let mut deps = Vec::new();
    let mut in_deps = false;

    for line in cargo_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("[dependencies]") {
            in_deps = true;
            continue;
        }
        if in_deps {
            if trimmed.starts_with('[') && !trimmed.starts_with("[dependencies]") {
                break;
            }
            if let Some(eq_pos) = trimmed.find('=') {
                let name = trimmed[..eq_pos].trim().to_string();
                let rest = trimmed[eq_pos + 1..].trim();
                if rest.contains("path =") {
                    let path_val = rest
                        .trim_matches('{')
                        .trim_matches('}')
                        .split(',')
                        .find_map(|part| {
                            let p = part.trim();
                            p.strip_prefix("path =").map(|v| v.trim().trim_matches('"'))
                        })
                        .unwrap_or("");
                    let dep_path = if path_val.starts_with('/') {
                        PathBuf::from(path_val)
                    } else {
                        crate_path
                            .parent()
                            .unwrap()
                            .join(path_val)
                            .canonicalize()
                            .unwrap_or_else(|_| crate_path.parent().unwrap().join(path_val))
                    };
                    deps.push((name, dep_path));
                }
            }
        }
    }
    deps
}

fn allowed_set<'a>(allowed: &'a [&'a str]) -> HashSet<&'a str> {
    allowed.iter().copied().collect()
}

#[test]
fn test_workspace_dependency_edges() {
    let root = workspace_root();
    let members = workspace_members(&root);
    let rules = load_rules();

    let member_names: HashSet<String> = members.iter().map(|(n, _)| n.clone()).collect();

    // Known violations that require type movement to fix (deferred to owning batches).
    // These are architecturally wrong but cannot be cleanly removed without moving types
    // between crates. No NEW violations may be added without approval.
    // Batch 3/6:  chatbot-cli → chatbot-core  (needs runtime to expose Agent types)
    // Batch 13:   chatbot-cli → chatbot-protocol (needs runtime to expose MCP types)
    // Batch 10:   chatbot-core → chatbot-tools (needs types moved into core or rules updated)
    // Batch 11:   chatbot-core → chatbot-safety (needs types moved into core or rules updated)
    fn is_known_violation(src: &str, dep: &str) -> bool {
        matches!(
            (src, dep),
            ("chatbot-cli", "chatbot-core")
                | ("chatbot-cli", "chatbot-protocol")
                | ("chatbot-core", "chatbot-tools")
                | ("chatbot-core", "chatbot-safety")
        )
    }

    let mut errors: Vec<String> = Vec::new();

    for (crate_name, cargo_path) in &members {
        let content = read_cargo_toml(cargo_path);
        let path_deps = extract_path_deps(&content, cargo_path);

        let rule = match rules.get(crate_name.as_str()) {
            Some(r) => r,
            None => continue,
        };

        let allowed = allowed_set(&rule.allowed);

        for (dep_name, _) in &path_deps {
            // Skip non-workspace deps
            if !member_names.contains(dep_name) {
                continue;
            }

            // Skip known violations that require type movement (deferred to future batches)
            if is_known_violation(crate_name, dep_name) {
                continue;
            }

            // Check if dep is in the allowed list
            if !rule.allowed.is_empty()
                && !allowed.contains(dep_name.as_str())
                && !rule.forbidden.contains(&dep_name.as_str())
            {
                errors.push(format!(
                    "{} → {}: not in allowed list (allowed: {:?})",
                    crate_name, dep_name, rule.allowed
                ));
            }

            // Check if dep is forbidden
            if rule.forbidden.contains(&dep_name.as_str()) {
                // But also check if it's in the allowed list (allowed takes precedence)
                if !allowed.contains(dep_name.as_str()) {
                    errors.push(format!(
                        "{} → {}: FORBIDDEN dependency (forbidden list: {:?})",
                        crate_name, dep_name, rule.forbidden
                    ));
                }
            }
        }

        // Check for missing required deps? (No, the allowed list is "may depend on", not "must depend on")
    }

    if !errors.is_empty() {
        panic!(
            "Workspace dependency edge violations:\n  {}\n\nFix by removing forbidden deps from Cargo.toml or adding missing allowed deps.",
            errors.join("\n  ")
        );
    }
}

#[test]
fn test_no_unknown_path_deps() {
    let root = workspace_root();
    let members = workspace_members(&root);

    let member_names: HashSet<String> = members.iter().map(|(n, _)| n.clone()).collect();

    for (crate_name, cargo_path) in &members {
        let content = read_cargo_toml(cargo_path);
        let path_deps = extract_path_deps(&content, cargo_path);

        for (dep_name, _) in &path_deps {
            if !member_names.contains(dep_name) && dep_name != "chatbot-models" {
                panic!(
                    "{} depends on '{}' which is not a workspace member",
                    crate_name, dep_name
                );
            }
        }
    }
}
