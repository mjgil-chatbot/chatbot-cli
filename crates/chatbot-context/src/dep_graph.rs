use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyGraph {
    pub nodes: Vec<ModuleNode>,
    pub edges: Vec<DependencyEdge>,
    pub by_file: HashMap<PathBuf, Vec<usize>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleNode {
    pub id: usize,
    pub name: String,
    pub file: PathBuf,
    pub kind: ModuleKind,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ModuleKind {
    Module,
    Package,
    File,
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyEdge {
    pub from: usize,
    pub to: usize,
    pub kind: DependencyKind,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DependencyKind {
    Import,
    Use,
    Require,
    Include,
    Reference,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            by_file: HashMap::new(),
        }
    }

    pub fn add_node(
        &mut self,
        name: String,
        file: PathBuf,
        kind: ModuleKind,
        language: String,
    ) -> usize {
        let id = self.nodes.len();
        self.nodes.push(ModuleNode {
            id,
            name,
            file: file.clone(),
            kind,
            language,
        });
        self.by_file.entry(file).or_default().push(id);
        id
    }

    pub fn add_edge(&mut self, from: usize, to: usize, kind: DependencyKind, line: usize) {
        self.edges.push(DependencyEdge {
            from,
            to,
            kind,
            line,
        });
    }

    pub fn get_file_nodes(&self, file: &PathBuf) -> Option<&Vec<usize>> {
        self.by_file.get(file)
    }

    pub fn get_outgoing_edges(&self, node_id: usize) -> Vec<&DependencyEdge> {
        self.edges.iter().filter(|e| e.from == node_id).collect()
    }

    pub fn get_incoming_edges(&self, node_id: usize) -> Vec<&DependencyEdge> {
        self.edges.iter().filter(|e| e.to == node_id).collect()
    }

    pub fn get_module_dependencies(&self, node_id: usize) -> Vec<&ModuleNode> {
        self.get_outgoing_edges(node_id)
            .iter()
            .filter_map(|e| self.nodes.get(e.to))
            .collect()
    }
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

pub struct DependencyExtractor;

impl DependencyExtractor {
    pub fn extract_from_file(path: &PathBuf, content: &str) -> Vec<DependencyEdge> {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "rs" => Self::extract_rust_imports(content, path),
            "ts" | "tsx" | "js" | "jsx" => Self::extract_ts_imports(content, path),
            "py" => Self::extract_python_imports(content, path),
            "go" => Self::extract_go_imports(content, path),
            _ => Vec::new(),
        }
    }

    fn extract_rust_imports(content: &str, _file: &PathBuf) -> Vec<DependencyEdge> {
        let mut edges = Vec::new();
        let lines: Vec<&str> = content.lines().collect();
        let mut node_id = 0;

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // use crate::path::to::module;
            if trimmed.starts_with("use ") {
                if let Some(path_start) = trimmed.strip_prefix("use ") {
                    let path = path_start.trim_end_matches(';');
                    let _module_name = Self::rust_module_name(path);
                    edges.push(DependencyEdge {
                        from: 0, // root node for file
                        to: node_id,
                        kind: DependencyKind::Use,
                        line: i + 1,
                    });
                    node_id += 1;
                }
            }

            // extern crate name;
            if trimmed.starts_with("extern crate ") {
                if let Some(name_start) = trimmed.strip_prefix("extern crate ") {
                    let _name = name_start
                        .trim_end_matches(';')
                        .split_whitespace()
                        .next()
                        .unwrap_or(name_start);
                    edges.push(DependencyEdge {
                        from: 0,
                        to: node_id,
                        kind: DependencyKind::Import,
                        line: i + 1,
                    });
                    node_id += 1;
                }
            }
        }

        edges
    }

    fn rust_module_name(path: &str) -> String {
        path.split("::").last().unwrap_or(path).to_string()
    }

    fn extract_ts_imports(content: &str, _file: &PathBuf) -> Vec<DependencyEdge> {
        let mut edges = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // import x from 'path'
            // import { x } from 'path'
            // import * as x from 'path'
            if trimmed.starts_with("import ") {
                if let Some(_from_pos) = trimmed.find(" from ") {
                    if let Some(quote_start) = trimmed.find('\'') {
                        if let Some(quote_end) = trimmed[quote_start + 1..].find('\'') {
                            let module = &trimmed[quote_start + 1..quote_start + 1 + quote_end];
                            if !module.starts_with('.') && !module.starts_with('/') {
                                edges.push(DependencyEdge {
                                    from: 0,
                                    to: 0,
                                    kind: DependencyKind::Import,
                                    line: i + 1,
                                });
                            }
                        }
                    }
                }
            }

            // require('path')
            if trimmed.starts_with("require(") {
                if let Some(quote_start) = trimmed.find('\'') {
                    if let Some(quote_end) = trimmed[quote_start + 1..].find('\'') {
                        let module = &trimmed[quote_start + 1..quote_start + 1 + quote_end];
                        if !module.starts_with('.') && !module.starts_with('/') {
                            edges.push(DependencyEdge {
                                from: 0,
                                to: 0,
                                kind: DependencyKind::Require,
                                line: i + 1,
                            });
                        }
                    }
                }
            }
        }

        edges
    }

    fn extract_python_imports(content: &str, _file: &PathBuf) -> Vec<DependencyEdge> {
        let mut edges = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // import module
            if trimmed.starts_with("import ") {
                let module = trimmed
                    .strip_prefix("import ")
                    .unwrap_or("")
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if !module.is_empty() {
                    edges.push(DependencyEdge {
                        from: 0,
                        to: 0,
                        kind: DependencyKind::Import,
                        line: i + 1,
                    });
                }
            }

            // from module import name
            if trimmed.starts_with("from ") {
                if let Some(from_part) = trimmed.strip_prefix("from ") {
                    let module = from_part.split_whitespace().next().unwrap_or("");
                    if !module.is_empty() {
                        edges.push(DependencyEdge {
                            from: 0,
                            to: 0,
                            kind: DependencyKind::Import,
                            line: i + 1,
                        });
                    }
                }
            }
        }

        edges
    }

    fn extract_go_imports(content: &str, _file: &PathBuf) -> Vec<DependencyEdge> {
        let mut edges = Vec::new();
        let _in_import_block = false;

        for (i, line) in content.lines().enumerate() {
            let trimmed = line.trim();

            if trimmed == "import (" {
                continue;
            }
            if trimmed == ")" {
                continue;
            }

            // import "path"
            if trimmed.starts_with("import \"") {
                if let Some(end) = trimmed.find("\"") {
                    if let Some(_path) = trimmed.get(7..end) {
                        edges.push(DependencyEdge {
                            from: 0,
                            to: 0,
                            kind: DependencyKind::Import,
                            line: i + 1,
                        });
                    }
                }
            }
        }

        edges
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dependency_graph_new() {
        let graph = DependencyGraph::new();
        assert!(graph.nodes.is_empty());
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn test_add_node() {
        let mut graph = DependencyGraph::new();
        let id = graph.add_node(
            "test_module".to_string(),
            PathBuf::from("src/test.rs"),
            ModuleKind::Module,
            "rust".to_string(),
        );
        assert_eq!(id, 0);
        assert_eq!(graph.nodes.len(), 1);
    }

    #[test]
    fn test_add_edge() {
        let mut graph = DependencyGraph::new();
        graph.add_node(
            "module1".to_string(),
            PathBuf::from("src/a.rs"),
            ModuleKind::Module,
            "rust".to_string(),
        );
        graph.add_node(
            "module2".to_string(),
            PathBuf::from("src/b.rs"),
            ModuleKind::Module,
            "rust".to_string(),
        );
        graph.add_edge(0, 1, DependencyKind::Import, 10);

        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].from, 0);
        assert_eq!(graph.edges[0].to, 1);
    }

    #[test]
    fn test_extract_rust_imports() {
        let content = r#"
use std::collections::HashMap;
use crate::module::Thing;

extern crate serde;
"#;
        let edges = DependencyExtractor::extract_rust_imports(content, &PathBuf::from("test.rs"));
        assert!(edges.len() >= 2);
    }

    #[test]
    fn test_extract_python_imports() {
        let content = r#"
import os
import sys
from typing import List
"#;
        let edges = DependencyExtractor::extract_python_imports(content, &PathBuf::from("test.py"));
        assert!(edges.len() >= 2);
    }

    #[test]
    fn test_extract_go_imports() {
        let content = r#"
package main

import "fmt"
import "os"
"#;
        let edges = DependencyExtractor::extract_go_imports(content, &PathBuf::from("main.go"));
        assert!(edges.len() >= 2);
    }

    #[test]
    fn test_module_kind_serialization() {
        let kinds = vec![
            ModuleKind::Module,
            ModuleKind::Package,
            ModuleKind::File,
            ModuleKind::External,
        ];
        for kind in kinds {
            let json = serde_json::to_string(&kind).unwrap();
            assert!(!json.is_empty());
        }
    }

    #[test]
    fn test_dependency_kind_serialization() {
        let kinds = vec![
            DependencyKind::Import,
            DependencyKind::Use,
            DependencyKind::Require,
            DependencyKind::Include,
            DependencyKind::Reference,
        ];
        for kind in kinds {
            let json = serde_json::to_string(&kind).unwrap();
            assert!(!json.is_empty());
        }
    }
}
