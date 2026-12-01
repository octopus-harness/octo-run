use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandDoc {
    pub name: String,
    pub filename: String,
    pub path: PathBuf,
    pub usage: Option<String>,
    pub args: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub has_valid_header: bool,
    pub body: String,
    pub raw_content: String,
    pub updated_at: String,
    pub size_bytes: u64,
}

impl CommandDoc {
    pub fn from_raw(
        name: String,
        filename: String,
        path: PathBuf,
        raw_content: String,
        updated_at: String,
        size_bytes: u64,
    ) -> Self {
        let parsed = parse_command_markdown(&raw_content);
        Self {
            name,
            filename,
            path,
            usage: parsed.usage,
            args: parsed.args,
            description: parsed.description,
            category: parsed.category,
            command: parsed.command,
            cwd: parsed.cwd,
            has_valid_header: parsed.has_valid_header,
            body: parsed.body,
            raw_content,
            updated_at,
            size_bytes,
        }
    }

    pub fn display_usage(&self) -> String {
        if let Some(u) = &self.usage {
            if !u.trim().is_empty() {
                return u.trim().to_string();
            }
        }
        format!("run {}", self.name)
    }

    pub fn display_args(&self) -> Option<&str> {
        let a = self.args.as_deref()?.trim();
        if a.is_empty() || a == "-" {
            None
        } else {
            Some(a)
        }
    }

    pub fn display_description(&self) -> &str {
        self.description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("(no description)")
    }

    pub fn display_category(&self) -> &str {
        self.category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "-")
            .unwrap_or("Uncategorized")
    }

    pub fn display_command(&self) -> Option<String> {
        self.resolve_command_template()
    }

    pub fn display_cwd(&self) -> Option<&str> {
        self.cwd
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "-")
    }

    /// Resolves the executable command template:
    /// 1. Explicit `Command:` (or `Exec:`) header field if non-empty and not `-`
    /// 2. First fenced code block in the Markdown body
    pub fn resolve_command_template(&self) -> Option<String> {
        if let Some(cmd) = self
            .command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "-")
        {
            return Some(cmd.to_string());
        }
        extract_first_code_block(&self.body)
    }

    pub fn has_executable_command(&self) -> bool {
        self.resolve_command_template().is_some()
    }

    pub fn step_count(&self) -> usize {
        count_numbered_steps(&self.body)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    pub usage: Option<String>,
    pub args: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub has_valid_header: bool,
    pub body: String,
}

pub fn parse_command_markdown(raw: &str) -> ParsedCommand {
    let normalized = raw.replace("\r\n", "\n");
    let mut lines = normalized.lines().peekable();

    let l1 = lines.next();
    let l2 = lines.next();
    let l3 = lines.next();

    if let (Some(line1), Some(line2), Some(line3)) = (l1, l2, l3) {
        if let (Some(u), Some(a), Some(d)) = (
            strip_case_insensitive_prefix(line1, "Usage:"),
            strip_case_insensitive_prefix(line2, "Args:"),
            strip_case_insensitive_prefix(line3, "Description:"),
        ) {
            let mut category = None;
            let mut command = None;
            let mut cwd = None;

            // Consume optional metadata lines: Category:, Command:/Exec:, Cwd:
            while let Some(&next_line) = lines.peek() {
                if next_line.trim().is_empty() {
                    break;
                }
                if let Some(cat) = strip_case_insensitive_prefix(next_line, "Category:") {
                    let clean = cat.trim();
                    if !clean.is_empty() && clean != "-" {
                        category = Some(clean.to_string());
                    }
                    lines.next();
                } else if let Some(cmd) = strip_case_insensitive_prefix(next_line, "Command:")
                    .or_else(|| strip_case_insensitive_prefix(next_line, "Exec:"))
                {
                    let clean = cmd.trim();
                    if !clean.is_empty() && clean != "-" {
                        command = Some(clean.to_string());
                    }
                    lines.next();
                } else if let Some(c) = strip_case_insensitive_prefix(next_line, "Cwd:") {
                    let clean = c.trim();
                    if !clean.is_empty() && clean != "-" {
                        cwd = Some(clean.to_string());
                    }
                    lines.next();
                } else {
                    break;
                }
            }

            let remaining: Vec<&str> = lines.collect();
            let mut body = remaining.join("\n");
            if body.starts_with('\n') {
                body.remove(0);
            } else if remaining
                .first()
                .map(|s| s.trim().is_empty())
                .unwrap_or(false)
            {
                body = remaining[1..].join("\n");
            }

            return ParsedCommand {
                usage: Some(u.trim().to_string()),
                args: Some(a.trim().to_string()),
                description: Some(d.trim().to_string()),
                category,
                command,
                cwd,
                has_valid_header: true,
                body,
            };
        }
    }

    ParsedCommand {
        usage: None,
        args: None,
        description: None,
        category: None,
        command: None,
        cwd: None,
        has_valid_header: false,
        body: normalized,
    }
}

