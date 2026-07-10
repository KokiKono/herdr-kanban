# herdr-kanban

herdr のタブと連携する、ターミナルネイティブな Kanban ボード。
タスクは SQLite に永続化され、タスクを「IN PROGRESS」に動かすと
対応する herdr タブが自動生成されます。

herdr プラグイン（v1）として配布でき、`herdr` CLI 経由でタブを操作します。

## herdr プラグインとして導入（推奨）

herdr 0.7.0 以降で、GitHub から直接インストールできます。
インストール時に Rust ツールチェーン（`cargo`）でビルドするため、事前に
[rustup](https://rustup.rs/) 等で Rust を入れておいてください。

```bash
herdr plugin install KokiKono/herdr-kanban   # 初回は cargo build --release が走る
```

ボードを開く:

```bash
herdr plugin pane open --plugin kokikono.herdr-kanban --entrypoint board
```

キーに割り当てたい場合は `~/.config/herdr/config.toml` に追記（プラグインの
`open` アクションを呼ぶ。インストール先パスに依存しないので安定）:

```toml
[[keys.command]]
key = "prefix+shift+k"   # Ctrl+B → Shift+K
type = "plugin_action"
command = "kokikono.herdr-kanban.open"
description = "open kanban board"
```

ローカル開発時はクローンしたディレクトリを直接リンク:

```bash
herdr plugin link .
```

## 特徴

- **Kanban ボード**: TODO / IN PROGRESS / DONE の 3 カラム
- **永続化**: SQLite（`rusqlite`, bundled）に保存。再起動しても状態が残る
- **herdr タブ連携**:
  - タスクを IN PROGRESS に移すと、まだ有効なタブが無ければ
    タスク名をラベルにした herdr タブを自動生成し、`tab_id` を保存
  - `o` で紐づくタブにフォーカス、`x` でタブを閉じて紐付け解除
  - herdr 外（`HERDR_ENV≠1`）でもボード単体として動作（タブ連携のみ無効）
- **既存タブの棚卸し取り込み**: `i` で全ワークスペースの開いているタブを走査し、
  まだタスク化されていないものを TODO カードとして取り込む（冪等・重複なし）。
  取り込んだカードは元のタブに紐づくので、片付けたら `x` でそのままタブを閉じられる

## ビルド

```bash
cargo build --release
# バイナリ: target/release/herdr-kanban
```

## 起動

herdr のペイン内（`HERDR_ENV=1`）で起動するとタブ連携が有効になります。

```bash
herdr-kanban              # 既定の DB（OS のデータディレクトリ）
herdr-kanban --db ./my.db # DB パスを指定
```

herdr のペインとして常駐させる例:

```bash
herdr pane split <pane_id> --direction right --no-focus
herdr pane run <new_pane_id> "herdr-kanban"
```

## キーバインド

| キー | 動作 |
|------|------|
| `j` / `k`（↓/↑） | カード選択を上下移動 |
| `h` / `l`（←/→） | カラム間でフォーカス移動 |
| `>` / `<` | 選択タスクを次/前のカラムへ移動 |
| `J` / `K` | カラム内でカードを並べ替え |
| `a` | タスクを追加(詳細画面) |
| `e` / `Enter` | タスクを編集(詳細画面) |
| `d` | タスクを削除（`y`=削除 / `Y`=タブも閉じて削除） |
| `o` | 紐づく herdr タブにフォーカス |
| `x` | 紐づくタブを閉じて紐付け解除 |
| `i` | 既存の herdr タブを取り込んでタスク化（棚卸し） |
| `r` | DB から再読み込み |
| `q` / `Ctrl-C` | 終了 |

### 詳細画面（追加 / 編集フォーム）

`a` / `e` で開く詳細画面には **タイトル・説明・ステータス** の 3 項目があります。

- `Tab`: 項目を切り替え（タイトル → 説明 → ステータス）
- ステータス欄で `←` / `→` / `Space`: TODO / IN PROGRESS / DONE を選択
- `Enter`: 保存（ステータスを変更していればカラム移動 + 必要ならタブ生成）
- `Esc`: キャンセル

ステータスは詳細画面でも、ボード上の `>` / `<` でも変更できます（どちらも
IN PROGRESS へ移した時にタブを自動生成）。

## データの保存先

`--db` 未指定時は OS 標準のデータディレクトリ（macOS では
`~/Library/Application Support/dev.herdr.herdr-kanban/kanban.db`）に保存します。

## 構成

| ファイル | 役割 |
|----------|------|
| `src/model.rs` | `Column` / `Task` のデータ型 |
| `src/db.rs` | SQLite の open・マイグレーション・CRUD |
| `src/herdr.rs` | `herdr` CLI ラッパ（tab create/focus/close/get） |
| `src/app.rs` | アプリ状態と操作ロジック |
| `src/ui.rs` | ratatui によるボード描画 |
| `src/main.rs` | 端末セットアップとイベントループ |
