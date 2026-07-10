use std::fmt;

/// Kanban のカラム。一般的な Todo / Doing / Done の 3 列。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Column {
    Todo,
    InProgress,
    Done,
}

impl Column {
    pub const ALL: [Column; 3] = [Column::Todo, Column::InProgress, Column::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Column::Todo => "todo",
            Column::InProgress => "in_progress",
            Column::Done => "done",
        }
    }

    pub fn from_str(s: &str) -> Column {
        match s {
            "in_progress" => Column::InProgress,
            "done" => Column::Done,
            _ => Column::Todo,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Column::Todo => "TODO",
            Column::InProgress => "IN PROGRESS",
            Column::Done => "DONE",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Column::Todo => 0,
            Column::InProgress => 1,
            Column::Done => 2,
        }
    }
}

impl fmt::Display for Column {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.title())
    }
}

/// タスク 1 件。`tab_id` は紐づく herdr タブの id（未紐付けなら None）。
/// position / created_at / updated_at は永続化・整列用で、UI では未表示。
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub column: Column,
    pub position: i64,
    pub tab_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}
