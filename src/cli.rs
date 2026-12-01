use std::io::{self, BufRead, IsTerminal, Write};

use anyhow::{bail, Result};

use crate::config::{Config, ConfigAction, Subcommand, TuiLaunchMode, UserSettings, VarsAction};
use crate::exec::{resolve_execution, run_command_doc};
use crate::store::CommandStore;
use crate::vars::Vars;

pub const USAGE_TEXT: &str = "\
Usage:
  run                                      Launch the interactive Ratatui studio
  run gui                                  Launch the interactive Ratatui studio
  run <name> [args...]                     Execute a saved command from ./runs/<name>.md
  run exec <name> [args...]                Execute a command even if its name matches a subcommand
  run add [name] [--cmd <command>] [--cwd <dir>] [--category <cat>] [--args <args>] [--desc <desc>] [--blank]
                                           Create a .md command under ./runs
  run list [--category <cat>]              List available commands (optionally filtered by category)
  run edit <name>                          Open a command definition in $EDITOR
  run rm <name>                            Delete a command definition from ./runs
  run vars [show]                          Display global variables from ~/.config/octo-run/vars.yml
  run vars edit                            Open ~/.config/octo-run/vars.yml in $EDITOR
  run config [show]                        Display current configuration and resolved directory
  run config get-dir                       Print the active runs directory
  run config set-dir <path>                Set the persistent global runs directory
  run help                                 Show this help message

Global Options (must appear before command name):
  -d, --dir, -dir <path>                   Override runs directory (default: $OCTO_RUN_DIR, ~/.config/octo-run/config.json, or ./runs)
  --dry-run                                Print the resolved shell command without executing it
";

pub enum CliOutcome {
    Handled,
    ExitCode(i32),
    LaunchTui(TuiLaunchMode),
}

pub fn execute_cli(config: &Config) -> Result<CliOutcome> {
    let store = CommandStore::new(&config.runs_dir);

    match &config.subcommand {
        Subcommand::Help => {
            print!("{}", USAGE_TEXT);
            Ok(CliOutcome::Handled)
        }
        Subcommand::Tui { mode } => Ok(CliOutcome::LaunchTui(mode.clone())),
        Subcommand::Run {
            name,
            args,
            dry_run,
        } => {
            let doc = store.get_command(name)?;
            let vars = Vars::load();
            if *dry_run {
                let resolved = resolve_execution(&doc, args, &vars)?;
                println!("{}", resolved.command_line);
                if let Some(cwd) = resolved.cwd {
                    println!("(cwd: {})", cwd.display());
                }
                return Ok(CliOutcome::Handled);
            }
            let code = run_command_doc(&doc, args, &vars, false)?;
            Ok(CliOutcome::ExitCode(code))
        }
        Subcommand::Add {
            name,
            category,
            args,
            desc,
            command,
            cwd,
            blank,
        } => {
            let target_name = match name {
                Some(n) => n.clone(),
                None => {
                    if io::stdin().is_terminal() && io::stdout().is_terminal() {
                        return Ok(CliOutcome::LaunchTui(TuiLaunchMode::CreateModal));
                    }
                    eprint!("Command name: ");
                    let _ = io::stderr().flush();
                    let mut line = String::new();
                    io::stdin().lock().read_line(&mut line)?;
                    line.trim_end_matches(&['\r', '\n'][..]).to_string()
                }
            };

            let created = store.create_command(
                &target_name,
                category.as_deref(),
                args.as_deref(),
                desc.as_deref(),
                command.as_deref(),
                cwd.as_deref(),
                None,
                *blank,
            )?;
            println!("Created {}", created.path.display());
            Ok(CliOutcome::Handled)
        }
        Subcommand::List { category } => {
            let mut docs = store.list_commands()?;
            if let Some(cat) = category {
                let needle = cat.trim().to_lowercase();
                docs.retain(|d| d.display_category().to_lowercase() == needle);
            }
            print!("{}", format_command_list(&docs));
            Ok(CliOutcome::Handled)
        }
        Subcommand::Edit { name } => {
            let doc = store.get_command(name)?;
            let editor = std::env::var("EDITOR")
                .or_else(|_| std::env::var("VISUAL"))
                .unwrap_or_else(|_| "nano".to_string());
            let status = std::process::Command::new(&editor)
                .arg(&doc.path)
                .status()?;
            if !status.success() {
                bail!("Editor '{}' exited with status {}.", editor, status);
            }
            Ok(CliOutcome::Handled)
        }
        Subcommand::Remove { name } => {
            let deleted_path = store.delete_command(name)?;
            println!("Removed {}", deleted_path.display());
            Ok(CliOutcome::Handled)
        }
        Subcommand::Vars(action) => {
            match action {
                VarsAction::Show => {
                    let path = Vars::default_path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    println!("Variables file: {}", path);
                    let vars = Vars::load();
                    if vars.map.is_empty() {
                        println!("No variables defined (or file is empty/missing). Run 'run vars edit' to define variables.");
                    } else {
                        println!("\n{} variables defined:", vars.map.len());
                        for (k, v) in &vars.map {
                            println!("  {}: {}", k, v);
                        }
                    }
                }
                VarsAction::Edit => {
                    let path = Vars::ensure_template_exists()?;
                    let editor = std::env::var("EDITOR")
                        .or_else(|_| std::env::var("VISUAL"))
                        .unwrap_or_else(|_| "nano".to_string());
                    let status = std::process::Command::new(&editor)
                        .arg(&path)
                        .status()?;
                    if !status.success() {
                        bail!("Editor '{}' exited with status {}.", editor, status);
                    }
                }
            }
            Ok(CliOutcome::Handled)
        }
        Subcommand::Config(action) => {
            match action {
                ConfigAction::Show => {
                    let path = UserSettings::default_path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    let user_settings = UserSettings::load();
                    let global_dir_str = user_settings
                        .runs_dir
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "(none)".to_string());

                    println!("Configuration file: {}", path);
                    println!("Global runs directory: {}", global_dir_str);
                    println!("Active runs directory: {}", config.runs_dir.display());
                }
                ConfigAction::GetDir => {
                    println!("{}", config.runs_dir.display());
                }
                ConfigAction::SetDir(path) => {
                    let mut settings = UserSettings::load();
                    settings.runs_dir = Some(path.clone());
                    let saved_file = settings.save()?;
                    println!(
                        "Saved global runs directory: {}\nConfig file: {}",
                        path.display(),
                        saved_file.display()
                    );
                }
            }
            Ok(CliOutcome::Handled)
        }
    }
}

