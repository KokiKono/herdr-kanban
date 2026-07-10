use anyhow::Result;

use crate::db::Db;
use crate::herdr::Herdr;
use crate::model::{Column, Task};

/// 入力フォームの状態（新規追加・編集で共用）。
pub struct InputState {
    pub editing_id: Option<i64>,
    pub target_column: Column,
    pub title: String,
    pub description: String,
    pub field: InputField,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum InputField {
    Title,
    Description,
    Status,
}

impl InputField {
    /// Tab キーで巡回する順序。
    pub fn next(self) -> InputField {
        match self {
            InputField::Title => InputField::Description,
            InputField::Description => InputField::Status,
            InputField::Status => InputField::Title,
        }
    }
}

pub enum Mode {
    Normal,
    Input(InputState),
    /// 削除確認（対象タスク id）。
    ConfirmDelete(i64),
}

pub struct App {
    pub db: Db,
    pub herdr: Herdr,
    /// カラムごとのタスク。index は Column::index() に対応。
    pub columns: [Vec<Task>; 3],
    pub sel_col: usize,
    pub sel_row: [usize; 3],
    pub mode: Mode,
    pub status: String,
    pub should_quit: bool,
}

impl App {
    pub fn new(db: Db, herdr: Herdr) -> Result<App> {
        let mut app = App {
            db,
            herdr,
            columns: [Vec::new(), Vec::new(), Vec::new()],
            sel_col: 0,
            sel_row: [0, 0, 0],
            mode: Mode::Normal,
            status: String::new(),
            should_quit: false,
        };
        app.reload()?;
        if !app.herdr.available {
            app.status =
                "herdr 環境外で起動中（HERDR_ENV≠1）。タブ連携は無効です。".to_string();
        } else {
            app.status = "i:既存タブを取り込み  a:追加  </>:移動  o:タブへ  x:タブ閉  q:終了"
                .to_string();
        }
        Ok(app)
    }

    pub fn reload(&mut self) -> Result<()> {
        let all = self.db.load_all()?;
        self.columns = [Vec::new(), Vec::new(), Vec::new()];
        for t in all {
            self.columns[t.column.index()].push(t);
        }
        self.clamp_selection();
        Ok(())
    }

    fn clamp_selection(&mut self) {
        for i in 0..3 {
            let len = self.columns[i].len();
            if len == 0 {
                self.sel_row[i] = 0;
            } else if self.sel_row[i] >= len {
                self.sel_row[i] = len - 1;
            }
        }
    }

    pub fn selected_task(&self) -> Option<&Task> {
        self.columns[self.sel_col].get(self.sel_row[self.sel_col])
    }

    // ---- ナビゲーション ----

    pub fn move_selection_down(&mut self) {
        let len = self.columns[self.sel_col].len();
        if len > 0 && self.sel_row[self.sel_col] + 1 < len {
            self.sel_row[self.sel_col] += 1;
        }
    }

    pub fn move_selection_up(&mut self) {
        if self.sel_row[self.sel_col] > 0 {
            self.sel_row[self.sel_col] -= 1;
        }
    }

    pub fn move_column_right(&mut self) {
        if self.sel_col + 1 < 3 {
            self.sel_col += 1;
        }
    }

    pub fn move_column_left(&mut self) {
        if self.sel_col > 0 {
            self.sel_col -= 1;
        }
    }

    // ---- カラム内の並べ替え ----

    pub fn reorder_up(&mut self) -> Result<()> {
        let c = self.sel_col;
        let r = self.sel_row[c];
        if r > 0 {
            let a = self.columns[c][r].id;
            let b = self.columns[c][r - 1].id;
            self.db.swap_positions(a, b)?;
            self.reload()?;
            self.sel_row[c] = r - 1;
        }
        Ok(())
    }

    pub fn reorder_down(&mut self) -> Result<()> {
        let c = self.sel_col;
        let r = self.sel_row[c];
        if r + 1 < self.columns[c].len() {
            let a = self.columns[c][r].id;
            let b = self.columns[c][r + 1].id;
            self.db.swap_positions(a, b)?;
            self.reload()?;
            self.sel_row[c] = r + 1;
        }
        Ok(())
    }

