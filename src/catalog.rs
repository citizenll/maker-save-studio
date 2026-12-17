use crate::surface::{Ui, valid_path};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value as V;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub version: u32,
    pub project_id: String,
    pub title: String,
    pub codec: String,
    #[serde(default)]
    pub keys: Vec<String>,
    #[serde(default)]
    pub history: Vec<String>,
    #[serde(skip)]
    pub folder: String,
    #[serde(skip)]
    pub binding: Option<crate::listings::Binding>,
    #[serde(default)]
    pub ui: Option<Ui>,
    #[serde(default)]
    pub sample: V,
    #[serde(default, rename = "jsonStrings")]
    pub json_strings: Vec<String>,
    #[serde(default)]
    pub bundle: bool,
    #[serde(skip)]
    pub invalid: Option<String>,
}
pub fn valid_key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 196
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_:".contains(&b))
}
impl Game {
    pub fn bbq(&self) -> bool {
        self.codec == "bbq-bq1"
    }
    pub fn icon(&self) -> &'static str {
        if self.bbq() {
            return "flame";
        }
        for (word, icon) in [
            ("鱼", "fish"),
            ("电竞", "monitor"),
            ("锻", "hammer"),
            ("神匠", "hammer"),
            ("店", "shopping-basket"),
            ("镇", "building-2"),
            ("商", "store"),
            ("山", "snowflake"),
        ] {
            if self.title.contains(word) {
                return icon;
            }
        }
        "gamepad-2"
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.version, 1 | 2)
                && uuid::Uuid::parse_str(&self.project_id)?.to_string() == self.project_id,
            "项目 UUID 或版本不合法"
        );
        ensure!(
            !self.title.trim().is_empty()
                && self.title.len() < 300
                && !self.title.contains(char::is_control),
            "项目名称无效"
        );
        ensure!(self.bbq() || self.codec == "json", "尚未注册此适配器");
        ensure!(
            self.keys.len() + self.history.len() <= 64
                && self.keys.iter().chain(&self.history).all(|k| valid_key(k)),
            "Key 格式错误"
        );
        ensure!(
            self.keys
                .iter()
                .chain(&self.history)
                .collect::<HashSet<_>>()
                .len()
                == self.keys.len() + self.history.len(),
            "发现重复 Key"
        );
        if self.bbq() {
            ensure!(
                self.keys == (1..=4).map(|i| format!("bbq.j1.{i}")).collect::<Vec<_>>()
                    && self.history == (1..=7).map(|i| format!("bbq.h1.{i}")).collect::<Vec<_>>()
                    && !self.bundle
                    && self.json_strings.is_empty(),
                "BQ1 固定键组不匹配"
            )
        }
        if self.version == 2 {
            ensure!(!self.keys.is_empty(), "缺少主存档 Key");
            ensure!(
                !self.bundle || (self.keys.len() <= 12 && self.history.is_empty()),
                "组合模式最多 12 个主键，不能包含历史键"
            );
            ensure!(
                self.json_strings.len() <= 12
                    && self.json_strings.iter().all(|p| valid_path(p)
                        && self
                            .json_strings
                            .iter()
                            .filter(|q| p == *q || p.starts_with(&format!("{q}/")))
                            .count()
                            == 1),
                "嵌套 JSON 路径重复或存在包含关系"
            );
            let ui = self.ui.as_ref().context("v2 缺少 ui")?;
            ui.validate(!self.bbq())?;
            ensure!(self.sample.is_object(), "需要脱敏的对象类型 sample");
            if self.bundle {
                ensure!(
                    self.keys.iter().all(|k| self.sample.get(k).is_some()),
                    "组合示例必须包含所有 Key"
                )
            }
            ensure!(
                self.json_strings
                    .iter()
                    .all(|p| self.sample.pointer(p).is_some()),
                "sample 缺少 jsonStrings 指定的解码后字段"
            );
            ui.check_data(&self.sample).context("示例绑定检查未通过")?;
        } else {
            ensure!(
                self.ui.is_none() && !self.bundle && self.json_strings.is_empty(),
                "自定义界面只能使用 version 2"
            )
        }
        Ok(())
    }
    pub fn parse(data: &str) -> Result<Self> {
        ensure!(data.len() <= 262144, "适配文件不能超过 256 KiB");
        let g: Self = serde_json::from_str(data.trim_start_matches('\u{feff}'))
            .context("无法解析适配文件")?;
        g.validate()?;
        Ok(g)
    }
    pub fn decode(&self, mut v: V) -> Result<V> {
        if self.bundle {
            ensure!(
                self.keys.iter().all(|k| v.get(k).is_some()),
                "组合存档缺少必要的 Key"
            )
        }
        for path in &self.json_strings {
            let item = v
                .pointer_mut(path)
                .with_context(|| format!("嵌套字段缺失 {path}"))?;
            *item = serde_json::from_str(item.as_str().context("需要字符串化 JSON")?)
                .with_context(|| format!("嵌套 JSON 无效 {path}"))?;
        }
        Ok(v)
    }
    pub fn encode(&self, mut doc: V, raw: &str) -> Result<String> {
        if let Some(ui) = &self.ui {
            ui.check_data(&doc).context("导出内容不满足适配约束")?
        }
        let prior: V = serde_json::from_str(raw)?;
        let before = self.decode(prior.clone())?;
        let expected = doc.clone();
        for p in &self.json_strings {
            let item = doc.pointer_mut(p).context("缺少嵌套字段")?;
            *item = if Some(&*item) == before.pointer(p) {
                prior.pointer(p).unwrap().clone()
            } else {
                V::String(item.to_string())
            };
        }
        let result = serde_json::to_string_pretty(&doc)?;
        ensure!(
            self.decode(serde_json::from_str(&result)?)? == expected,
            "重新解码结果不一致"
        );
        Ok(result)
    }
}
pub fn builtin() -> Game {
    let mut b: Game = serde_json::from_str(include_str!("../adapters/bq1-fixture.json")).unwrap();
    b.folder = "BBQ".into();
    b
}
/// Resolve just one explicit selection, never enumerate a parent or siblings.
pub fn project_root(path: &Path) -> Result<PathBuf> {
    ensure!(path.is_dir(), "项目目录不可用，请选择当前游戏的文件夹");
    let base = path
        .parent()
        .filter(|parent| {
            (path.file_name().is_some_and(|n| n == "maker") && parent.join("source").is_dir()
                || path.file_name().is_some_and(|n| n == "source")
                    && !path.join(".maker-mcp/config.json").is_file())
                && parent.join("maker/.maker-mcp/config.json").is_file()
        })
        .unwrap_or(path);
    Ok(std::path::absolute(base)?)
}