pub fn format_command_list(docs: &[crate::models::CommandDoc]) -> String {
    if docs.is_empty() {
        return "0 commands available.\n".to_string();
    }

    let mut out = format!("{} commands available:\n\n", docs.len());
    let cmd_width = docs
        .iter()
        .map(|d| d.name.len())
        .max()
        .unwrap_or(7)
        .max(7);
    let cat_width = docs
        .iter()
        .map(|d| d.display_category().len())
        .max()
        .unwrap_or(8)
        .max(8);
    let exec_width = docs
        .iter()
        .map(|d| d.display_command().unwrap_or_else(|| "-".to_string()).len())
        .max()
        .unwrap_or(7)
        .max(7)
        .min(36);

    out.push_str(&format!(
        "{:<cmd_w$}  {:<cat_w$}  {:<exec_w$}  DESCRIPTION\n",
        "COMMAND",
        "CATEGORY",
        "EXEC",
        cmd_w = cmd_width,
        cat_w = cat_width,
        exec_w = exec_width
    ));
    out.push_str(&format!(
        "{:-<cmd_w$}  {:-<cat_w$}  {:-<exec_w$}  -----------\n",
        "",
        "",
        "",
        cmd_w = cmd_width,
        cat_w = cat_width,
        exec_w = exec_width
    ));

    for doc in docs {
        let cmd_col = &doc.name;
        let cat_col = doc.display_category();
        let exec_raw = doc.display_command().unwrap_or_else(|| "-".to_string());
        let exec_col = crate::format::truncate_width(&exec_raw, exec_width);
        let desc_col = doc.display_description();
        out.push_str(&format!(
            "{:<cmd_w$}  {:<cat_w$}  {:<exec_w$}  {}\n",
            cmd_col,
            cat_col,
            exec_col,
            desc_col,
            cmd_w = cmd_width,
            cat_w = cat_width,
            exec_w = exec_width
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_cli_add_list_dry_run_rm() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("runs");

        let add_cfg = Config {
            runs_dir: dir.clone(),
            subcommand: Subcommand::Add {
                name: Some("shader".to_string()),
                category: Some("graphics".to_string()),
                args: Some("[args]".to_string()),
                desc: Some("Launch NinjaShader GUI".to_string()),
                command: Some("ninjashader gui".to_string()),
                cwd: None,
                blank: false,
            },
        };
        assert!(matches!(
            execute_cli(&add_cfg).unwrap(),
            CliOutcome::Handled
        ));

        let store = CommandStore::new(&dir);
        let docs = store.list_commands().unwrap();
        assert_eq!(docs.len(), 1);
        let table = format_command_list(&docs);
        assert!(table.contains("shader"));
        assert!(table.contains("graphics"));
        assert!(table.contains("ninjashader gui"));

        let dry_cfg = Config {
            runs_dir: dir.clone(),
            subcommand: Subcommand::Run {
                name: "shader".to_string(),
                args: vec!["--port".to_string(), "8080".to_string()],
                dry_run: true,
            },
        };
        assert!(matches!(
            execute_cli(&dry_cfg).unwrap(),
            CliOutcome::Handled
        ));

        let rm_cfg = Config {
            runs_dir: dir.clone(),
            subcommand: Subcommand::Remove {
                name: "shader".to_string(),
            },
        };
        assert!(matches!(execute_cli(&rm_cfg).unwrap(), CliOutcome::Handled));
        assert!(store.list_commands().unwrap().is_empty());
    }
}