    // ---- カラム間移動（Tab 連携のトリガ） ----

    /// IN PROGRESS へ入るとき、まだ有効なタブが無ければ自動生成する共通処理。
    fn ensure_tab(&mut self, id: i64, title: &str, tab_id: &Option<String>) -> Result<()> {
        if !self.herdr.available {
            return Ok(());
        }
        let needs_tab = match tab_id {
            None => true,
            Some(tid) => !self.herdr.tab_exists(tid),
        };
        if needs_tab {
            match self.herdr.create_tab(title) {
                Ok(tid) => {
                    self.db.set_tab_id(id, Some(&tid))?;
                    self.status = format!("タブ {} を作成しました", tid);
                }
                Err(e) => {
                    self.status = format!("タブ作成に失敗: {}", e);
                }
            }
        }
        Ok(())
    }

    pub fn move_task_to(&mut self, target: Column) -> Result<()> {
        let Some(task) = self.selected_task().cloned() else {
            return Ok(());
        };
        if task.column == target {
            return Ok(());
        }
        self.db.move_to_column(task.id, target)?;
        if target == Column::InProgress {
            self.ensure_tab(task.id, &task.title, &task.tab_id)?;
        }
        self.reload()?;
        // 移動先の該当タスクへ選択を追従。
        self.sel_col = target.index();
        if let Some(pos) = self.columns[self.sel_col]
            .iter()
            .position(|t| t.id == task.id)
        {
            self.sel_row[self.sel_col] = pos;
        }
        Ok(())
    }

    pub fn move_task_right(&mut self) -> Result<()> {
        if let Some(t) = self.selected_task() {
            if let Some(next) = next_column(t.column, 1) {
                self.move_task_to(next)?;
            }
        }
        Ok(())
    }

    pub fn move_task_left(&mut self) -> Result<()> {
        if let Some(t) = self.selected_task() {
            if let Some(prev) = next_column(t.column, -1) {
                self.move_task_to(prev)?;
            }
        }
        Ok(())
    }

    // ---- タブ操作 ----

    pub fn focus_linked_tab(&mut self) -> Result<()> {
        let Some(task) = self.selected_task().cloned() else {
            return Ok(());
        };
        match &task.tab_id {
            Some(tid) if self.herdr.tab_exists(tid) => {
                self.herdr.focus_tab(tid)?;
                self.status = format!("タブ {} にフォーカスしました", tid);
            }
            Some(_) => {
                self.status = "紐づくタブは既に存在しません".to_string();
            }
            None => {
                self.status = "このタスクにはタブが紐づいていません".to_string();
            }
        }
        Ok(())
    }

    pub fn close_linked_tab(&mut self) -> Result<()> {
        let Some(task) = self.selected_task().cloned() else {
            return Ok(());
        };
        match &task.tab_id {
            Some(tid) => {
                if self.herdr.tab_exists(tid) {
                    let _ = self.herdr.close_tab(tid);
                }
                self.db.set_tab_id(task.id, None)?;
                self.status = "タブの紐付けを解除しました".to_string();
                self.reload()?;
            }
            None => {
                self.status = "このタスクにはタブが紐づいていません".to_string();
            }
        }
        Ok(())
    }

    // ---- 既存タブの取り込み（棚卸し） ----

    /// 開いている herdr タブのうち未取り込みのものを TODO タスクとして取り込む。
    pub fn import_open_tabs(&mut self) -> Result<()> {
        if !self.herdr.available {
            self.status = "herdr 環境外のため取り込めません".to_string();
            return Ok(());
        }
        let existing: std::collections::HashSet<String> = self
            .columns
            .iter()
            .flatten()
            .filter_map(|t| t.tab_id.clone())
            .collect();
        let tabs = match self.herdr.list_all_tabs() {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("タブ一覧の取得に失敗: {}", e);
                return Ok(());
            }
        };
        let mut imported = 0;
        for tab in tabs {
            if tab.tab_id.is_empty() || existing.contains(&tab.tab_id) {
                continue;
            }
            let title = format!("[{}] {}", tab.workspace_label, tab.label);
            let desc = format!(
                "tab:{}  panes:{}  agent:{}",
                tab.tab_id, tab.pane_count, tab.agent_status
            );
            let id = self.db.create_task(&title, &desc, Column::Todo)?;
            self.db.set_tab_id(id, Some(&tab.tab_id))?;
            imported += 1;
        }
        self.reload()?;
        self.status = if imported == 0 {
            "取り込める新規タブはありませんでした".to_string()
        } else {
            format!("{} 件のタブをタスク化しました（TODO）", imported)
        };
        Ok(())
    }