pub fn project(path: &Path) -> Result<Game> {
    let p = project_root(path)?;
    let json = |file: &Path| -> Option<serde_json::Value> {
        if fs::metadata(file).ok()?.len() > 256 * 1024 {
            return None;
        }
        serde_json::from_str(
            fs::read_to_string(file)
                .ok()?
                .trim_start_matches('\u{feff}'),
        )
        .ok()
    };
    let workspace = json(&p.join("ttm.workspace.json")).unwrap_or_default();
    let maker = p.join("maker/.maker-mcp/config.json");
    let c = json(&maker).or_else(||json(&p.join(".maker-mcp/config.json")))
    .context("请选择单个 Maker 项目或 TTM 工作区。没有找到该项目的 .maker-mcp/config.json，不会搜索子文件夹。")?;
    let id = c["project_id"]
        .as_str()
        .context("Maker 配置缺少项目 UUID")?;
    let folder = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let title = workspace["name"].as_str().unwrap_or(&folder).to_string();
    let mut g = Game {
        version: 1,
        title,
        project_id: id.into(),
        codec: "json".into(),
        folder: folder.clone(),
        binding: None,
        ui: None,
        sample: V::Null,
        json_strings: vec![],
        bundle: false,
        invalid: None,
        keys: vec![],
        history: vec![],
    };
    for file in [
        p.join("source/save-studio.json"),
        p.join("save-studio.json"),
    ] {
        if !file.exists() {
            continue;
        }
        let result = (|| -> Result<Game> {
            ensure!(fs::metadata(&file)?.len() <= 262144, "适配文件超过 256 KiB");
            let mut manifest = Game::parse(&fs::read_to_string(&file)?)?;
            ensure!(manifest.project_id == id, "适配文件与当前项目 UUID 不符");
            manifest.folder = folder.clone();
            Ok(manifest)
        })();
        match result {
            Ok(m) => g = m,
            Err(err) => g.invalid = Some(format!("{err:#}")),
        }
        break;
    }
    let directory = if maker.exists() {
        p.join("maker")
    } else {
        p.clone()
    };

    g.binding = Some(crate::listings::binding(&directory, id).context(
        "未找到有效的 .project/project.json 上架绑定。请先在 Maker 核实厂商和应用绑定。",
    )?);
    g.validate()?;
    Ok(g)
}
pub fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("MakerSaveStudio")
}
