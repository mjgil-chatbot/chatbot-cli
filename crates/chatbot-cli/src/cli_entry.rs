use clap::CommandFactory;
use clap::{Args, Parser, Subcommand};
use clap_complete::Shell;
use std::io;

#[derive(Debug, Parser)]
#[command(name = "chatbot", version, about = "Unified provider coding agent CLI")]
struct Cli {
    #[arg(value_name = "PROMPT")]
    prompt: Option<String>,

    /// Launch the interactive TUI.
    #[arg(long)]
    tui: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start ACP stdio protocol mode.
    Acp,
    /// Generate shell completions.
    Completions(CompletionsArgs),
    Doctor,
    /// Run a headless task.
    #[command(alias = "exec")]
    Run(RunArgs),
    /// Generate a plan.
    Plan(PlanArgs),
    /// Manage configuration.
    Config(ConfigCommand),
    /// Start interactive TUI (default subcommand).
    Chat,
    /// Session management.
    Session,
    /// Provider management.
    Provider,
    /// Authentication commands.
    Auth,
    /// MCP server management.
    Mcp,
    /// System commands.
    System,
    /// Review code changes.
    Review,
    /// Implement a plan.
    Implement,
}

#[derive(Debug, Args)]
struct CompletionsArgs {
    /// Shell to generate completions for.
    #[arg(value_name = "SHELL", short, long)]
    shell: Shell,
}

#[derive(Debug, Args)]
struct RunArgs {
    #[arg(value_name = "PROMPT")]
    prompt: String,

    #[arg(long, value_name = "FORMAT")]
    output: Option<String>,

    #[arg(long, value_name = "SESSION_ID")]
    session_id: Option<String>,

    #[arg(long, value_name = "MODEL")]
    model: Option<String>,

    #[arg(long)]
    resume: bool,

    #[arg(long)]
    last: bool,

    /// Additional directory containing skill folders.
    #[arg(long = "skill-root", value_name = "DIRECTORY")]
    skill_roots: Vec<std::path::PathBuf>,

    /// Skill to activate. Can also be selected with $name in the prompt.
    #[arg(long = "skill", value_name = "NAME")]
    skills: Vec<String>,

    /// Authorize a named project workflow executable for this run (full-access profile).
    #[arg(long, value_name = "NAME")]
    allow_workflow: Option<String>,

    #[arg(long, hide = true)]
    skill_query: Option<String>,
}

#[derive(Debug, Args)]
struct PlanArgs {
    #[arg(value_name = "PROMPT")]
    prompt: String,

    #[arg(long, value_name = "FILE")]
    output_file: Option<String>,
}

#[derive(Debug, Args)]
struct ConfigCommand {
    #[command(subcommand)]
    command: ConfigSubcommand,
}

#[derive(Debug, Subcommand)]
enum ConfigSubcommand {
    #[command(name = "minimax")]
    MiniMax,
}

pub fn run_cli() -> i32 {
    let cli = Cli::parse();

    if cli.tui {
        return match chatbot_tui::run_tui() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("TUI error: {}", e);
                1
            }
        };
    }

    match cli.command {
        Some(Command::Acp) => crate::acp::execute_acp(),
        Some(Command::Completions(args)) => {
            generate_completions(&args.shell);
            0
        }
        Some(Command::Doctor) => {
            let mut doctor = crate::doctor::Doctor::new();
            doctor.run();
            doctor.print_results();
            if doctor.fail_count() > 0 {
                1
            } else {
                0
            }
        }
        Some(Command::Run(args)) => crate::run::execute_run_with_skills(
            &args.prompt,
            args.output,
            args.session_id,
            args.model,
            args.resume,
            args.last,
            crate::run_context::SkillOptions {
                roots: args.skill_roots,
                names: args.skills,
                query: args.skill_query,
                authorized_workflow: args.allow_workflow,
            },
        ),
        Some(Command::Plan(args)) => {
            crate::plan::execute_plan(&args.prompt, args.output_file.as_deref())
        }
        Some(Command::Config(config)) => match config.command {
            ConfigSubcommand::MiniMax => configure_minimax(),
        },
        Some(Command::Chat) => {
            // Default interactive mode
            match chatbot_tui::run_tui() {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("TUI error: {}", e);
                    1
                }
            }
        }
        Some(Command::Session) => {
            // Session management
            eprintln!("Session management not yet implemented");
            1
        }
        Some(Command::Provider) => {
            // Provider management
            eprintln!("Provider management not yet implemented");
            1
        }
        Some(Command::Auth) => {
            // Authentication commands
            eprintln!("Authentication commands not yet implemented");
            1
        }
        Some(Command::Mcp) => {
            // MCP server management
            eprintln!("MCP server management not yet implemented");
            1
        }
        Some(Command::System) => {
            // System commands
            eprintln!("System commands not yet implemented");
            1
        }
        Some(Command::Review) => {
            // Review code changes
            eprintln!("Review not yet implemented");
            1
        }
        Some(Command::Implement) => {
            // Implement a plan
            eprintln!("Implement not yet implemented");
            1
        }
        None => match cli.prompt {
            Some(prompt) => crate::run::execute_run(&prompt, None, None, None, false, false),
            None => {
                eprintln!("No command or prompt provided. Use --help for usage.");
                1
            }
        },
    }
}

