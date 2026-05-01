use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[cfg(feature = "syn")]
use syn::{parse_file, Item, ItemEnum, ItemFn, ItemImpl, ItemMod, ItemStruct, ItemTrait, ItemUse};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Function,
    Struct,
    Enum,
    Class,
    Module,
    Trait,
    Impl,
    Method,
    Field,
    Import,
    Export,
    Constant,
    Variable,
    Type,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolIndex {
    pub symbols: Vec<Symbol>,
    pub by_file: HashMap<PathBuf, Vec<Symbol>>,
    pub by_kind: HashMap<SymbolKind, Vec<Symbol>>,
}

impl SymbolIndex {
    pub fn new() -> Self {
        Self {
            symbols: Vec::new(),
            by_file: HashMap::new(),
            by_kind: HashMap::new(),
        }
    }

    pub fn add_symbol(&mut self, symbol: Symbol) {
        // Add to main list
        self.symbols.push(symbol.clone());

        // Index by file
        self.by_file
            .entry(symbol.file.clone())
            .or_default()
            .push(symbol.clone());

        // Index by kind
        self.by_kind
            .entry(symbol.kind.clone())
            .or_default()
            .push(symbol);
    }

    pub fn get_in_file(&self, file: &Path) -> Option<&Vec<Symbol>> {
        self.by_file.get(file)
    }

    pub fn get_by_kind(&self, kind: &SymbolKind) -> Option<&Vec<Symbol>> {
        self.by_kind.get(kind)
    }

    pub fn search(&self, query: &str) -> Vec<&Symbol> {
        let query_lower = query.to_lowercase();
        self.symbols
            .iter()
            .filter(|s| s.name.to_lowercase().contains(&query_lower))
            .collect()
    }
}