pub fn extract_first_code_block(body: &str) -> Option<String> {
    let mut in_block = false;
    let mut fence = "";
    let mut block_lines = Vec::new();

    for line in body.lines() {
        let trimmed = line.trim_start();
        if !in_block {
            if trimmed.starts_with("```") {
                in_block = true;
                fence = "```";
            } else if trimmed.starts_with("~~~") {
                in_block = true;
                fence = "~~~";
            }
        } else if trimmed.starts_with(fence) {
            let content = block_lines.join("\n").trim().to_string();
            if !content.is_empty() {
                return Some(content);
            }
            in_block = false;
            block_lines.clear();
        } else {
            block_lines.push(line);
        }
    }

    None
}

fn strip_case_insensitive_prefix<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let trimmed = s.trim_start();
    if trimmed.len() >= prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&trimmed[prefix.len()..])
    } else {
        None
    }
}

pub fn format_usage_line(name: &str, _args: &str) -> String {
    format!("run {}", name)
}

pub fn scaffold_command_markdown(
    name: &str,
    category: Option<&str>,
    args: Option<&str>,
    description: Option<&str>,
    command: Option<&str>,
    cwd: Option<&str>,
    body: Option<&str>,
) -> String {
    let clean_args = args.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("-");
    let usage = format_usage_line(name, clean_args);
    let clean_desc = description
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("TODO: describe run {}", name));
    let clean_cat = category
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "-")
        .unwrap_or("-");
    let clean_cmd = command
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "-")
        .unwrap_or("-");
    let clean_cwd = cwd
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "-")
        .unwrap_or("-");

    let mut out = format!(
        "Usage: {}\nArgs: {}\nDescription: {}\nCategory: {}\nCommand: {}\nCwd: {}\n",
        usage, clean_args, clean_desc, clean_cat, clean_cmd, clean_cwd
    );

    if let Some(b) = body {
        let trimmed_b = b.trim_end();
        if !trimmed_b.is_empty() {
            out.push('\n');
            out.push_str(trimmed_b);
            out.push('\n');
        }
    }

    out
}

pub fn serialize_command_markdown(
    usage: &str,
    args: &str,
    description: &str,
    category: &str,
    command: &str,
    cwd: &str,
    body: &str,
) -> String {
    let clean_usage = usage.trim();
    let clean_args = if args.trim().is_empty() {
        "-"
    } else {
        args.trim()
    };
    let clean_desc = description.trim();
    let clean_cat = if category.trim().is_empty() {
        "-"
    } else {
        category.trim()
    };
    let clean_cmd = if command.trim().is_empty() {
        "-"
    } else {
        command.trim()
    };
    let clean_cwd = if cwd.trim().is_empty() {
        "-"
    } else {
        cwd.trim()
    };

    let mut out = format!(
        "Usage: {}\nArgs: {}\nDescription: {}\nCategory: {}\nCommand: {}\nCwd: {}\n",
        clean_usage, clean_args, clean_desc, clean_cat, clean_cmd, clean_cwd
    );

    if !body.trim().is_empty() {
        out.push('\n');
        out.push_str(body.trim_start_matches('\n').trim_end());
        out.push('\n');
    }

    out
}

