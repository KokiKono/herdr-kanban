use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::process::Command;

/// 取り込み用に集めた既存タブの情報。
pub struct TabInfo {
    pub tab_id: String,
    pub label: String,
    pub workspace_label: String,
    pub agent_status: String,
    pub pane_count: i64,
}

/// `herdr` CLI 越しに tab を操作する薄いラッパ。
/// 実行中の herdr インスタンスと unix socket 経由で通信する。
pub struct Herdr {
    /// タブを作る対象ワークスペース（HERDR_WORKSPACE_ID）。
    pub workspace_id: Option<String>,
    /// herdr 内で起動しているか（HERDR_ENV=1）。
    pub available: bool,
    /// 呼び出す herdr バイナリ。プラグイン実行時は HERDR_BIN_PATH が渡される。
    bin: String,
}

impl Herdr {
    pub fn from_env() -> Herdr {
        let available = std::env::var("HERDR_ENV").as_deref() == Ok("1");
        let workspace_id = std::env::var("HERDR_WORKSPACE_ID").ok();
        let bin = std::env::var("HERDR_BIN_PATH")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "herdr".to_string());
        Herdr {
            workspace_id,
            available,
            bin,
        }
    }

    fn run(&self, args: &[&str]) -> Result<Value> {
        let output = Command::new(&self.bin)
            .args(args)
            .output()
            .context("failed to spawn `herdr` (PATH に見つからない可能性)")?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("herdr {:?} failed: {}", args, stderr.trim()));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let json: Value = serde_json::from_str(stdout.trim())
            .with_context(|| format!("herdr {:?} returned non-json: {}", args, stdout.trim()))?;
        Ok(json)
    }

    /// タブを作成し tab_id を返す。フォーカスは奪わない。
    pub fn create_tab(&self, label: &str) -> Result<String> {
        let ws = self
            .workspace_id
            .as_deref()
            .ok_or_else(|| anyhow!("HERDR_WORKSPACE_ID が未設定です"))?;
        let json = self.run(&[
            "tab", "create", "--workspace", ws, "--label", label, "--no-focus",
        ])?;
        json["result"]["tab"]["tab_id"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| anyhow!("tab create の応答から tab_id を取得できませんでした"))
    }

    pub fn focus_tab(&self, tab_id: &str) -> Result<()> {
        self.run(&["tab", "focus", tab_id]).map(|_| ())
    }

    pub fn close_tab(&self, tab_id: &str) -> Result<()> {
        self.run(&["tab", "close", tab_id]).map(|_| ())
    }

    /// 全ワークスペースの開いているタブを列挙する（棚卸し取り込み用）。
    pub fn list_all_tabs(&self) -> Result<Vec<TabInfo>> {
        let ws_json = self.run(&["workspace", "list"])?;
        let mut out = Vec::new();
        let Some(workspaces) = ws_json["result"]["workspaces"].as_array() else {
            return Ok(out);
        };
        for ws in workspaces {
            let Some(ws_id) = ws["workspace_id"].as_str() else {
                continue;
            };
            let ws_label = ws["label"].as_str().unwrap_or(ws_id).to_string();
            let tabs_json = self.run(&["tab", "list", "--workspace", ws_id])?;
            if let Some(tabs) = tabs_json["result"]["tabs"].as_array() {
                for t in tabs {
                    let Some(tab_id) = t["tab_id"].as_str() else {
                        continue;
                    };
                    out.push(TabInfo {
                        tab_id: tab_id.to_string(),
                        label: t["label"].as_str().unwrap_or("").to_string(),
                        workspace_label: ws_label.clone(),
                        agent_status: t["agent_status"].as_str().unwrap_or("").to_string(),
                        pane_count: t["pane_count"].as_i64().unwrap_or(0),
                    });
                }
            }
        }
        Ok(out)
    }

    /// タブがまだ存在するか。`tab get` が成功すれば真。
    pub fn tab_exists(&self, tab_id: &str) -> bool {
        Command::new(&self.bin)
            .args(["tab", "get", tab_id])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}
