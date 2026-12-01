# octo-run 🐙

**A fast, zero-bloat CLI command runner and keyboard-driven Ratatui TUI studio modeled after [`octo-com`](https://github.com/octopus-harness/octo-com).**

Store reusable CLI commands as plain Markdown files in `./runs/*.md`, launch them with `octo-run <name> [args...]` or `run <name> [args...]`, and manage them in an interactive terminal studio via `run gui`.

---

## Quick Start

```bash
# Add a command
run add shader --cmd "ninjashader gui" --category graphics --desc "Launch NinjaShader GUI"

# Run it (forwards extra flags/args automatically)
octo-run shader
run shader --port 8080

# Open the TUI studio
run gui
```

---

## Command File Format (`./runs/<name>.md`)

```markdown
Usage: run shader [args]
Args: [args]
Description: Launch NinjaShader GUI
Category: graphics
Command: ninjashader gui
Cwd: -

Optional Markdown documentation or notes.
```

- **`Command:`** (or **`Exec:`**): The shell command to execute. If omitted or `-`, `octo-run` falls back to the first fenced code block (` ```sh ... ``` `) in the Markdown body.
- **`Cwd:`**: Optional working directory (`~` and `{{vars}}` supported). Defaults to the caller's current working directory.

---

## Argument Forwarding & Variables

1. **Global variables (`~/.config/octo-run/vars.yml`)**: `{{var_name}}` placeholders are interpolated from `vars.yml`.
2. **Positional & bulk placeholders**: `{{1}}`, `{{2}}`, ... and `{{args}}` are replaced with shell-escaped CLI arguments.
3. **Auto-forwarding**: Any trailing CLI arguments not consumed by `{{1}}`/`{{args}}` are automatically shell-escaped and appended to the command.

---

## CLI Reference

| Command | Action |
| :--- | :--- |
| `run` / `run gui` | Launch the interactive TUI studio |
| `run <name> [args...]` | Execute `./runs/<name>.md` |
| `run exec <name> [args...]` | Escape hatch to run a command whose name matches a subcommand |
| `run --dry-run <name> [args...]` | Print the resolved command without executing it |
| `run add [name] [--cmd ...] [--cwd ...]` | Create a new command in `./runs/` |
| `run list [--category <cat>]` | List available commands |
| `run edit <name>` | Open command file in `$EDITOR` |
| `run rm <name>` | Delete command file |
| `run vars [show \| edit]` | View or edit `~/.config/octo-run/vars.yml` |
| `run config [show \| get-dir \| set-dir <path>]` | View or set the global runs directory |

### Directory Resolution Priority
1. `-d` / `--dir` / `-dir <path>` (before command name)
2. `OCTO_RUN_DIR` environment variable
3. `~/.config/octo-run/config.json` (`runs_dir`)
4. `./runs` in the current working directory

---

## TUI Shortcuts (`run gui`)

| Key | Action |
| :--- | :--- |
| `1` / `2` / `Tab` | Switch focus between Commands and Detail panes |
| `j` / `k` / `↑` / `↓` | Navigate list or scroll detail |
| `Enter` / `x` | Suspend TUI and run selected command |
| `v` / `m` | Cycle `Preview (Merged)` / `Preview (Template)` / `Raw` |
| `n` | New command modal |
| `e` | Edit command header / rename |
| `a` | Quick-append note or step |
| `E` | Open in `$EDITOR` |
| `d` | Delete command |
| `/` | Fuzzy search |
| `y` / `c` | Copy `run <name>` / Copy resolved command or markdown |
| `?` | Help modal |
| `q` / `Esc` | Clear filter or quit |

---

## Building

```bash
cargo build --release
# Or symlink `run` and `octo-run` to /usr/local/bin:
./scripts/install-dev.sh
```
