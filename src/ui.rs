use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};

use crate::app::{App, InputField, Mode};
use crate::model::Column;

pub fn draw(f: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // title bar
            Constraint::Min(3),    // board
            Constraint::Length(1), // status bar
        ])
        .split(f.area());

    draw_title(f, root[0], app);
    draw_board(f, root[1], app);
    draw_status(f, root[2], app);

    match &app.mode {
        Mode::Input(_) => draw_input_modal(f, app),
        Mode::ConfirmDelete(_) => draw_confirm_modal(f),
        Mode::Normal => {}
    }
}

fn draw_title(f: &mut Frame, area: Rect, app: &App) {
    let hint = if app.herdr.available {
        format!(" herdr: {} ", app.herdr.workspace_id.as_deref().unwrap_or("?"))
    } else {
        " herdr: 無効 ".to_string()
    };
    let line = Line::from(vec![
        Span::styled(
            " herdr-kanban ",
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(hint, Style::default().fg(Color::DarkGray)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn draw_board(f: &mut Frame, area: Rect, app: &App) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(area);

    for (i, &column) in Column::ALL.iter().enumerate() {
        draw_column(f, cols[i], app, column, i);
    }
}

fn draw_column(f: &mut Frame, area: Rect, app: &App, column: Column, idx: usize) {
    let focused = app.sel_col == idx;
    let border_style = if focused {
        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let count = app.columns[idx].len();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Span::styled(
            format!(" {} ({}) ", column.title(), count),
            Style::default().fg(accent(column)).add_modifier(Modifier::BOLD),
        ));

    let items: Vec<ListItem> = app.columns[idx]
        .iter()
        .map(|t| {
            let tab_marker = match &t.tab_id {
                Some(tid) => Span::styled(
                    format!(" ⧉{}", tid),
                    Style::default().fg(Color::Green),
                ),
                None => Span::raw(""),
            };
            let mut lines = vec![Line::from(vec![
                Span::styled(
                    format!("#{} ", t.id),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(t.title.clone(), Style::default().add_modifier(Modifier::BOLD)),
                tab_marker,
            ])];
            if !t.description.is_empty() {
                let preview: String = t.description.lines().next().unwrap_or("").chars().take(40).collect();
                lines.push(Line::from(Span::styled(
                    format!("  {}", preview),
                    Style::default().fg(Color::Gray),
                )));
            }
            ListItem::new(lines)
        })
        .collect();

    let mut state = ratatui::widgets::ListState::default();
    if count > 0 {
        state.select(Some(app.sel_row[idx].min(count - 1)));
    }

    let highlight = if focused {
        Style::default().bg(Color::Rgb(40, 60, 70)).add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(Color::Rgb(30, 30, 30))
    };

    let list = List::new(items)
        .block(block)
        .highlight_style(highlight)
        .highlight_symbol("▌");

    f.render_stateful_widget(list, area, &mut state);
}

fn draw_status(f: &mut Frame, area: Rect, app: &App) {
    let text = if app.status.is_empty() {
        "j/k:移動 h/l:カラム a:追加 e:編集 d:削除 </>:移動 o:タブへ x:タブ閉 i:タブ取込 q:終了".to_string()
    } else {
        app.status.clone()
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {}", text),
            Style::default().fg(Color::White).bg(Color::Rgb(30, 30, 40)),
        ))),
        area,
    );
}

fn draw_input_modal(f: &mut Frame, app: &App) {
    let Mode::Input(state) = &app.mode else {
        return;
    };
    let area = centered_rect(70, 50, f.area());
    f.render_widget(Clear, area);

    let title = if state.editing_id.is_some() {
        " タスクを編集 "
    } else {
        " タスクを追加 "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(Span::styled(title, Style::default().add_modifier(Modifier::BOLD)));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // title field
            Constraint::Min(3),    // description field
            Constraint::Length(3), // status field
            Constraint::Length(1), // hint
        ])
        .split(inner);

    let title_active = state.field == InputField::Title;
    let desc_active = state.field == InputField::Description;
    let status_active = state.field == InputField::Status;

    f.render_widget(
        field_widget("タイトル", &state.title, title_active),
        rows[0],
    );
    f.render_widget(
        field_widget("説明", &state.description, desc_active),
        rows[1],
    );
    f.render_widget(
        status_field_widget(state.target_column, status_active),
        rows[2],
    );

    let hint = if status_active {
        "←/→ or Space:ステータス選択  Tab:項目切替  Enter:保存  Esc:キャンセル"
    } else {
        "Tab:項目切替  Enter:保存  Esc:キャンセル"
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint,
            Style::default().fg(Color::DarkGray),
        ))),
        rows[3],
    );
}

/// ステータス選択欄。3 カラムを並べ、選択中を強調表示する。
fn status_field_widget(selected: Column, active: bool) -> Paragraph<'static> {
    let border_style = if active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let mut spans = Vec::new();
    for col in Column::ALL {
        let chosen = col == selected;
        let style = if chosen {
            Style::default()
                .fg(Color::Black)
                .bg(accent(col))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray)
        };
        spans.push(Span::styled(format!(" {} ", col.title()), style));
        spans.push(Span::raw("  "));
    }
    Paragraph::new(Line::from(spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(border_style)
            .title(" ステータス "),
    )
}

fn field_widget<'a>(label: &'a str, value: &'a str, active: bool) -> Paragraph<'a> {
    let style = if active {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let content = if active {
        format!("{}▏", value)
    } else {
        value.to_string()
    };
    Paragraph::new(content)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(style)
                .title(format!(" {} ", label)),
        )
}

fn draw_confirm_modal(f: &mut Frame) {
    let area = centered_rect(50, 20, f.area());
    f.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Red))
        .title(" 削除確認 ");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let text = vec![
        Line::from("このタスクを削除しますか?"),
        Line::from(""),
        Line::from(Span::styled(
            "y:削除  Y:タブも閉じて削除  n/Esc:中止",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    f.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), inner);
}

fn accent(column: Column) -> Color {
    match column {
        Column::Todo => Color::Yellow,
        Column::InProgress => Color::Cyan,
        Column::Done => Color::Green,
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
