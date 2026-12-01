use ratatui::{backend::TestBackend, Terminal};

use octo_run::app::{App, Pane, ViewMode};
use octo_run::config::TuiLaunchMode;
use octo_run::store::CommandStore;
use octo_run::ui;
use tempfile::TempDir;

#[test]
fn test_tui_render_smoke() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("runs");
    let store = CommandStore::new(&dir);

    store
        .create_command(
            "shader",
            Some("graphics"),
            Some("[args]"),
            Some("Launch NinjaShader GUI"),
            Some("ninjashader gui"),
            None,
            Some("Launches the shader studio.\n\n```sh\nninjashader gui --port 8080\n```"),
            false,
        )
        .unwrap();

    let mut app = App::new(dir, TuiLaunchMode::Browse);
    let backend = TestBackend::new(120, 35);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal.draw(|f| ui::render(f, &app)).unwrap();

    app.focused_pane = Pane::Detail;
    app.view_mode = ViewMode::PreviewMerged;
    terminal.draw(|f| ui::render(f, &app)).unwrap();

    app.view_mode = ViewMode::PreviewTemplate;
    terminal.draw(|f| ui::render(f, &app)).unwrap();

    app.view_mode = ViewMode::Raw;
    terminal.draw(|f| ui::render(f, &app)).unwrap();
}
