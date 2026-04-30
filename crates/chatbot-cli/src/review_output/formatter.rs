use serde_json;
use chrono::Utc;

use crate::review_output::types::*;

pub struct ReviewOutputFormatter;

impl ReviewOutputFormatter {
    pub fn format_github_comment(output: &ReviewOutput) -> String {
        let mut comment = String::new();

        comment.push_str("## 🔍 Code Review Results\n\n");
        comment.push_str(&format!(
            "**Summary:** {} finding(s) | {} critical | {} high | {} medium | {} low | {} info\n\n",
            output.summary.total_findings,
            output.summary.critical,
            output.summary.high,
            output.summary.medium,
            output.summary.low,
            output.summary.info
        ));

        if output.summary.files_changed > 0 {
            comment.push_str(&format!(
                "**Diff Stats:** {} file(s) changed | +{} insertions | -{} deletions\n\n",
                output.summary.files_changed, output.summary.insertions, output.summary.deletions
            ));
        }

        if !output.findings.is_empty() {
            comment.push_str("---\n\n");

            let mut current_file = String::new();
            for finding in &output.findings {
                if let Some(path) = &finding.path {
                    if path != &current_file {
                        comment.push_str(&format!("### 📁 {}\n\n", path));
                        current_file = path.clone();
                    }
                }

                let severity_icon = match finding.severity {
                    FindingSeverity::Critical => "🔴",
                    FindingSeverity::High => "🟠",
                    FindingSeverity::Medium => "🟡",
                    FindingSeverity::Low => "🔵",
                    FindingSeverity::Info => "⚪",
                };

                if let (Some(line), Some(end_line)) = (finding.line, finding.end_line) {
                    comment.push_str(&format!(
                        "{} **Line{}**: {} — {}\n",
                        severity_icon,
                        if line != end_line {
                            format!("s {}-{}", line, end_line)
                        } else {
                            format!(" {}", line)
                        },
                        finding.title,
                        finding.message
                    ));
                } else {
                    comment.push_str(&format!(
                        "{} **{}**: {} — {}\n",
                        severity_icon, finding.severity, finding.title, finding.message
                    ));
                }

                comment.push('\n');
            }
        }

        comment.push_str(&format!(
            "\n---\n*Review generated at {} by chatbot-cli*\n",
            output.metadata.reviewed_at.format("%Y-%m-%d %H:%M:%S UTC")
        ));

        comment
    }

    pub fn format_sarif(output: &ReviewOutput) -> String {
        let sarif = serde_json::json!({
            "version": "2.1.0",
            "$schema": "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json",
            "runs": [{
                "tool": {
                    "driver": {
                        "name": "chatbot-cli",
                        "version": env!("CARGO_PKG_VERSION"),
                        "informationUri": "https://github.com/chatbot-cli/chatbot-cli",
                        "rules": output.findings.iter().filter_map(|f| {
                            f.rule_id.as_ref().map(|rule_id| {
                                serde_json::json!({
                                    "id": rule_id,
                                    "name": rule_id,
                                    "shortDescription": {
                                        "text": &f.title
                                    },
                                    "properties": {
                                        "Severity": format!("{:?}", f.severity)
                                    }
                                })
                            })
                        }).collect::<Vec<_>>()
                    }
                },
                "results": output.findings.iter().map(|f| {
                    let mut locations = Vec::new();
                    if let (Some(path), Some(line)) = (&f.path, &f.line) {
                        let loc = serde_json::json!({
                            "physicalLocation": {
                                "artifactLocation": {
                                    "uri": path
                                },
                                "region": {
                                    "startLine": line,
                                    "startColumn": f.column.unwrap_or(1),
                                    "endLine": f.end_line.unwrap_or(*line),
                                    "endColumn": f.end_column.unwrap_or(1)
                                }
                            }
                        });
                        locations.push(loc);
                    }
                    serde_json::json!({
                        "ruleId": f.rule_id,
                        "level": f.severity.as_sarif_level(),
                        "message": {
                            "text": f.message
                        },
                        "locations": locations
                    })
                }).collect::<Vec<_>>()
            }]
        });

        serde_json::to_string_pretty(&sarif).unwrap_or_default()
    }

    pub fn format_json(output: &ReviewOutput) -> String {
        serde_json::to_string_pretty(output).unwrap_or_default()
    }