fn generate_completions(shell: &Shell) {
    let mut cmd = Cli::command();
    let name = cmd.get_name().to_string();
    clap_complete::generate(*shell, &mut cmd, name, &mut io::stdout());
}

fn configure_minimax() -> i32 {
    match crate::config::Config::load() {
        Ok(mut config) => {
            config.apply_minimax_preset();
            match config.save_to_project_config() {
                Ok(()) => {
                    println!(
                        "Configured MiniMax provider '{}' with default model '{}'.",
                        crate::config::MINIMAX_PROVIDER_NAME,
                        crate::config::MINIMAX_DEFAULT_MODEL
                    );
                    println!(
                        "Expected API key environment variable: {}",
                        crate::config::MINIMAX_ENV_KEY
                    );
                    println!("Saved preset to .chatbot/config.toml in the current repository.");
                    0
                }
                Err(e) => {
                    eprintln!("Failed to save MiniMax config: {}", e);
                    1
                }
            }
        }
        Err(e) => {
            eprintln!(
                "Failed to load config before applying MiniMax preset: {}",
                e
            );
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parse_completions_bash() {
        let cli = Cli::parse_from(["chatbot", "completions", "--shell", "bash"]);
        match cli.command {
            Some(Command::Completions(args)) => {
                assert_eq!(args.shell, Shell::Bash);
            }
            _ => panic!("Expected Completions command"),
        }
    }

    #[test]
    fn test_cli_parse_completions_zsh() {
        let cli = Cli::parse_from(["chatbot", "completions", "--shell", "zsh"]);
        match cli.command {
            Some(Command::Completions(args)) => {
                assert_eq!(args.shell, Shell::Zsh);
            }
            _ => panic!("Expected Completions command"),
        }
    }

    #[test]
    fn test_cli_parse_completions_fish() {
        let cli = Cli::parse_from(["chatbot", "completions", "--shell", "fish"]);
        match cli.command {
            Some(Command::Completions(args)) => {
                assert_eq!(args.shell, Shell::Fish);
            }
            _ => panic!("Expected Completions command"),
        }
    }

    #[test]
    fn test_cli_parse_completions_pwsh() {
        let cli = Cli::parse_from(["chatbot", "completions", "--shell", "powershell"]);
        match cli.command {
            Some(Command::Completions(args)) => {
                assert_eq!(args.shell, Shell::PowerShell);
            }
            _ => panic!("Expected Completions command"),
        }
    }

    #[test]
    fn test_cli_parse_completions_elvish() {
        let cli = Cli::parse_from(["chatbot", "completions", "--shell", "elvish"]);
        match cli.command {
            Some(Command::Completions(args)) => {
                assert_eq!(args.shell, Shell::Elvish);
            }
            _ => panic!("Expected Completions command"),
        }
    }

    #[test]
    fn test_cli_parse_run() {
        let cli = Cli::parse_from(["chatbot", "run", "hello"]);
        match cli.command {
            Some(Command::Run(args)) => {
                assert_eq!(args.prompt, "hello");
                assert!(args.output.is_none());
                assert!(args.session_id.is_none());
                assert!(!args.resume);
                assert!(!args.last);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_exec_alias_supports_headless_resume_and_skill_options() {
        let cli = Cli::try_parse_from([
            "chatbot",
            "exec",
            "--session-id",
            "session-123",
            "--resume",
            "--skill",
            "fixture-workflow",
            "--skill-root",
            "extra skills",
            "--allow-workflow",
            "fixture-workflow",
            "continue",
        ])
        .unwrap();
        let Some(Command::Run(args)) = cli.command else {
            panic!("exec should resolve to the headless run command");
        };
        assert_eq!(args.session_id.as_deref(), Some("session-123"));
        assert!(args.resume);
        assert_eq!(args.skills, ["fixture-workflow"]);
        assert_eq!(args.skill_roots, [std::path::PathBuf::from("extra skills")]);
        assert_eq!(args.allow_workflow.as_deref(), Some("fixture-workflow"));
        assert_eq!(args.prompt, "continue");
    }

    #[test]
    fn test_cli_parse_run_resume() {
        let cli = Cli::parse_from([
            "chatbot",
            "run",
            "continue session",
            "--session-id",
            "sess-123",
            "--resume",
        ]);
        match cli.command {
            Some(Command::Run(args)) => {
                assert_eq!(args.session_id.as_deref(), Some("sess-123"));
                assert!(args.resume);
                assert!(!args.last);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_cli_parse_run_last() {
        let cli = Cli::parse_from(["chatbot", "run", "continue session", "--last"]);
        match cli.command {
            Some(Command::Run(args)) => {
                assert!(args.last);
                assert!(!args.resume);
                assert!(args.session_id.is_none());
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_cli_parse_doctor() {
        let cli = Cli::parse_from(["chatbot", "doctor"]);
        match cli.command {
            Some(Command::Doctor) => {}
            _ => panic!("Expected Doctor command"),
        }
    }

    #[test]
    fn test_cli_parse_prompt() {
        let cli = Cli::parse_from(["chatbot", "hello world"]);
        assert_eq!(cli.prompt, Some("hello world".to_string()));
    }
}
