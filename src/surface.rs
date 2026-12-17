//! Save Studio v2. A2UI 1.0 inline createSurface, custom local-only catalog.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value as V;
use std::collections::{BTreeMap, HashMap, HashSet};
pub const CATALOG: &str = "urn:maker-save-studio:1";
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub version: String,
    #[serde(rename = "createSurface")]
    pub surface: Surface,
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Surface {
    pub surface_id: String,
    pub catalog_id: String,
    pub components: Vec<Node>,
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PathRef {
    #[serde(rename = "@path")]
    pub path: String,
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Node {
    pub id: String,
    #[serde(flatten)]
    pub kind: Kind,
}
#[derive(Debug, Copy, Clone, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    #[default]
    Plain,
    Count,
    Cents,
    Percent,
    Boolean,
    DateTime,
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Col {
    pub label: String,
    pub path: String,
    #[serde(default)]
    pub format: Format,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    Integer,
    Number,
    Boolean,
    String,
}
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, tag = "component")]
pub enum Kind {
    Column {
        children: Vec<String>,
    },
    Row {
        children: Vec<String>,
    },
    Card {
        title: String,
        children: Vec<String>,
    },
    Text {
        text: String,
    },
    Metric {
        label: String,
        value: PathRef,
        #[serde(default)]
        format: Format,
        #[serde(default)]
        unit: String,
    },
    Progress {
        label: String,
        value: PathRef,
        max: f64,
    },
    Field {
        label: String,
        value: PathRef,
        kind: FieldType,
        min: Option<f64>,
        max: Option<f64>,
        #[serde(default, rename = "maxLength")]
        max_length: Option<usize>,
    },
    Table {
        label: String,
        value: PathRef,
        columns: Vec<Col>,
        #[serde(default = "limit")]
        limit: usize,
    },
    BarChart {
        label: String,
        value: PathRef,
        y: String,
        #[serde(default = "limit")]
        limit: usize,
        #[serde(default)]
        format: Format,
    },
}
fn limit() -> usize {
    12
}
pub fn valid_path(p: &str) -> bool {
    if !p.starts_with('/')
        || p.len() > 240
        || p.contains(char::is_control)
        || p.matches('/').count() > 24
    {
        return false;
    }
    let mut it = p.chars();
    while let Some(c) = it.next() {
        if c == '~' && !matches!(it.next(), Some('0' | '1')) {
            return false;
        }
    }
    true
}
fn id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}
fn label_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 60 && !s.contains(char::is_control)
}
fn protected(p: &str) -> bool {
    let lower = p.to_lowercase();
    let key = lower.replace(['_', '-'], "");
    key.split('/').any(|s| {
        matches!(
            s,
            "id" | "owner"
                | "ad"
                | "ads"
                | "identity"
                | "seq"
                | "hash"
                | "install"
                | "timestamp"
                | "username"
                | "signature"
                | "savedat"
                | "seed"
                | "commit"
                | "time"
                | "token"
                | "salt"
                | "password"
        )
    }) || [
        "userid",
        "uid",
        "receipt",
        "redeem",
        "ledger",
        "claim",
        "cdk",
        "payment",
        "purchase",
        "rewarded",
        "adwatch",
        "addelivered",
        "adrewards",
        "session",
        "accesskey",
        "secret",
        "credential",
        "serverclock",
        "servertime",
        "anticheat",
        "auth",
        "cookie",
        "checksum",
        "nonce",
        "orderid",
    ]
    .iter()
    .any(|k| key.contains(k))
}
impl Kind {
    pub fn binding(&self) -> Option<&str> {
        match self {
            Self::Field { value, .. }
            | Self::Metric { value, .. }
            | Self::Table { value, .. }
            | Self::BarChart { value, .. }
            | Self::Progress { value, .. } => Some(&value.path),
            _ => None,
        }
    }
    pub fn label(&self) -> &str {
        match self {
            Self::Field { label, .. }
            | Self::Metric { label, .. }
            | Self::Table { label, .. }
            | Self::BarChart { label, .. }
            | Self::Progress { label, .. } => label,
            _ => "",
        }
    }
    fn check(&self) -> Result<&[String]> {
        if let Some(p) = self.binding() {
            ensure!(
                valid_path(p) && label_ok(self.label()),
                "标签或绑定路径无效"
            )
        }
        match self {
            Self::Column { children } | Self::Row { children } | Self::Card { children, .. } => {
                ensure!(
                    !children.is_empty()
                        && children.len()
                            <= if matches!(self, Self::Row { .. }) {
                                4
                            } else {
                                48
                            },
                    "容器子项数量无效"
                );
                if let Self::Card { title, .. } = self {
                    ensure!(label_ok(title), "卡片标题无效")
                }
                return Ok(children);
            }
            Self::Text { text } => ensure!(
                !text.trim().is_empty() && text.len() <= 1200,
                "提示长度无效"
            ),
            Self::Metric { unit, .. } => ensure!(unit.chars().count() <= 12, "单位过长"),
            Self::Progress { max, .. } => ensure!(*max > 0. && max.is_finite(), "进度上限无效"),
            Self::Field {
                value,
                kind,
                min,
                max,
                max_length,
                ..
            } => {
                ensure!(!protected(&value.path), "敏感字段只允许展示");
                match kind {
                    FieldType::Integer | FieldType::Number => {
                        let (lo, hi) = (min.context("数值缺少 min")?, max.context("数值缺少 max")?);
                        ensure!(
                            lo <= hi
                                && lo >= -9007199254740991.
                                && hi <= 9007199254740991.
                                && max_length.is_none()
                                && (*kind != FieldType::Integer
                                    || (lo.fract() == 0. && hi.fract() == 0.)),
                            "数值范围不合法"
                        );
                    }
                    FieldType::String => ensure!(
                        matches!(max_length, Some(1..=256)) && min.is_none() && max.is_none(),
                        "短文本须设置 maxLength 1–256"
                    ),
                    FieldType::Boolean => ensure!(
                        max_length.is_none() && min.is_none() && max.is_none(),
                        "布尔字段无需范围"
                    ),
                }
            }
            Self::Table { columns, limit, .. } => ensure!(
                (1..=6).contains(&columns.len())
                    && (1..=50).contains(limit)
                    && columns
                        .iter()
                        .all(|c| label_ok(&c.label) && valid_path(&c.path)),
                "表格列或行数无效"
            ),
            Self::BarChart { y, limit, .. } => ensure!(
                valid_path(y)
                    && (1..=50).contains(limit)
                    && !matches!(
                        self,
                        Self::BarChart {
                            format: Format::Boolean,
                            ..
                        }
                    ),
                "图表 y 或行数无效"
            ),
        }
        Ok(&[])
    }
    pub fn edit_hint(&self) -> String {
        match self {
            Self::Field {
                kind: FieldType::Boolean,
                ..
            } => String::new(),
            Self::Field {
                kind: FieldType::String,
                max_length,
                ..
            } => format!("≤ {} 字", max_length.unwrap_or_default()),
            Self::Field { min, max, .. } => {
                format!("{} – {}", min.unwrap_or_default(), max.unwrap_or_default())
            }
            _ => String::new(),
        }
    }
    pub fn validate_edit(&self, v: &V) -> Result<()> {
        let Self::Field {
            label,
            kind,
            min,
            max,
            max_length,
            ..
        } = self
        else {
            bail!("只读组件")
        };
        match kind {
            FieldType::Boolean => ensure!(v.is_boolean(), "{label} 需要 true 或 false"),
            FieldType::String => ensure!(
                v.as_str()
                    .is_some_and(|s| s.chars().count() <= max_length.unwrap_or(0)
                        && !s.contains(char::is_control)),
                "{label} 输入不是有效的短文本"
            ),
            FieldType::Number | FieldType::Integer => {
                let n = v.as_f64().context("需要数字")?;
                let (lo, hi) = (min.context("缺少最小值")?, max.context("缺少最大值")?);
                ensure!(
                    n.is_finite() && n >= lo && n <= hi,
                    "{label} 范围为 {lo} 至 {hi}"
                );
                if *kind == FieldType::Integer {
                    ensure!(v.as_i64().is_some(), "{label} 必须为整数")
                }
            }
        }
        Ok(())
    }
}
impl Ui {
    pub fn validate(&self, allow_edits: bool) -> Result<()> {
        ensure!(
            self.version == "1.0"
                && id_ok(&self.surface.surface_id)
                && self.surface.catalog_id == CATALOG,
            "仅支持 A2UI 1.0 内联表面和 {CATALOG}"
        );
        let nodes = &self.surface.components;
        ensure!((1..=120).contains(&nodes.len()), "组件数量须为 1–120");
        let mut map = HashMap::new();
        let mut edits = HashSet::new();
        for n in nodes {
            ensure!(
                id_ok(&n.id) && map.insert(n.id.as_str(), &n.kind).is_none(),
                "组件 id 无效或重复 {}",
                n.id
            );
            if let Kind::Field { value, .. } = &n.kind {
                ensure!(
                    allow_edits && edits.insert(&value.path),
                    "编辑字段重复或编码器禁止编辑 {}",
                    n.id
                )
            }
        }
        ensure!(
            matches!(
                map.get("root"),
                Some(Kind::Column { .. } | Kind::Card { .. })
            ),
            "root 必须是 Column 或 Card"
        );
        let mut seen = HashSet::new();
        let mut queue = vec![("root", 0)];
        while let Some((id, depth)) = queue.pop() {
            ensure!(
                depth <= 8 && seen.insert(id),
                "组件树过深、成环或重复父节点 {id}"
            );
            let k = map.get(id).with_context(|| format!("找不到子组件 {id}"))?;
            for child in k.check().with_context(|| format!("组件 {id}"))? {
                if matches!(k, Kind::Row { .. }) {
                    ensure!(
                        !matches!(
                            map.get(child.as_str()),
                            Some(
                                Kind::Row { .. }
                                    | Kind::Column { .. }
                                    | Kind::Table { .. }
                                    | Kind::Card { .. }
                                    | Kind::BarChart { .. }
                            )
                        ),
                        "Row 只能直接容纳紧凑组件"
                    )
                }
                queue.push((child.as_str(), depth + 1))
            }
        }
        ensure!(seen.len() == nodes.len(), "存在未挂载到 root 的组件");
        Ok(())
    }
    pub fn node(&self, id: &str) -> &Kind {
        &self
            .surface
            .components
            .iter()
            .find(|n| n.id == id)
            .expect("validated tree")
            .kind
    }
    pub fn editor(&self, p: &str) -> Option<&Kind> {
        self.surface
            .components
            .iter()
            .map(|n| &n.kind)
            .find(|k| matches!(k,Kind::Field{value,..} if value.path==p))
    }
    pub fn check_data(&self, doc: &V) -> Result<()> {
        for n in &self.surface.components {
            let Some(path) = n.kind.binding() else {
                continue;
            };
            let v = doc
                .pointer(path)
                .with_context(|| format!("{} 缺少字段 {path}", n.id))?;
            match &n.kind {
                Kind::Field { .. } => n
                    .kind
                    .validate_edit(v)
                    .with_context(|| format!("字段 {path}"))?,
                Kind::Metric { format, .. } => {
                    check_format(v, *format).with_context(|| format!("指标 {path}"))?
                }
                Kind::Progress { .. } => {
                    ensure!(v.as_f64().is_some_and(f64::is_finite), "{path} 需要数值")
                }
                Kind::Table { columns, limit, .. } => {
                    for row in v
                        .as_array()
                        .with_context(|| format!("{path} 需要数组"))?
                        .iter()
                        .rev()
                        .take(*limit)
                    {
                        for c in columns {
                            check_format(
                                row.pointer(&c.path)
                                    .with_context(|| format!("{path} 缺少列 {}", c.path))?,
                                c.format,
                            )?
                        }
                    }
                }
                Kind::BarChart {
                    y, limit, format, ..
                } => {
                    let a = v.as_array().with_context(|| format!("{path} 需要数组"))?;
                    for row in a.iter().rev().take(*limit) {
                        let n = row
                            .pointer(y)
                            .with_context(|| format!("图表 {path} 中缺少 {y}"))?;
                        ensure!(
                            n.as_f64().is_some_and(f64::is_finite),
                            "图表 {path} 中 {y} 需要数值"
                        );
                        check_format(n, *format).with_context(|| format!("图表 {path} 中 {y}"))?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub fn check_changes(&self, doc: &V, changes: &BTreeMap<String, V>) -> Result<()> {
        self.check_data(doc)?;
        for (p, new) in changes {
            let field = self
                .editor(p)
                .with_context(|| format!("字段 {p} 未授权编辑"))?;
            field.validate_edit(doc.pointer(p).context("字段路径失效")?)?;
            field.validate_edit(new)?;
        }
        Ok(())
    }
}
fn check_format(v: &V, fmt: Format) -> Result<()> {
    ensure!(
        match fmt {
            Format::Plain => v.is_boolean() || v.is_string() || v.is_number(),
            Format::Count | Format::Cents | Format::DateTime => v.as_i64().is_some(),
            Format::Boolean => v.is_boolean(),
            Format::Percent => v.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n)),
        },
        "字段类型与展示格式不符"
    );
    Ok(())
}
pub fn show(v: &V, fmt: Format) -> String {
    match fmt {
        Format::Plain => {
            if let Some(s) = v.as_str() {
                s.chars().take(150).collect()
            } else if v.is_boolean() || v.is_number() {
                v.to_string()
            } else {
                "—".into()
            }
        }
        Format::Count => v
            .as_i64()
            .map(crate::bbq::grouped)
            .unwrap_or_else(|| "—".into()),
        Format::Cents => v
            .as_i64()
            .map(crate::bbq::yuan)
            .unwrap_or_else(|| "—".into()),
        Format::Percent => v
            .as_f64()
            .map(|n| format!("{:.1}%", n * 100.))
            .unwrap_or_else(|| "—".into()),
        Format::Boolean => v
            .as_bool()
            .map(|b| if b { "是" } else { "否" }.to_string())
            .unwrap_or_else(|| "—".into()),
        Format::DateTime => v
            .as_i64()
            .and_then(|ts| jiff::Timestamp::from_second(ts).ok())
            .map(|t| {
                t.to_zoned(jiff::tz::TimeZone::fixed(jiff::tz::Offset::constant(8)))
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| "—".into()),
    }
}