    pub fn format_markdown(output: &ReviewOutput) -> String {
        let mut md = String::new();

        md.push_str("# Code Review Results\n\n");

        md.push_str("## Summary\n\n");
        md.push_str(&format!("| Metric | Count |\n|--------|-------|\n"));
        md.push_str(&format!(
            "| Total Findings | {} |\n",
            output.summary.total_findings
        ));
        md.push_str(&format!("| 🔴 Critical | {} |\n", output.summary.critical));
        md.push_str(&format!("| 🟠 High | {} |\n", output.summary.high));
        md.push_str(&format!("| 🟡 Medium | {} |\n", output.summary.medium));
        md.push_str(&format!("| 🔵 Low | {} |\n", output.summary.low));
        md.push_str(&format!("| ⚪ Info | {} |\n", output.summary.info));

        if output.summary.files_changed > 0 {
            md.push('\n');
            md.push_str(&format!(
                "| Files Changed | {} |\n",
                output.summary.files_changed
            ));
            md.push_str(&format!(
                "| Insertions | +{} |\n",
                output.summary.insertions
            ));
            md.push_str(&format!("| Deletions | -{} |\n", output.summary.deletions));
        }

        if !output.findings.is_empty() {
            md.push_str("\n## Findings\n\n");

            for (i, finding) in output.findings.iter().enumerate() {
                let severity_badge = match finding.severity {
                    FindingSeverity::Critical => "🔴 CRITICAL",
                    FindingSeverity::High => "🟠 HIGH",
                    FindingSeverity::Medium => "🟡 MEDIUM",
                    FindingSeverity::Low => "🔵 LOW",
                    FindingSeverity::Info => "⚪ INFO",
                };

                md.push_str(&format!(
                    "### {}. [{}] {}\n\n",
                    i + 1,
                    severity_badge,
                    finding.title
                ));

                if let Some(path) = &finding.path {
                    if let (Some(line), Some(end_line)) = (finding.line, finding.end_line) {
                        md.push_str(&format!(
                            "**Location:** `{}:{}:{}{}`\n\n",
                            path,
                            line,
                            if line != end_line {
                                format!("-{}", end_line)
                            } else {
                                String::new()
                            },
                            if let Some(col) = finding.column {
                                format!(":{}", col)
                            } else {
                                String::new()
                            }
                        ));
                    } else {
                        md.push_str(&format!("**Location:** `{}`\n\n", path));
                    }
                }

                md.push_str(&format!("{}\n\n", finding.message));

                if !finding.categories.is_empty() {
                    md.push_str(&format!(
                        "**Categories:** {}\n\n",
                        finding.categories.join(", ")
                    ));
                }

                md.push_str("---\n\n");
            }
        }

        md.push_str(&format!(
            "\n*Review generated at {} by chatbot-cli*\n",
            output.metadata.reviewed_at.format("%Y-%m-%d %H:%M:%S UTC")
        ));

        md
    }

    pub fn format(output: &ReviewOutput, format: ReviewFormat) -> String {
        match format {
            ReviewFormat::GitHubComment => Self::format_github_comment(output),
            ReviewFormat::GitHubCheck => Self::format_github_comment(output),
            ReviewFormat::Sarif => Self::format_sarif(output),
            ReviewFormat::Json => Self::format_json(output),
            ReviewFormat::Markdown => Self::format_markdown(output),
        }
    }

    pub fn to_github_command(output: &ReviewOutput, _commit_sha: &str) -> Vec<String> {
        let mut commands = Vec::new();

        for finding in &output.findings {
            if let (Some(path), Some(line)) = (&finding.path, &finding.line) {
                let _annotation = format!(
                    "{} {}:{} {}: {}",
                    finding.severity.as_github_annotation_level(),
                    path,
                    line,
                    finding.title,
                    finding.message
                );

                let cmd = format!(
                    "echo '::{} file={},line={},title={}::{}'",
                    finding
                        .severity
                        .as_github_annotation_level()
                        .replace("error", "error")
                        .replace("notice", "notice"),
                    path,
                    line,
                    finding
                        .title
                        .replace(':', " ")
                        .replace('\n', " ")
                        .replace('\r', ""),
                    finding
                        .message
                        .replace('\n', " ")
                        .replace('\r', "")
                        .replace(':', " ")
                );

                commands.push(cmd);
            }
        }

        commands
    }
}