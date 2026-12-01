use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiLaunchMode {
    Browse,
    CreateModal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigAction {
    Show,
    GetDir,
    SetDir(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarsAction {
    Show,
    Edit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subcommand {
    Tui {
        mode: TuiLaunchMode,
    },
    Run {
        name: String,
        args: Vec<String>,
        dry_run: bool,
    },
    Add {
        name: Option<String>,
        category: Option<String>,
        args: Option<String>,
        desc: Option<String>,
        command: Option<String>,
        cwd: Option<String>,
        blank: bool,
    },
    List {
        category: Option<String>,
    },
    Edit {
        name: String,
    },
    Remove {
        name: String,
    },
    Config(ConfigAction),
    Vars(VarsAction),
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UserSettings {
    pub runs_dir: Option<PathBuf>,
}

impl UserSettings {
    pub fn default_path() -> Option<PathBuf> {
        std::env::var("HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|h| PathBuf::from(h).join(".config").join("octo-run").join("config.json"))
    }

    pub fn load() -> Self {
        Self::default_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<PathBuf> {
        let path = Self::default_path()
            .ok_or_else(|| anyhow::anyhow!("Unable to determine user HOME directory"))?;
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

pub fn expand_tilde(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if s == "~" {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home);
        }
    } else if let Some(stripped) = s.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(stripped);
        }
    }
    p.to_path_buf()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub runs_dir: PathBuf,
    pub subcommand: Subcommand,
}

impl Config {
    pub fn from_env_and_args() -> Result<Self> {
        let args: Vec<String> = std::env::args().collect();
        let env_dir = std::env::var("OCTO_RUN_DIR").ok();
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let user_settings = UserSettings::load();
        Self::parse_with_settings(
            &args,
            env_dir.as_deref(),
            user_settings.runs_dir.as_deref(),
            &cwd,
        )
    }

    pub fn parse(args: &[String], env_dir: Option<&str>, cwd: &Path) -> Result<Self> {
        Self::parse_with_settings(args, env_dir, None, cwd)
    }

    pub fn parse_with_settings(
        args: &[String],
        env_dir: Option<&str>,
        global_dir: Option<&Path>,
        cwd: &Path,
    ) -> Result<Self> {
        let mut dir_override: Option<PathBuf> = None;
        let mut dry_run = false;
        let mut i = 1;

        // Parse global flags only BEFORE the first positional subcommand/command name
        while i < args.len() {
            let arg = &args[i];
            match arg.as_str() {
                "--dir" | "-dir" | "-d" => {
                    if i + 1 >= args.len() {
                        bail!("Option '{}' requires a directory path.", arg);
                    }
                    dir_override = Some(PathBuf::from(&args[i + 1]));
                    i += 2;
                }
                s if s.starts_with("--dir=") => {
                    let val = s.trim_start_matches("--dir=");
                    if val.trim().is_empty() {
                        bail!("Option '--dir=' requires a non-empty directory path.");
                    }
                    dir_override = Some(PathBuf::from(val));
                    i += 1;
                }
                s if s.starts_with("-dir=") => {
                    let val = s.trim_start_matches("-dir=");
                    if val.trim().is_empty() {
                        bail!("Option '-dir=' requires a non-empty directory path.");
                    }
                    dir_override = Some(PathBuf::from(val));
                    i += 1;
                }
                s if s.starts_with("-d=") => {
                    let val = s.trim_start_matches("-d=");
                    if val.trim().is_empty() {
                        bail!("Option '-d=' requires a non-empty directory path.");
                    }
                    dir_override = Some(PathBuf::from(val));
                    i += 1;
                }
                "--dry-run" => {
                    dry_run = true;
                    i += 1;
                }
                _ => break,
            }
        }

        let runs_dir = if let Some(d) = dir_override {
            expand_tilde(&d)
        } else if let Some(env_val) = env_dir.map(str::trim).filter(|s| !s.is_empty()) {
            expand_tilde(Path::new(env_val))
        } else if let Some(g) = global_dir {
            expand_tilde(g)
        } else {
            cwd.join("runs")
        };

        let remaining = &args[i..];
        if remaining.is_empty() {
            return Ok(Self {
                runs_dir,
                subcommand: Subcommand::Tui {
                    mode: TuiLaunchMode::Browse,
                },
            });
        }

        let sub = remaining[0].as_str();
        let subcommand = match sub {
            "-h" | "--help" | "help" => Subcommand::Help,
            "gui" | "tui" => Subcommand::Tui {
                mode: TuiLaunchMode::Browse,
            },
            "list" => parse_list_args(&remaining[1..])?,
            "add" => parse_add_args(&remaining[1..])?,
            "edit" => {
                let name = remaining
                    .get(1)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("Command name cannot be empty."))?;
                Subcommand::Edit { name }
            }
            "rm" | "remove" | "delete" => {
                let name = remaining
                    .get(1)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("Command name cannot be empty."))?;
                Subcommand::Remove { name }
            }
            "config" => parse_config_args(&remaining[1..])?,
            "vars" | "var" => parse_vars_args(&remaining[1..])?,
            "exec" => {
                let name = remaining
                    .get(1)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("Usage: run exec <name> [args...]"))?;
                Subcommand::Run {
                    name,
                    args: remaining[2..].to_vec(),
                    dry_run,
                }
            }
            other => {
                if other.starts_with('-') {
                    bail!("Unknown option: '{}'. Run 'run help' for usage.", other);
                }
                Subcommand::Run {
                    name: other.to_string(),
                    args: remaining[1..].to_vec(),
                    dry_run,
                }
            }
        };

        Ok(Self {
            runs_dir,
            subcommand,
        })
    }
}

fn parse_vars_args(tokens: &[String]) -> Result<Subcommand> {
    if tokens.is_empty() {
        return Ok(Subcommand::Vars(VarsAction::Show));
    }
    match tokens[0].as_str() {
        "show" | "list" | "ls" => Ok(Subcommand::Vars(VarsAction::Show)),
        "edit" | "e" => Ok(Subcommand::Vars(VarsAction::Edit)),
        other => {
            bail!("Unknown vars command: '{}'. Usage: run vars [edit]", other);
        }
    }
}

fn parse_config_args(tokens: &[String]) -> Result<Subcommand> {
    if tokens.is_empty() {
        return Ok(Subcommand::Config(ConfigAction::Show));
    }
    match tokens[0].as_str() {
        "show" => Ok(Subcommand::Config(ConfigAction::Show)),
        "get-dir" | "get" => Ok(Subcommand::Config(ConfigAction::GetDir)),
        "set-dir" => {
            if tokens.len() < 2 || tokens[1].trim().is_empty() {
                bail!("Subcommand 'set-dir' requires a directory path. Usage: run config set-dir <path>");
            }
            let path = expand_tilde(Path::new(&tokens[1]));
            Ok(Subcommand::Config(ConfigAction::SetDir(path)))
        }
        "set" => {
            if tokens.len() >= 3 && tokens[1] == "dir" {
                if tokens[2].trim().is_empty() {
                    bail!("Subcommand 'set dir' requires a directory path.");
                }
                let path = expand_tilde(Path::new(&tokens[2]));
                Ok(Subcommand::Config(ConfigAction::SetDir(path)))
            } else if tokens.len() >= 2 && tokens[1] != "dir" {
                let path = expand_tilde(Path::new(&tokens[1]));
                Ok(Subcommand::Config(ConfigAction::SetDir(path)))
            } else {
                bail!("Usage: run config set-dir <path>");
            }
        }
        other => {
            bail!(
                "Unknown config command: '{}'. Usage: run config [show|get-dir|set-dir <path>]",
                other
            );
        }
    }
}

fn parse_list_args(tokens: &[String]) -> Result<Subcommand> {
    let mut category: Option<String> = None;
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "--category" | "-c" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '{}' requires a category value.", tok);
                }
                category = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--category=") => {
                category = Some(s.trim_start_matches("--category=").to_string());
                i += 1;
            }
            s if s.starts_with("-c=") => {
                category = Some(s.trim_start_matches("-c=").to_string());
                i += 1;
            }
            s if s.starts_with('-') => {
                bail!(
                    "Unknown option for 'list': '{}'. Run 'run help' for usage.",
                    s
                );
            }
            _ => {
                if category.is_none() {
                    category = Some(tok.clone());
                } else {
                    bail!("Unexpected extra argument '{}' for 'run list'.", tok);
                }
                i += 1;
            }
        }
    }
    Ok(Subcommand::List { category })
}