    // ---- 入力フォーム ----

    pub fn begin_add(&mut self) {
        self.mode = Mode::Input(InputState {
            editing_id: None,
            target_column: Column::ALL[self.sel_col],
            title: String::new(),
            description: String::new(),
            field: InputField::Title,
        });
    }

    pub fn begin_edit(&mut self) {
        if let Some(t) = self.selected_task() {
            self.mode = Mode::Input(InputState {
                editing_id: Some(t.id),
                target_column: t.column,
                title: t.title.clone(),
                description: t.description.clone(),
                field: InputField::Title,
            });
        }
    }

    pub fn submit_input(&mut self) -> Result<()> {
        // 借用を切るためフォームの値を先に取り出す。
        let (editing_id, target, title, description) = match &self.mode {
            Mode::Input(s) => (
                s.editing_id,
                s.target_column,
                s.title.trim().to_string(),
                s.description.clone(),
            ),
            _ => return Ok(()),
        };
        if title.is_empty() {
            self.status = "タイトルは必須です".to_string();
            return Ok(());
        }

        let id = match editing_id {
            // ---- 編集 ----
            Some(id) => {
                self.db.update_fields(id, &title, &description)?;
                self.status = "更新しました".to_string();
                // 詳細画面でステータスが変更されていれば反映（タブ連携含む）。
                let current = self
                    .columns
                    .iter()
                    .flatten()
                    .find(|t| t.id == id)
                    .cloned();
                if let Some(task) = current {
                    if task.column != target {
                        self.db.move_to_column(id, target)?;
                        if target == Column::InProgress {
                            self.ensure_tab(id, &title, &task.tab_id)?;
                        }
                    }
                }
                id
            }
            // ---- 新規追加 ----
            None => {
                let id = self.db.create_task(&title, &description, target)?;
                self.status = "追加しました".to_string();
                if target == Column::InProgress {
                    self.ensure_tab(id, &title, &None)?;
                }
                id
            }
        };

        self.mode = Mode::Normal;
        self.reload()?;
        // 保存したタスクへ選択を追従。
        self.sel_col = target.index();
        if let Some(pos) = self.columns[self.sel_col].iter().position(|t| t.id == id) {
            self.sel_row[self.sel_col] = pos;
        }
        Ok(())
    }

    /// 詳細画面のステータス欄を delta 方向へ巡回させる。
    pub fn cycle_input_status(&mut self, delta: i32) {
        if let Mode::Input(state) = &mut self.mode {
            let idx = (state.target_column.index() as i32 + delta).rem_euclid(3);
            state.target_column = Column::ALL[idx as usize];
        }
    }

    pub fn cancel_input(&mut self) {
        self.mode = Mode::Normal;
    }

    // ---- 削除 ----

    pub fn begin_delete(&mut self) {
        if let Some(t) = self.selected_task() {
            self.mode = Mode::ConfirmDelete(t.id);
        }
    }

    pub fn confirm_delete(&mut self, also_close_tab: bool) -> Result<()> {
        if let Mode::ConfirmDelete(id) = self.mode {
            // 紐づくタブがあれば任意で閉じる。
            if also_close_tab {
                if let Some(task) = self.columns.iter().flatten().find(|t| t.id == id) {
                    if let Some(tid) = &task.tab_id {
                        if self.herdr.tab_exists(tid) {
                            let _ = self.herdr.close_tab(tid);
                        }
                    }
                }
            }
            self.db.delete_task(id)?;
            self.status = "削除しました".to_string();
            self.mode = Mode::Normal;
            self.reload()?;
        }
        Ok(())
    }
}

fn next_column(from: Column, delta: i32) -> Option<Column> {
    let idx = from.index() as i32 + delta;
    if (0..3).contains(&idx) {
        Some(Column::ALL[idx as usize])
    } else {
        None
    }
}
