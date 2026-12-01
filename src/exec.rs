use std::path::PathBuf;
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::config::expand_tilde;
use crate::models::CommandDoc;
use crate::vars::Vars;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExecution {
    pub command_line: String,
    pub cwd: Option<PathBuf>,
    pub missing_vars: Vec<String>,
}

/// POSIX shell-escapes a single argument if it contains special characters or spaces.
pub fn shell_escape(arg: &str) -> String {
    if !arg.is_empty()
        && arg.bytes().all(|b| {
            matches!(
                b,
                b'a'..=b'z'
                    | b'A'..=b'Z'
                    | b'0'..=b'9'
                    | b'_'
                    | b'-'
                    | b'.'
                    | b'/'
                    | b':'
                    | b'='
                    | b','
                    | b'+'
                    | b'@'
            )
        })
    {
        return arg.to_string();
    }

    let mut out = String::with_capacity(arg.len() + 2);
    out.push('\'');
    for ch in arg.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub fn resolve_execution(
    doc: &CommandDoc,
    cli_args: &[String],
    vars: &Vars,
) -> Result<ResolvedExecution> {
    let raw_tpl = doc.resolve_command_template().ok_or_else(|| {
        anyhow::anyhow!(
            "Command '{}' has no 'Command:' header or fenced code block to execute.",
            doc.name
        )
    })?;

    // 1. Interpolate global vars ({{var}}), preserving {{1}}, {{2}}, {{args}}
    let var_res = vars.interpolate(&raw_tpl);

    // 2. Interpolate positional {{1}}, {{2}}, ... and {{args}}
    let (mut cmd_line, used_args_placeholder, max_positional) =
        interpolate_cli_args(&var_res.rendered, cli_args);

    // 3. Auto-append any unconsumed trailing arguments
    if !used_args_placeholder && max_positional < cli_args.len() {
        for extra in &cli_args[max_positional..] {
            cmd_line.push(' ');
            cmd_line.push_str(&shell_escape(extra));
        }
    }

    // 4. Resolve optional Cwd
    let cwd = if let Some(raw_cwd) = doc.display_cwd() {
        let interp_cwd = vars.interpolate(raw_cwd);
        let expanded = expand_tilde(std::path::Path::new(interp_cwd.rendered.trim()));
        Some(expanded)
    } else {
        None
    };

    Ok(ResolvedExecution {
        command_line: cmd_line,
        cwd,
        missing_vars: var_res.missing,
    })
}

fn interpolate_cli_args(template: &str, cli_args: &[String]) -> (String, bool, usize) {
    let mut out = String::with_capacity(template.len());
    let mut used_args_placeholder = false;
    let mut max_positional = 0usize;
    let mut remaining = template;

    while let Some(open_idx) = remaining.find("{{") {
        out.push_str(&remaining[..open_idx]);
        let after_open = &remaining[open_idx + 2..];

        if let Some(close_idx) = after_open.find("}}") {
            let inner = after_open[..close_idx].trim();
            if inner == "args" {
                used_args_placeholder = true;
                let joined = cli_args
                    .iter()
                    .map(|a| shell_escape(a))
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push_str(&joined);
            } else if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(idx) = inner.parse::<usize>() {
                    if idx >= 1 {
                        if idx > max_positional {
                            max_positional = idx;
                        }
                        if let Some(val) = cli_args.get(idx - 1) {
                            out.push_str(&shell_escape(val));
                        }
                    } else {
                        out.push_str("{{");
                        out.push_str(inner);
                        out.push_str("}}");
                    }
                }
            } else {
                out.push_str("{{");
                out.push_str(&after_open[..close_idx]);
                out.push_str("}}");
            }
            remaining = &after_open[close_idx + 2..];
        } else {
            out.push_str("{{");
            remaining = after_open;
            break;
        }
    }

    out.push_str(remaining);
    (out, used_args_placeholder, max_positional)
}

pub fn run_command_doc(
    doc: &CommandDoc,
    cli_args: &[String],
    vars: &Vars,
    echo_command: bool,
) -> Result<i32> {
    let resolved = resolve_execution(doc, cli_args, vars)?;

    if !resolved.missing_vars.is_empty() {
        eprintln!(
            "Warning: {} undefined variable(s): {}",
            resolved.missing_vars.len(),
            resolved
                .missing_vars
                .iter()
                .map(|s| format!("{{{{{}}}}}", s))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    if echo_command {
        println!("> {}", resolved.command_line);
    }

    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "sh".to_string());

    let mut cmd = Command::new(&shell);
    cmd.arg("-c").arg(&resolved.command_line);

    if let Some(dir) = &resolved.cwd {
        if !dir.exists() {
            bail!("Configured Cwd does not exist: {}", dir.display());
        }
        cmd.current_dir(dir);
    }

    let status = cmd
        .status()
        .with_context(|| format!("Failed to execute command via '{}'", shell))?;

    Ok(status.code().unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn make_doc(command: &str) -> CommandDoc {
        let raw = format!(
            "Usage: run test\nArgs: -\nDescription: Test\nCategory: -\nCommand: {}\nCwd: -\n",
            command
        );
        CommandDoc::from_raw(
            "test".to_string(),
            "test.md".to_string(),
            PathBuf::from("test.md"),
            raw,
            "2026-11-30".to_string(),
            100,
        )
    }

    #[test]
    fn test_resolve_simple_and_trailing_args() {
        let doc = make_doc("ninjashader gui");
        let vars = Vars::default();

        let r1 = resolve_execution(&doc, &[], &vars).unwrap();
        assert_eq!(r1.command_line, "ninjashader gui");

        let r2 = resolve_execution(
            &doc,
            &["--port".to_string(), "8080".to_string(), "my file.glsl".to_string()],
            &vars,
        )
        .unwrap();
        assert_eq!(
            r2.command_line,
            "ninjashader gui --port 8080 'my file.glsl'"
        );
    }

    #[test]
    fn test_resolve_positional_and_vars() {
        let doc = make_doc("ssh {{host}} -p {{1}}");
        let mut map = BTreeMap::new();
        map.insert("host".to_string(), "dev.box".to_string());
        let vars = Vars {
            map,
            source_path: None,
        };

        let r = resolve_execution(&doc, &["2222".to_string(), "-v".to_string()], &vars).unwrap();
        assert_eq!(r.command_line, "ssh dev.box -p 2222 -v");
    }

    #[test]
    fn test_resolve_bulk_args_placeholder() {
        let doc = make_doc("docker run --rm {{args}} alpine");
        let vars = Vars::default();

        let r = resolve_execution(&doc, &["-it".to_string(), "-e".to_string(), "A=1 2".to_string()], &vars).unwrap();
        assert_eq!(r.command_line, "docker run --rm -it -e 'A=1 2' alpine");
    }
}