fn parse_add_args(tokens: &[String]) -> Result<Subcommand> {
    let mut name: Option<String> = None;
    let mut category: Option<String> = None;
    let mut args: Option<String> = None;
    let mut desc: Option<String> = None;
    let mut command: Option<String> = None;
    let mut cwd: Option<String> = None;
    let mut blank = false;

    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        match tok.as_str() {
            "--blank" | "-b" => {
                blank = true;
                i += 1;
            }
            "--category" | "-c" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '{}' requires a category value.", tok);
                }
                category = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--category=") => {
                category = Some(s.trim_start_matches("--category=").to_string());
                i += 1;
            }
            s if s.starts_with("-c=") => {
                category = Some(s.trim_start_matches("-c=").to_string());
                i += 1;
            }
            "--args" | "-a" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '{}' requires an argument value.", tok);
                }
                args = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--args=") => {
                args = Some(s.trim_start_matches("--args=").to_string());
                i += 1;
            }
            "--desc" | "--description" | "-m" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '{}' requires a description string.", tok);
                }
                desc = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--desc=") => {
                desc = Some(s.trim_start_matches("--desc=").to_string());
                i += 1;
            }
            "--command" | "--cmd" | "-x" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '{}' requires a command string.", tok);
                }
                command = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--command=") => {
                command = Some(s.trim_start_matches("--command=").to_string());
                i += 1;
            }
            s if s.starts_with("--cmd=") => {
                command = Some(s.trim_start_matches("--cmd=").to_string());
                i += 1;
            }
            "--cwd" => {
                if i + 1 >= tokens.len() {
                    bail!("Option '--cwd' requires a directory path.",);
                }
                cwd = Some(tokens[i + 1].clone());
                i += 2;
            }
            s if s.starts_with("--cwd=") => {
                cwd = Some(s.trim_start_matches("--cwd=").to_string());
                i += 1;
            }
            s if s.starts_with('-') => {
                bail!(
                    "Unknown option for 'add': '{}'. Run 'run help' for usage.",
                    s
                );
            }
            _ => {
                if name.is_none() {
                    name = Some(tok.clone());
                } else {
                    bail!("Unexpected extra argument '{}' for 'run add'.", tok);
                }
                i += 1;
            }
        }
    }

    Ok(Subcommand::Add {
        name,
        category,
        args,
        desc,
        command,
        cwd,
        blank,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_dir_resolution_precedence() {
        let cwd = Path::new("/workspace/project");

        let cfg = Config::parse(&vec_s(&["run"]), None, cwd).unwrap();
        assert_eq!(cfg.runs_dir, PathBuf::from("/workspace/project/runs"));
        assert_eq!(
            cfg.subcommand,
            Subcommand::Tui {
                mode: TuiLaunchMode::Browse
            }
        );

        let cfg_gui = Config::parse(&vec_s(&["run", "gui"]), None, cwd).unwrap();
        assert_eq!(
            cfg_gui.subcommand,
            Subcommand::Tui {
                mode: TuiLaunchMode::Browse
            }
        );

        let cfg_global = Config::parse_with_settings(
            &vec_s(&["run"]),
            None,
            Some(Path::new("/global/runs")),
            cwd,
        )
        .unwrap();
        assert_eq!(cfg_global.runs_dir, PathBuf::from("/global/runs"));

        let cfg_env = Config::parse_with_settings(
            &vec_s(&["run"]),
            Some("/env/runs"),
            Some(Path::new("/global/runs")),
            cwd,
        )
        .unwrap();
        assert_eq!(cfg_env.runs_dir, PathBuf::from("/env/runs"));

        let cfg_flag = Config::parse_with_settings(
            &vec_s(&["run", "--dir", "/flag/runs", "list"]),
            Some("/env/runs"),
            Some(Path::new("/global/runs")),
            cwd,
        )
        .unwrap();
        assert_eq!(cfg_flag.runs_dir, PathBuf::from("/flag/runs"));
        assert_eq!(cfg_flag.subcommand, Subcommand::List { category: None });
    }

    #[test]
    fn test_direct_command_dispatch_and_passthrough_flags() {
        let cwd = Path::new("/tmp");
        let cfg = Config::parse(
            &vec_s(&["octo-run", "shader", "--port", "8080", "--dir", "/foo"]),
            None,
            cwd,
        )
        .unwrap();

        assert_eq!(cfg.runs_dir, PathBuf::from("/tmp/runs"));
        assert_eq!(
            cfg.subcommand,
            Subcommand::Run {
                name: "shader".to_string(),
                args: vec_s(&["--port", "8080", "--dir", "/foo"]),
                dry_run: false,
            }
        );
    }

    #[test]
    fn test_exec_escape_hatch() {
        let cwd = Path::new("/tmp");
        let cfg = Config::parse(&vec_s(&["run", "exec", "list", "-la"]), None, cwd).unwrap();
        assert_eq!(
            cfg.subcommand,
            Subcommand::Run {
                name: "list".to_string(),
                args: vec_s(&["-la"]),
                dry_run: false,
            }
        );
    }
}
