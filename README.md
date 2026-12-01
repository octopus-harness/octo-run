<div align="center">

# octo-run 🐙

**Turn scattered shell aliases, brittle scripts, and overgrown Makefiles into version-controlled Markdown runbooks—with a zero-bloat Rust CLI and keyboard-driven Ratatui TUI studio.**

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Ratatui](https://img.shields.io/badge/TUI-Ratatui_0.28-blue)](https://ratatui.rs/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

Modeled after [`octo-com`](https://github.com/octopus-harness/octo-com).
</div>

---

## Why `octo-run`?

Every project accumulates tribal knowledge: one-off `docker` invocations, test flags, deploy scripts, and dev-server commands. `octo-run` keeps them in plain, human-readable `./runs/*.md` files right alongside your code:

- **Markdown-Native Runbooks**: Commands live in `./runs/<name>.md` with optional documentation, categories, and working directories—easy to read, review in PRs, and share with your team.
- **Zero-Bloat Rust Binary**: Instant startup with dual binaries (`run` and `octo-run`) compiled to native code.
- **Interactive TUI Studio (`run gui`)**: Fuzzy-search commands, preview resolved templates, edit headers, copy commands to clipboard, and execute them without leaving your terminal.
- **Smart Argument Forwarding**: Interpolate global variables (`{{var}}`), positional args (`{{1}}`, `{{args}}`), or let trailing CLI flags pass through automatically.

---

## Installation on macOS

### Quick Install (One-Liner)

Download the pre-built macOS (`arm64`) release binary directly into `~/.local/bin`:

```bash
mkdir -p ~/.local/bin && \
curl -fsSL https://github.com/octopus-harness/octo-run/releases/download/v0.1.0/octo-run -o ~/.local/bin/octo-run && \
chmod +x ~/.local/bin/octo-run
```

> [!NOTE]
> Ensure `~/.local/bin` is in your `$PATH` (for example, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc`).

If macOS Gatekeeper blocks execution of the unnotarized binary, clear the quarantine attribute:

```bash
xattr -d com.apple.quarantine ~/.local/bin/octo-run
```

### Building from Source

```bash
cargo build --release
# Or symlink `run` and `octo-run` to /usr/local/bin:
./scripts/install-dev.sh
```

---

## Quick Start

### Create, Run & Manage

```bash
# Add a command
run add shader --cmd "ninjashader gui" --category graphics --desc "Launch NinjaShader GUI"

# Run it (forwards extra flags/args automatically)
octo-run shader
run shader --port 8080

# Open the interactive TUI studio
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

### Argument Forwarding & Variables

1. **Global variables (`~/.config/octo-run/vars.yml`)**: `{{var_name}}` placeholders are interpolated from `vars.yml`.
2. **Positional & bulk placeholders**: `{{1}}`, `{{2}}`, ... and `{{args}}` are replaced with shell-escaped CLI arguments.
3. **Auto-forwarding**: Any trailing CLI arguments not consumed by `{{1}}`/`{{args}}` are automatically shell-escaped and appended to the command.

---

## Architecture & Tech Stack

- **Language**: Rust (Edition 2021)
- **TUI & Terminal**: [`ratatui`](https://ratatui.rs/) (`0.28`) + [`crossterm`](https://github.com/crossterm-rs/crossterm) (`0.28`)
- **Config & Variables**: `serde`, `serde_json`, `serde_yaml`
- **Clipboard**: `arboard`
- **Dual Binaries**: `run` (`src/main.rs`) and `octo-run` (`src/bin/octo-run.rs`) backed by `octo_run` (`src/lib.rs`)

### Directory Resolution Priority

```mermaid
flowchart LR
    A["-d / --dir / -dir &lt;path&gt;"] --> B["OCTO_RUN_DIR env var"]
    B --> C["~/.config/octo-run/config.json (runs_dir)"]
    C --> D["./runs (current working directory)"]
```

---

## Reference

<details>
<summary><strong>CLI Reference</strong></summary>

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

</details>

<details>
<summary><strong>TUI Keyboard Shortcuts (<code>run gui</code>)</strong></summary>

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

</details>

---

## License

MIT
