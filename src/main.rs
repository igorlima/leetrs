//! `leetrs` — binary entry point.
//!
//! Parses CLI arguments with Clap and dispatches to the appropriate handler.
//! All heavy lifting (HTTP, TUI, file I/O) lives in the library crate under
//! the [`leetrs::commands`] module.
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use leetrs::{
    commands,
    config::{CONFIG, Config},
    models::{Identifier, Language},
};

#[derive(Parser, Debug)]
#[command(name = "leetrs")]
#[command(about = "A Neovim-integrated LeetCode TUI", long_about = None)]
#[command(version = option_env!("LEETRS_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")))]
struct Cli {
    /// Enable verbose diagnostic logging
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Persistently override the editor command
    #[arg(long, global = true)]
    editor: Option<String>,
    /// Persistently override the default language
    #[arg(long = "language", global = true, id = "config_language")]
    config_language: Option<String>,
    /// Persistently override whether descriptions open alongside code
    #[arg(long, global = true)]
    show_description: Option<bool>,
    /// Persistently override the solutions directory
    #[arg(long, global = true)]
    solutions_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Authenticate with LeetCode
    Auth,
    /// Launch the TUI
    Tui { language: Option<Language> },
    /// Check auth status
    Status,
    /// Pick a problem
    Pick {
        #[arg(value_parser = parse_identifier)]
        identifier: Identifier,
        language: Option<Language>,
        /// Print the problem description to stdout instead of opening the editor
        #[arg(short, long)]
        preview: bool,
        /// Open the problem in default web browser
        #[arg(short, long)]
        browser: bool,
    },
    /// Pick today's LeetCode Problem of the Day
    Daily {
        /// Language for the code template (defaults to config.toml)
        language: Option<Language>,
        /// Print the problem description to stdout instead of opening the editor
        #[arg(short, long)]
        preview: bool,
        /// Open the problem in default web browser
        #[arg(short, long)]
        browser: bool,
    },
    /// Submit a problem to leetcode
    Submit {
        /// The path to your solution file (e.g., 'two_sum.rs')
        file: String,
    },
    /// Test a problem without full submit
    Test {
        /// The path to your solution file (e.g., 'two_sum.rs')
        file: String,
        /// Custom test case input, one argument per line (a literal `\n` outside quotes also separates lines)
        #[arg(short, long, conflicts_with = "cases_file")]
        cases: Option<String>,
        /// Path to a file containing custom test case input
        #[arg(long)]
        cases_file: Option<PathBuf>,
    },
    /// Setup autocomplete for shell
    Completion { shell: commands::Shell },
    /// Clean and invalidate local cache, problem data, and stored credentials
    #[command(alias = "reset")]
    Clean,
    /// Read or persist configuration options
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
}

#[derive(Subcommand, Debug)]
enum ConfigCommands {
    /// Persist one configuration option
    Set { option: String, value: String },
    /// Print the current configuration
    Get,
    /// List all configurable options
    List,
}

/// Parses a CLI identifier argument as either a numeric problem ID or a slug string.
fn parse_identifier(s: &str) -> Result<Identifier, String> {
    if let Ok(num) = s.parse::<u64>() {
        Ok(Identifier::Number(num))
    } else {
        Ok(Identifier::String(s.to_string()))
    }
}

fn apply_config_overrides(mut config: Config, cli: &Cli, persist: bool) -> anyhow::Result<Config> {
    let has_overrides = cli.editor.is_some()
        || cli.config_language.is_some()
        || cli.show_description.is_some()
        || cli.solutions_dir.is_some();
    if let Some(editor) = cli.editor.as_deref() {
        config
            .set_option("editor", editor)
            .map_err(anyhow::Error::msg)?;
    }
    if let Some(language) = &cli.config_language {
        config
            .set_option("language", language)
            .map_err(anyhow::Error::msg)?;
    }
    if let Some(show_description) = cli.show_description {
        config
            .set_option("show_description", &show_description.to_string())
            .map_err(anyhow::Error::msg)?;
    }
    if let Some(solutions_dir) = &cli.solutions_dir {
        config
            .set_option(
                "solutions_dir",
                solutions_dir
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("solutions_dir must be valid UTF-8"))?,
            )
            .map_err(anyhow::Error::msg)?;
    }
    if has_overrides && persist {
        config.save()?;
    }
    Ok(config)
}

