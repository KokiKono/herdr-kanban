mod app;
mod db;
mod herdr;
mod model;
mod ui;

use std::io::{self, Stdout};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};

use app::{App, InputField, Mode};
use db::Db;
use herdr::Herdr;

fn main() -> Result<()> {
    // --db <path> で永続化先を上書きできる。既定は OS 標準データディレクトリ。
    let mut db_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--db" => db_path = args.next().map(PathBuf::from),
            "-h" | "--help" => {
                println!("herdr-kanban — herdr タブ連携つき Kanban ボード\n");
                println!("USAGE: herdr-kanban [--db <path>]\n");
                println!("  --db <path>   SQLite ファイルのパス（既定: OS データディレクトリ）");
                return Ok(());
            }
            _ => {}
        }
    }

    let db = Db::open(db_path)?;
    let herdr = Herdr::from_env();
    let mut app = App::new(db, herdr)?;

    let mut terminal = setup_terminal()?;
    let res = run_loop(&mut terminal, &mut app);
    restore_terminal(&mut terminal)?;
    res
}

fn setup_terminal() -> Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
) -> Result<()> {
    while !app.should_quit {
        terminal.draw(|f| ui::draw(f, app))?;

        if !event::poll(Duration::from_millis(200))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match &app.mode {
            Mode::Normal => handle_normal(app, key.code, key.modifiers)?,
            Mode::Input(_) => handle_input(app, key.code)?,
            Mode::ConfirmDelete(_) => handle_confirm(app, key.code)?,
        }
    }
    Ok(())
}

fn handle_normal(app: &mut App, code: KeyCode, mods: KeyModifiers) -> Result<()> {
    // 前回の操作結果メッセージは次の操作で消し、必要ならこの match 内で上書きする。
    app.status.clear();
    match code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.move_selection_down(),
        KeyCode::Char('k') | KeyCode::Up => app.move_selection_up(),
        KeyCode::Char('h') | KeyCode::Left => app.move_column_left(),
        KeyCode::Char('l') | KeyCode::Right => app.move_column_right(),
        // カラム内並べ替え（Shift+J / Shift+K）
        KeyCode::Char('J') => app.reorder_down()?,
        KeyCode::Char('K') => app.reorder_up()?,
        // カラム間移動
        KeyCode::Char('>') | KeyCode::Char('.') => app.move_task_right()?,
        KeyCode::Char('<') | KeyCode::Char(',') => app.move_task_left()?,
        KeyCode::Char('a') => app.begin_add(),
        KeyCode::Char('e') | KeyCode::Enter => app.begin_edit(),
        KeyCode::Char('d') => app.begin_delete(),
        KeyCode::Char('o') => app.focus_linked_tab()?,
        KeyCode::Char('x') => app.close_linked_tab()?,
        KeyCode::Char('i') => app.import_open_tabs()?,
        KeyCode::Char('r') => app.reload()?,
        KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => app.should_quit = true,
        _ => {}
    }
    Ok(())
}

fn handle_input(app: &mut App, code: KeyCode) -> Result<()> {
    let Mode::Input(state) = &mut app.mode else {
        return Ok(());
    };
    // ステータス欄は文字入力ではなく左右/スペースで選択を巡回させる。
    if state.field == InputField::Status {
        match code {
            KeyCode::Esc => app.cancel_input(),
            KeyCode::Enter => app.submit_input()?,
            KeyCode::Tab => state.field = state.field.next(),
            KeyCode::Left | KeyCode::Char('h') => app.cycle_input_status(-1),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char(' ') => {
                app.cycle_input_status(1)
            }
            _ => {}
        }
        return Ok(());
    }

    match code {
        KeyCode::Esc => app.cancel_input(),
        KeyCode::Enter => app.submit_input()?,
        KeyCode::Tab => state.field = state.field.next(),
        KeyCode::Backspace => {
            match state.field {
                InputField::Title => {
                    state.title.pop();
                }
                InputField::Description => {
                    state.description.pop();
                }
                InputField::Status => {}
            };
        }
        KeyCode::Char(c) => match state.field {
            InputField::Title => state.title.push(c),
            InputField::Description => state.description.push(c),
            InputField::Status => {}
        },
        _ => {}
    }
    Ok(())
}

fn handle_confirm(app: &mut App, code: KeyCode) -> Result<()> {
    match code {
        KeyCode::Char('y') => app.confirm_delete(false)?,
        KeyCode::Char('Y') => app.confirm_delete(true)?,
        KeyCode::Char('n') | KeyCode::Esc => app.mode = Mode::Normal,
        _ => {}
    }
    Ok(())
}
