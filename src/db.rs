use anyhow::{Context, Result};
use directories::ProjectDirs;
use rusqlite::Connection;
use std::path::PathBuf;

use crate::model::{Column, Task};

pub struct Db {
    conn: Connection,
}

impl Db {
    /// データベースを開く。パスが未指定なら OS 標準のデータディレクトリを使う。
    pub fn open(path: Option<PathBuf>) -> Result<Db> {
        let path = match path {
            Some(p) => p,
            None => default_db_path()?,
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create data dir {}", parent.display()))?;
        }
        let conn = Connection::open(&path)
            .with_context(|| format!("failed to open db at {}", path.display()))?;
        let db = Db { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS tasks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                title       TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                col         TEXT NOT NULL DEFAULT 'todo',
                position    INTEGER NOT NULL DEFAULT 0,
                tab_id      TEXT,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            "#,
        )?;
        Ok(())
    }

    /// 全タスクをカラム・position 順で読み込む。
    pub fn load_all(&self) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, description, col, position, tab_id, created_at, updated_at
             FROM tasks ORDER BY col, position, id",
        )?;
        let rows = stmt.query_map([], |row| {
            let col: String = row.get(3)?;
            Ok(Task {
                id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                column: Column::from_str(&col),
                position: row.get(4)?,
                tab_id: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// タスクを追加して採番された id を返す。position は同カラム末尾。
    pub fn create_task(&self, title: &str, description: &str, column: Column) -> Result<i64> {
        let next_pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM tasks WHERE col = ?1",
            [column.as_str()],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO tasks (title, description, col, position) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![title, description, column.as_str(), next_pos],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_fields(&self, id: i64, title: &str, description: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks SET title = ?1, description = ?2, updated_at = datetime('now') WHERE id = ?3",
            rusqlite::params![title, description, id],
        )?;
        Ok(())
    }

    /// タスクを別カラムの末尾へ移動する。
    pub fn move_to_column(&self, id: i64, column: Column) -> Result<()> {
        let next_pos: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM tasks WHERE col = ?1",
            [column.as_str()],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "UPDATE tasks SET col = ?1, position = ?2, updated_at = datetime('now') WHERE id = ?3",
            rusqlite::params![column.as_str(), next_pos, id],
        )?;
        Ok(())
    }

    /// 同一カラム内で 2 件の position を入れ替える（並べ替え用）。
    pub fn swap_positions(&self, a: i64, b: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let pa: i64 = tx.query_row("SELECT position FROM tasks WHERE id = ?1", [a], |r| r.get(0))?;
        let pb: i64 = tx.query_row("SELECT position FROM tasks WHERE id = ?1", [b], |r| r.get(0))?;
        tx.execute("UPDATE tasks SET position = ?1 WHERE id = ?2", rusqlite::params![pb, a])?;
        tx.execute("UPDATE tasks SET position = ?1 WHERE id = ?2", rusqlite::params![pa, b])?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_tab_id(&self, id: i64, tab_id: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks SET tab_id = ?1, updated_at = datetime('now') WHERE id = ?2",
            rusqlite::params![tab_id, id],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }
}

fn default_db_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("dev", "herdr", "herdr-kanban")
        .context("could not resolve a data directory")?;
    Ok(dirs.data_dir().join("kanban.db"))
}