fn handle_config_command(command: &ConfigCommands) {
    match command {
        ConfigCommands::Set { option, value } => {
            if let Err(e) = commands::handle_config_set(option, value) {
                eprintln!("❌ {}", e);
            }
        }
        ConfigCommands::Get => {
            if let Err(e) = commands::handle_config_get() {
                eprintln!("❌ {}", e);
            }
        }
        ConfigCommands::List => commands::handle_config_list(),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let mut builder = env_logger::Builder::from_default_env();
    if cli.verbose {
        builder.filter_level(log::LevelFilter::Debug);
    }
    let _ = builder.try_init();

    let config = apply_config_overrides(
        Config::new().expect("Error parsing config file"),
        &cli,
        true,
    )?;
    CONFIG.set(config).expect("Config already initialized");

    match &cli.command {
        Some(Commands::Auth) => commands::handle_auth(),
        Some(Commands::Tui { language }) => commands::open_tui(language).await,
        Some(Commands::Status) => commands::handle_status(),
        Some(Commands::Daily {
            language,
            preview,
            browser,
        }) => {
            if let Err(e) = commands::handle_daily(language, *preview, *browser).await {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Pick {
            identifier,
            language,
            preview,
            browser,
        }) => {
            if let Err(e) = commands::handle_pick(identifier, language, *preview, *browser).await {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Test {
            file,
            cases,
            cases_file,
        }) => {
            if let Err(e) =
                commands::handle_test(file, cases.as_deref(), cases_file.as_deref()).await
            {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Submit { file }) => {
            if let Err(e) = commands::handle_submit(file).await {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Completion { shell }) => {
            if let Err(e) = commands::handle_completion::<Cli>(shell) {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Clean) => {
            if let Err(e) = commands::handle_clean() {
                eprintln!("❌ {}", e);
            }
        }
        Some(Commands::Config { command }) => handle_config_command(command),
        None => commands::open_tui(&None).await,
    };

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn test_version_format() {
        use clap::CommandFactory;
        let version = Cli::command().render_version();
        let version = version.trim();
        let base = concat!("leetrs ", env!("CARGO_PKG_VERSION"));
        let unreleased_prefix = format!("{base}+");

        // The version must either match "leetrs <PKG_VERSION>" (when tagged/released)
        // or start with "leetrs <PKG_VERSION>+<commit>" (when untagged/unreleased).
        assert!(
            version == base || version.starts_with(&unreleased_prefix),
            "expected version '{version}' to be either '{base}' or start with '{unreleased_prefix}'"
        );
    }

    #[test]
    fn test_parse_test_with_inline_cases() {
        let cli =
            Cli::try_parse_from(["leetrs", "test", "two_sum.rs", "-c", "[3,2,4]\\n6"]).unwrap();
        match cli.command {
            Some(Commands::Test {
                file,
                cases,
                cases_file,
            }) => {
                assert_eq!(file, "two_sum.rs");
                assert_eq!(cases.as_deref(), Some("[3,2,4]\\n6"));
                assert!(cases_file.is_none());
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_test_rejects_both_case_sources() {
        let err = Cli::try_parse_from([
            "leetrs",
            "test",
            "two_sum.rs",
            "-c",
            "6",
            "--cases-file",
            "inputs.txt",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn test_parse_daily_defaults() {
        let cli = Cli::try_parse_from(["leetrs", "daily"]).unwrap();
        match cli.command {
            Some(Commands::Daily {
                language,
                preview,
                browser,
            }) => {
                assert!(language.is_none());
                assert!(!preview);
                assert!(!browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_tui_with_javascript_language() {
        let cli = Cli::try_parse_from(["leetrs", "tui", "javascript"]).unwrap();
        match cli.command {
            Some(Commands::Tui { language }) => {
                assert_eq!(language, Some(Language::JavaScript));
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_tui_rejects_java_script_language() {
        let err = Cli::try_parse_from(["leetrs", "tui", "java-script"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn test_parse_daily_with_language_and_preview() {
        let cli = Cli::try_parse_from(["leetrs", "daily", "rust", "-p"]).unwrap();
        match cli.command {
            Some(Commands::Daily {
                language,
                preview,
                browser,
            }) => {
                assert_eq!(language, Some(Language::Rust));
                assert!(preview);
                assert!(!browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_daily_rejects_flag_language() {
        let err = Cli::try_parse_from(["leetrs", "daily", "-l", "python"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
    }

    #[test]
    fn test_parse_daily_with_browser() {
        let cli = Cli::try_parse_from(["leetrs", "daily", "-b"]).unwrap();
        match cli.command {
            Some(Commands::Daily { browser, .. }) => {
                assert!(browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_daily_with_language_preview_and_browser() {
        let cli = Cli::try_parse_from(["leetrs", "daily", "rust", "-p", "-b"]).unwrap();
        match cli.command {
            Some(Commands::Daily {
                language,
                preview,
                browser,
            }) => {
                assert_eq!(language, Some(Language::Rust));
                assert!(preview);
                assert!(browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_pick_with_browser() {
        let cli = Cli::try_parse_from(["leetrs", "pick", "1", "--browser"]).unwrap();
        match cli.command {
            Some(Commands::Pick { browser, .. }) => {
                assert!(browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_pick_slug_with_browser_and_preview() {
        let cli = Cli::try_parse_from(["leetrs", "pick", "two-sum", "-b", "-p"]).unwrap();
        match cli.command {
            Some(Commands::Pick {
                identifier,
                preview,
                browser,
                ..
            }) => {
                assert_eq!(identifier, Identifier::String("two-sum".to_string()));
                assert!(preview);
                assert!(browser);
            }
            other => panic!("unexpected command: {:?}", other),
        }
    }

    #[test]
    fn test_parse_clean_and_reset_alias() {
        let cli_clean = Cli::try_parse_from(["leetrs", "clean"]).unwrap();
        assert!(matches!(cli_clean.command, Some(Commands::Clean)));

        let cli_reset = Cli::try_parse_from(["leetrs", "reset"]).unwrap();
        assert!(matches!(cli_reset.command, Some(Commands::Clean)));
    }

    #[test]
    fn test_parse_config_commands() {
        let cli = Cli::try_parse_from(["leetrs", "config", "set", "editor", "code"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Config {
                command: ConfigCommands::Set { option, value }
            }) if option == "editor" && value == "code"
        ));

        let cli = Cli::try_parse_from(["leetrs", "config", "get"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Config {
                command: ConfigCommands::Get
            })
        ));

        let cli = Cli::try_parse_from(["leetrs", "config", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Config {
                command: ConfigCommands::List
            })
        ));
    }

    #[test]
    fn test_parse_persistent_config_flags() {
        let cli = Cli::try_parse_from([
            "leetrs",
            "--editor",
            "code",
            "--language",
            "python3",
            "--show-description",
            "false",
            "--solutions-dir",
            "~/leetcode",
            "tui",
        ])
        .unwrap();

        assert_eq!(cli.editor.as_deref(), Some("code"));
        assert_eq!(cli.config_language.as_deref(), Some("python3"));
        assert_eq!(cli.show_description, Some(false));
        assert_eq!(cli.solutions_dir, Some(PathBuf::from("~/leetcode")));
        assert!(matches!(cli.command, Some(Commands::Tui { .. })));
    }

    #[test]
    fn test_apply_config_overrides() {
        let cli = Cli::try_parse_from([
            "leetrs",
            "--editor",
            "code",
            "--language",
            "rust",
            "--show-description=false",
            "--solutions-dir",
            "~/leetcode",
            "tui",
        ])
        .unwrap();

        let config = apply_config_overrides(Config::default(), &cli, false).unwrap();
        assert_eq!(config.editor.as_deref(), Some("code"));
        assert_eq!(config.language.as_deref(), Some("rust"));
        assert_eq!(config.show_description, Some(false));
        assert_eq!(config.solutions_dir, Some(PathBuf::from("~/leetcode")));
    }

    #[test]
    fn test_apply_config_overrides_rejects_invalid_values() {
        let cli = Cli::try_parse_from(["leetrs", "--language", "go", "tui"]).unwrap();
        assert!(apply_config_overrides(Config::default(), &cli, false).is_err());
    }

    #[test]
    fn test_handle_config_command_dispatches() {
        handle_config_command(&ConfigCommands::List);
        handle_config_command(&ConfigCommands::Get);
        handle_config_command(&ConfigCommands::Set {
            option: "language".to_string(),
            value: "unsupported".to_string(),
        });
    }

    #[test]
    fn test_parse_completion_shells() {
        let shells = [
            ("bash", commands::Shell::Bash),
            ("elvish", commands::Shell::Elvish),
            ("fish", commands::Shell::Fish),
            ("nushell", commands::Shell::Nushell),
            ("nu", commands::Shell::Nushell),
            ("powershell", commands::Shell::PowerShell),
            ("zsh", commands::Shell::Zsh),
        ];

        for (arg, expected) in shells {
            let cli = Cli::try_parse_from(["leetrs", "completion", arg]).unwrap();
            match cli.command {
                Some(Commands::Completion { shell }) => assert_eq!(shell, expected),
                other => panic!("unexpected command for {arg}: {:?}", other),
            }
        }
    }
}