pub fn count_numbered_steps(body: &str) -> usize {
    let mut in_code_block = false;
    let mut count = 0;
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code_block = !in_code_block;
            continue;
        }
        if !in_code_block && parse_numbered_step_prefix(trimmed).is_some() {
            count += 1;
        }
    }
    count
}

pub fn highest_numbered_step(body: &str) -> usize {
    let mut in_code_block = false;
    let mut max_step = 0;
    for line in body.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code_block = !in_code_block;
            continue;
        }
        if !in_code_block {
            if let Some((num, _)) = parse_numbered_step_prefix(trimmed) {
                if num > max_step {
                    max_step = num;
                }
            }
        }
    }
    max_step
}

pub fn parse_numbered_step_prefix(trimmed: &str) -> Option<(usize, &str)> {
    let dot_idx = trimmed.find(". ")?;
    let num_part = &trimmed[..dot_idx];
    if num_part.is_empty() || !num_part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let num: usize = num_part.parse().ok()?;
    let rest = &trimmed[dot_idx + 2..];
    Some((num, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_full_header_with_command_and_cwd() {
        let raw = "Usage: run shader [args]\nArgs: [args]\nDescription: Launch NinjaShader GUI\nCategory: graphics\nCommand: ninjashader gui\nCwd: ~/src/ninja-shader\n\nNotes about shader.\n";
        let parsed = parse_command_markdown(raw);
        assert!(parsed.has_valid_header);
        assert_eq!(parsed.usage.as_deref(), Some("run shader [args]"));
        assert_eq!(parsed.args.as_deref(), Some("[args]"));
        assert_eq!(
            parsed.description.as_deref(),
            Some("Launch NinjaShader GUI")
        );
        assert_eq!(parsed.category.as_deref(), Some("graphics"));
        assert_eq!(parsed.command.as_deref(), Some("ninjashader gui"));
        assert_eq!(parsed.cwd.as_deref(), Some("~/src/ninja-shader"));
        assert_eq!(parsed.body, "Notes about shader.");
    }

    #[test]
    fn test_fenced_code_block_fallback() {
        let raw = "Usage: run build\nArgs: -\nDescription: Build project\nCategory: dev\n\nRun the release build:\n\n```bash\ncargo build --release\n```\n";
        let doc = CommandDoc::from_raw(
            "build".to_string(),
            "build.md".to_string(),
            PathBuf::from("build.md"),
            raw.to_string(),
            "2026-11-30".to_string(),
            100,
        );
        assert!(doc.has_valid_header);
        assert_eq!(doc.command, None);
        assert_eq!(
            doc.resolve_command_template().as_deref(),
            Some("cargo build --release")
        );
        assert!(doc.has_executable_command());
    }

    #[test]
    fn test_exec_alias_and_missing_command() {
        let raw = "Usage: run foo\nArgs: -\nDescription: Foo\nExec: echo hi\n";
        let parsed = parse_command_markdown(raw);
        assert_eq!(parsed.command.as_deref(), Some("echo hi"));

        let empty_doc = CommandDoc::from_raw(
            "empty".to_string(),
            "empty.md".to_string(),
            PathBuf::from("empty.md"),
            "Usage: run empty\nArgs: -\nDescription: Empty\nCommand: -\n".to_string(),
            "2026-11-30".to_string(),
            50,
        );
        assert!(!empty_doc.has_executable_command());
        assert_eq!(empty_doc.resolve_command_template(), None);
    }

    #[test]
    fn test_scaffold_command_markdown() {
        let s = scaffold_command_markdown(
            "shader",
            Some("graphics"),
            None,
            Some("Launch NinjaShader GUI"),
            Some("ninjashader gui"),
            None,
            None,
        );
        assert_eq!(
            s,
            "Usage: run shader\nArgs: -\nDescription: Launch NinjaShader GUI\nCategory: graphics\nCommand: ninjashader gui\nCwd: -\n"
        );
    }
}