impl Default for SymbolIndex {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SymbolExtractor;

impl SymbolExtractor {
    pub fn extract_from_file(path: &Path) -> Vec<Symbol> {
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return Vec::new(),
        };

        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "rs" => Self::extract_rust_symbols(&content, path),
            "ts" | "tsx" | "js" | "jsx" => Self::extract_ts_symbols(&content, path),
            "py" => Self::extract_python_symbols(&content, path),
            "go" => Self::extract_go_symbols(&content, path),
            "java" => Self::extract_java_symbols(&content, path),
            _ => Vec::new(),
        }
    }

    fn extract_rust_symbols(content: &str, file: &Path) -> Vec<Symbol> {
        // Try syn parsing first if available
        #[cfg(feature = "syn")]
        {
            let symbols = Self::extract_rust_symbols_syn(content, file);
            if !symbols.is_empty() {
                return symbols;
            }
        }
        // Fall back to heuristic parsing
        Self::extract_rust_symbols_heuristic(content, file)
    }

    fn extract_rust_symbols_heuristic(content: &str, file: &Path) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Function: fn name(
            if trimmed.starts_with("fn ") {
                if let Some(name) = Self::extract_rust_fn_name(trimmed) {
                    let end_line = Self::find_rust_block_end(&lines, i, '{', '}');
                    symbols.push(Symbol {
                        name,
                        kind: SymbolKind::Function,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line,
                    });
                }
            }

            // Struct: struct Name
            if trimmed.starts_with("struct ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let end_line = Self::find_rust_block_end(&lines, i, '{', '}');
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Struct,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line,
                    });
                }
            }

            // Enum: enum Name
            if trimmed.starts_with("enum ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Enum,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Impl: impl Name
            if trimmed.starts_with("impl ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: format!("impl {}", name),
                        kind: SymbolKind::Impl,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Trait: trait Name
            if trimmed.starts_with("trait ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Trait,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Module: mod name
            if trimmed.starts_with("mod ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let name = name.trim_end_matches(';');
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Module,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Use statements
            if let Some(stripped) = trimmed.strip_prefix("use ") {
                symbols.push(Symbol {
                    name: stripped.to_string(),
                    kind: SymbolKind::Import,
                    file: file.to_path_buf(),
                    line: i + 1,
                    column: 0,
                    end_line: i + 1,
                });
            }
        }

        symbols
    }

    fn extract_rust_fn_name(line: &str) -> Option<String> {
        let after_fn = line.strip_prefix("fn ")?;
        let name = after_fn.split('(').next()?.split('<').next()?.trim();
        if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        }
    }

    fn find_rust_block_end(lines: &[&str], start: usize, open: char, close: char) -> usize {
        let mut depth = 0;
        for (i, line) in lines.iter().enumerate().skip(start) {
            for c in line.chars() {
                if c == open {
                    depth += 1;
                } else if c == close {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
            }
        }
        start + 1
    }

    #[cfg(feature = "syn")]
    fn extract_rust_symbols_syn(content: &str, file: &Path) -> Vec<Symbol> {
        use syn::parse_file;

        let mut symbols = Vec::new();

        match parse_file(content) {
            Ok(ast) => {
                for item in ast.items {
                    match item {
                        Item::Fn(item_fn) => {
                            let ident = item_fn.sig.ident.clone();
                            symbols.push(Symbol {
                                name: ident.to_string(),
                                kind: SymbolKind::Function,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Struct(item_struct) => {
                            let ident = item_struct.ident.clone();
                            symbols.push(Symbol {
                                name: ident.to_string(),
                                kind: SymbolKind::Struct,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Enum(item_enum) => {
                            let ident = item_enum.ident.clone();
                            symbols.push(Symbol {
                                name: ident.to_string(),
                                kind: SymbolKind::Enum,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Impl(_) => {
                            symbols.push(Symbol {
                                name: "impl".to_string(),
                                kind: SymbolKind::Impl,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Trait(item_trait) => {
                            let ident = item_trait.ident.clone();
                            symbols.push(Symbol {
                                name: ident.to_string(),
                                kind: SymbolKind::Trait,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Mod(item_mod) => {
                            let ident = item_mod.ident.clone();
                            symbols.push(Symbol {
                                name: ident.to_string(),
                                kind: SymbolKind::Module,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        Item::Use(_) => {
                            symbols.push(Symbol {
                                name: "use".to_string(),
                                kind: SymbolKind::Import,
                                file: file.to_path_buf(),
                                line: 0,
                                column: 0,
                                end_line: 0,
                            });
                        }
                        _ => {}
                    }
                }
            }
            Err(_) => {}
        }

        symbols
    }
    fn extract_ts_symbols(content: &str, file: &Path) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Function: function name(
            if trimmed.starts_with("function ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let name = name.split('(').next().unwrap_or(name).trim();
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Arrow function: const name = (
            if trimmed.starts_with("const ") && trimmed.contains("=>") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let name = name.split('=').next().unwrap_or(name).trim();
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Class: class Name
            if trimmed.starts_with("class ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Class,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Interface: interface Name
            if trimmed.starts_with("interface ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Type,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Export
            if trimmed.starts_with("export ") && trimmed.contains("function ") {
                if let Some(name) = trimmed.split("function ").nth(1) {
                    let name = name.split('(').next().unwrap_or(name).to_string();
                    symbols.push(Symbol {
                        name,
                        kind: SymbolKind::Export,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }
        }

        symbols
    }

    fn extract_python_symbols(content: &str, file: &Path) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Function: def name(
            if trimmed.starts_with("def ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let name = name.split('(').next().unwrap_or(name).trim();
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Function,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Class: class Name:
            if trimmed.starts_with("class ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    let name = name.trim_end_matches(':');
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Class,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Import
            if trimmed.starts_with("import ") || trimmed.starts_with("from ") {
                symbols.push(Symbol {
                    name: trimmed.to_string(),
                    kind: SymbolKind::Import,
                    file: file.to_path_buf(),
                    line: i + 1,
                    column: 0,
                    end_line: i + 1,
                });
            }
        }

        symbols
    }

    fn extract_go_symbols(content: &str, file: &Path) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Function: func name(
            if trimmed.starts_with("func ") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 2 {
                    let name = if parts[1].contains('(') {
                        parts[1].split('(').next().unwrap_or(parts[1])
                    } else {
                        parts[1]
                    };
                    if !name.is_empty()
                        && name
                            .chars()
                            .next()
                            .map(|c| c.is_uppercase())
                            .unwrap_or(false)
                    {
                        symbols.push(Symbol {
                            name: name.to_string(),
                            kind: SymbolKind::Function,
                            file: file.to_path_buf(),
                            line: i + 1,
                            column: 0,
                            end_line: i + 1,
                        });
                    }
                }
            }

            // Type: type Name struct
            if trimmed.starts_with("type ") {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if parts.len() >= 3 && parts[2] == "struct" {
                    symbols.push(Symbol {
                        name: parts[1].to_string(),
                        kind: SymbolKind::Struct,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Import
            if trimmed.starts_with("import ") {
                symbols.push(Symbol {
                    name: trimmed.to_string(),
                    kind: SymbolKind::Import,
                    file: file.to_path_buf(),
                    line: i + 1,
                    column: 0,
                    end_line: i + 1,
                });
            }
        }

        symbols
    }

    fn extract_java_symbols(content: &str, file: &Path) -> Vec<Symbol> {
        let mut symbols = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();

            // Method: public/private/protected void name(
            if (trimmed.starts_with("public ")
                || trimmed.starts_with("private ")
                || trimmed.starts_with("protected "))
                && (trimmed.contains(" void ")
                    || trimmed.contains(" String ")
                    || trimmed.contains(" int ")
                    || trimmed.contains(" boolean "))
            {
                if let Some(name) = Self::extract_java_method_name(trimmed) {
                    symbols.push(Symbol {
                        name,
                        kind: SymbolKind::Method,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Class: public class Name
            if trimmed.starts_with("class ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Class,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }

            // Interface: public interface Name
            if trimmed.starts_with("interface ") {
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    symbols.push(Symbol {
                        name: name.to_string(),
                        kind: SymbolKind::Type,
                        file: file.to_path_buf(),
                        line: i + 1,
                        column: 0,
                        end_line: i + 1,
                    });
                }
            }
        }

        symbols
    }

    fn extract_java_method_name(line: &str) -> Option<String> {
        let paren_idx = line.find('(')?;
        let before_paren = &line[..paren_idx];
        let name = before_paren.split_whitespace().last()?;
        Some(name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_symbol_index_new() {
        let index = SymbolIndex::new();
        assert!(index.symbols.is_empty());
    }

    #[test]
    fn test_symbol_index_add() {
        let mut index = SymbolIndex::new();
        let symbol = Symbol {
            name: "test".to_string(),
            kind: SymbolKind::Function,
            file: PathBuf::from("test.rs"),
            line: 1,
            column: 0,
            end_line: 1,
        };
        index.add_symbol(symbol);
        assert_eq!(index.symbols.len(), 1);
    }

    #[test]
    fn test_symbol_search() {
        let mut index = SymbolIndex::new();
        index.add_symbol(Symbol {
            name: "my_function".to_string(),
            kind: SymbolKind::Function,
            file: PathBuf::from("test.rs"),
            line: 1,
            column: 0,
            end_line: 1,
        });
        let results = index.search("function");
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn test_extract_rust_symbols() {
        let content = r#"
fn main() {
    println!("Hello");
}

struct MyStruct {
    field: i32,
}

impl MyStruct {
    fn new() -> Self {
        Self { field: 0 }
    }
}
"#;
        let symbols = SymbolExtractor::extract_rust_symbols(content, Path::new("test.rs"));
        assert!(symbols
            .iter()
            .any(|s| s.name == "main" && s.kind == SymbolKind::Function));
        assert!(symbols
            .iter()
            .any(|s| s.name == "MyStruct" && s.kind == SymbolKind::Struct));
        assert!(symbols.iter().any(|s| s.kind == SymbolKind::Impl));
    }

    #[test]
    fn test_extract_python_symbols() {
        let content = "def my_function():\n    pass\n\nclass MyClass:\n    def __init__(self):\n        pass\n";
        let symbols = SymbolExtractor::extract_python_symbols(content, Path::new("test.py"));
        assert!(symbols
            .iter()
            .any(|s| s.name == "my_function" && s.kind == SymbolKind::Function));
        assert!(symbols
            .iter()
            .any(|s| s.name == "MyClass" && s.kind == SymbolKind::Class));
    }

    #[test]
    fn test_extract_ts_symbols() {
        let content =
            "function myFunction() {\n    return 1;\n}\n\nclass MyClass {\n    name: string;\n}\n";
        let symbols = SymbolExtractor::extract_ts_symbols(content, Path::new("test.ts"));
        assert!(symbols
            .iter()
            .any(|s| s.name == "myFunction" && s.kind == SymbolKind::Function));
        assert!(symbols
            .iter()
            .any(|s| s.name == "MyClass" && s.kind == SymbolKind::Class));
    }
}
