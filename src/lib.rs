pub mod app;
pub mod cli;
pub mod config;
pub mod exec;
pub mod format;
pub mod models;
pub mod store;
pub mod ui;
pub mod vars;

use std::io::{self, Write};
use std::time::Duration;

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use crate::app::App;
use crate::cli::{execute_cli, CliOutcome};
use crate::config::{Config, TuiLaunchMode};
use crate::exec::run_command_doc;
use crate::vars::Vars;

pub fn run() {
    match try_run() {
        Ok(0) => {}
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }
}

pub fn try_run() -> anyhow::Result<i32> {
    let config = Config::from_env_and_args()?;
    match execute_cli(&config)? {
        CliOutcome::Handled => Ok(0),
        CliOutcome::ExitCode(code) => Ok(code),
        CliOutcome::LaunchTui(mode) => {
            run_tui(config.runs_dir, mode)?;
            Ok(0)
        }
    }
}

pub fn run_tui(runs_dir: std::path::PathBuf, mode: TuiLaunchMode) -> anyhow::Result<()> {
    let mut app = App::new(runs_dir, mode);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    result?;

    if let Some(out) = app.stdout_on_exit {
        print!("{}", out);
    }

    Ok(())
}

fn suspend_tui(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> anyhow::Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn resume_tui(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> anyhow::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    terminal.clear()?;
    Ok(())
}

fn run_app(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    loop {
        if let Some(path) = app.pending_editor.take() {
            suspend_tui(terminal)?;

            let editor = std::env::var("EDITOR")
                .or_else(|_| std::env::var("VISUAL"))
                .unwrap_or_else(|_| "nano".to_string());

            let _ = std::process::Command::new(editor).arg(&path).status();

            resume_tui(terminal)?;
            app.complete_external_editor();
        }

        if let Some(doc) = app.pending_run.take() {
            suspend_tui(terminal)?;

            let vars = Vars::load();
            match run_command_doc(&doc, &[], &vars, true) {
                Ok(code) => {
                    println!("\n[octo-run] Process exited with status {}.", code);
                }
                Err(e) => {
                    eprintln!("\n[octo-run] Execution error: {}", e);
                }
            }
            print!("Press Enter to return to octo-run...");
            let _ = io::stdout().flush();
            let mut buf = String::new();
            let _ = io::stdin().read_line(&mut buf);

            resume_tui(terminal)?;
            app.complete_run();
        }

        terminal.draw(|f| ui::render(f, app))?;

        if app.should_quit {
            return Ok(());
        }

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key.code);
                }
            }
        }
    }
}
