//! BQ1 cloud and local transport. Never round-trip through floats for currency.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
pub const STAGES: [(&str, i64); 6] = [
    ("夜市尽头", 4),
    ("夜市路口", 8),
    ("路口二期", 12),
    ("老街大排档", 16),
    ("临街烧烤店", 28),
    ("网红烧烤", 40),
];
pub const BRANCHES: [&str; 6] = [
    "老街二店",
    "大学城店",
    "江边店",
    "第二座城",
    "高铁站店",
    "集团旗舰店",
];
pub const LIMIT: usize = 1_920_000;
pub const MAX: i64 = 9_007_199_254_740_990;
pub const EDIT: [(&str, &str); 6] = [
    ("cash", "现金余额（元）"),
    ("rep", "口碑"),
    ("tables", "餐桌数量"),
    ("branches", "分店数量"),
    ("stage", "经营阶段"),
    ("n", "营业晚数"),
];
pub fn hash(s: &str) -> String {
    format!(
        "{:08x}",
        s.bytes()
            .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
    )
}
pub fn encode(seq: u64, doc: &V) -> Result<String> {
    let s = serde_json::to_string(doc)?;
    let raw = format!("BQ1 {seq} {} {}\n{s}", s.len(), hash(&s));
    ensure!(raw.len() <= LIMIT, "存档超过 1,920,000 字节");
    Ok(raw)
}
pub fn cents(s: &str) -> Result<i64> {
    let s = s.trim();
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (whole, frac) = digits.split_once('.').unwrap_or((digits, ""));
    ensure!(
        !whole.is_empty()
            && whole.len() <= 14
            && frac.len() <= 2
            && whole
                .bytes()
                .chain(frac.bytes())
                .all(|b| b.is_ascii_digit()),
        "金额请用数字，最多两位小数"
    );
    let n = whole.parse::<i64>()? * 100 + format!("{frac:0<2}").parse::<i64>()?;
    ensure!(n <= MAX, "现金超出游戏上限");
    Ok(if s.starts_with('-') { -n } else { n })
}
pub fn money(n: i64) -> String {
    format!(
        "{}{}.{:02}",
        if n < 0 { "-" } else { "" },
        n.unsigned_abs() / 100,
        n.unsigned_abs() % 100
    )
}
pub fn grouped(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut o = if n < 0 {
        "-".to_string()
    } else {
        String::new()
    };
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',')
        }
        o.push(c)
    }
    o
}
pub fn yuan(n: i64) -> String {
    format!(
        "{}{}.{:02}",
        if n < 0 { "-¥" } else { "¥" },
        grouped((n / 100).abs()),
        n.unsigned_abs() % 100
    )
}
pub fn int(v: &V) -> Option<i64> {
    v.as_i64().or_else(|| {
        v.as_f64()
            .filter(|f| f.fract() == 0. && f.abs() <= (MAX as f64))
            .map(|f| f as i64)
    })
}
pub fn number(v: &V) -> i64 {
    int(v).unwrap_or(0)
}
fn range(v: &V, a: i64, b: i64, key: &str) -> Result<()> {
    ensure!(
        int(v).is_some_and(|x| (a..=b).contains(&x)),
        "{key} 需要在 {a} 到 {b} 之间"
    );
    Ok(())
}
fn array(v: &V) -> Result<&[V]> {
    if v.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(&[]);
    }
    v.as_array()
        .map(|a| a.as_slice())
        .context("记录格式不是数组")
}
fn expand(p: &V, budget: &mut usize) -> Result<Vec<V>> {
    let count = p["count"].as_u64().context("缺少历史行数")? as usize;
    let keys = array(&p["keys"])?;
    ensure!(
        (1..=100001).contains(&count)
            && (1..=96).contains(&keys.len())
            && count * keys.len() <= *budget,
        "历史记录超限"
    );
    *budget -= count * keys.len();
    let keys = keys
        .iter()
        .map(|k| {
            k.as_str()
                .filter(|s| s.len() <= 128)
                .context("历史列名无效")
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(keys.windows(2).all(|k| k[0] < k[1]), "历史列名顺序错误");
    let mut data = p["data"].as_str().context("缺少压缩记录")?.bytes();
    let mut extra = array(&p["extra"])?.iter();
    let mut rows: Vec<V> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = json!({});
        for key in &keys {
            let mut shift = 0;
            let mut token = 0u64;
            loop {
                let d = match data.next().context("历史记录截断")? {
                    c @ b'A'..=b'Z' => c - b'A',
                    c @ b'a'..=b'z' => c - b'a' + 26,
                    c @ b'0'..=b'9' => c - b'0' + 52,
                    b'-' => 62,
                    b'_' => 63,
                    _ => bail!("历史编码异常"),
                };
                ensure!(shift <= 50 && (shift == 0 || d != 0), "压缩整数格式错误");
                token |= ((d & 31) as u64) << shift;
                shift += 5;
                if d < 32 {
                    break;
                }
            }
            ensure!(token <= 9007199254740994, "压缩数字越界");
            let val = match token {
                0 => continue,
                1 => extra.next().context("历史附加值缺失")?.clone(),
                2 => {
                    let x = &rows.last().context("首行不能引用前一行")?[*key];
                    ensure!(
                        x.is_boolean()
                            || x.is_number()
                            || x.as_str().is_some_and(|s| s.len() <= 64),
                        "历史引用异常"
                    );
                    x.clone()
                }
                t if t % 2 == 0 => json!(-(((t - 2) / 2) as i64)),
                t => json!((t - 3) / 2),
            };
            row[*key] = val;
        }
        rows.push(row);
    }
    ensure!(
        data.next().is_none() && extra.next().is_none(),
        "历史记录存在尾部数据"
    );
    Ok(rows)
}
pub fn validate(doc: &V) -> Result<()> {
    ensure!(
        matches!(doc["version"].as_u64(), Some(1 | 2)) && doc["settings"].is_object(),
        "未知 BQ1 正文版本或设置缺失"
    );
    let slots = doc["slots"].as_object().context("缺少经营档位")?;
    ensure!(!slots.is_empty(), "没有可用档位");
    for (id, s) in slots {
        ensure!(
            matches!(id.as_str(), "1" | "2" | "3") && s["schema"] == 1,
            "无效档位或未知结构 {id}"
        );
        let c = &s["career"];
        range(&c["seed"], 0, MAX, "种子")?;
        range(&c["n"], 0, 100000, "已完成晚数")?;
        range(&c["cash"], -MAX, MAX, "现金")?;
        range(&c["stage"], 0, 5, "经营阶段")?;
        range(&c["branches"], 0, 6, "分店数")?;
        range(
            &c["tables"],
            1,
            STAGES[number(&c["stage"]) as usize].1,
            "餐桌数",
        )?;
        ensure!(
            c["rep"].as_f64().is_some_and(|x| (0.0..=100.).contains(&x)),
            "口碑范围 0–100"
        );
    }
    Ok(())
}
pub struct Snapshot {
    pub raw: String,
    pub seq: u64,
    pub doc: V,
    pub expanded: [Vec<V>; 3],
}
impl Snapshot {
    pub fn decode(raw: String) -> Result<Self> {
        ensure!(raw.len() <= LIMIT, "存档超出大小限制");
        let (header, body) = raw.split_once('\n').context("缺少 BQ1 文件头")?;
        let parts = header.split(' ').collect::<Vec<_>>();
        ensure!(parts.len() == 4 && parts[0] == "BQ1", "不是 BQ1 存档");
        let seq = parts[1].parse::<u64>()?;
        let len = parts[2].parse::<usize>()?;
        ensure!(
            len == body.len(),
            "正文需要 {len} 字节，当前 {} 字节，请补齐所有分块",
            body.len()
        );
        ensure!(hash(body) == parts[3], "BQ1 正文哈希不匹配");
        let doc: V = serde_json::from_str(body).context("存档正文 JSON 无效")?;
        validate(&doc)?;
        let mut expanded = [vec![], vec![], vec![]];
        if doc["version"] == 2 {
            let histories = doc["histories"].as_object().context("缺失 v2 压缩历史")?;
            ensure!(!histories.is_empty(), "v2 历史数据为空");
            let mut budget = 1_000_000;
            for (id, p) in histories {
                ensure!(
                    matches!(id.as_str(), "1" | "2" | "3")
                        && doc["slots"][id]["career"].is_object()
                        && doc["slots"][id]["career"].get("hist").is_none(),
                    "v2 历史与档位不对应"
                );
                expanded[id.parse::<usize>()? - 1] = expand(p, &mut budget)?;
            }
        }
        for (k, s) in doc["slots"].as_object().unwrap() {
            if expanded[k.parse::<usize>()? - 1].is_empty() {
                array(&s["career"]["hist"])?;
            }
        }
        Ok(Self {
            raw,
            seq,
            doc,
            expanded,
        })
    }
    pub fn rows(&self, slot: usize) -> &[V] {
        if !self.expanded[slot - 1].is_empty() {
            return &self.expanded[slot - 1];
        }
        array(&self.doc["slots"][slot.to_string()]["career"]["hist"]).unwrap_or_default()
    }
}
pub fn display(k: &str, v: &V) -> String {
    match k {
        "cash" => money(number(v)),
        "n" => (number(v) + 1).to_string(),
        _ => v.to_string(),
    }
}
pub fn edited(c: &V, values: &[String]) -> Result<V> {
    ensure!(values.len() == EDIT.len(), "编辑字段缺失");
    let mut draft = c.clone();
    for ((k, label), input) in EDIT.iter().zip(values) {
        let s = input.trim();
        if s == display(k, &c[*k]) {
            continue;
        }
        draft[*k] = match *k {
            "cash" => json!(cents(s)?),
            "rep" => {
                let f = s.parse::<f64>().context("口碑需要填入数字")?;
                ensure!((0.0..=100.).contains(&f), "口碑范围 0–100");
                serde_json::from_str(s).context("请填写有效口碑")?
            }
            "n" => {
                let n = s.parse::<u64>().context("晚数需要填入正整数")?;
                ensure!((1..=100001).contains(&n), "晚数范围 1–100001");
                json!(n - 1)
            }
            _ => json!(
                s.parse::<u64>()
                    .with_context(|| format!("{label}需要填入非负整数"))?
            ),
        };
    }
    if draft["cash"] != c["cash"]
        && (c.get("cash0").is_some() || c["ledger"].as_object().is_some_and(|x| !x.is_empty()))
    {
        let mut net = 0i128;
        if let Some(items) = c["ledger"].as_object() {
            for x in items.values() {
                net += int(x).context("现金账本格式异常")? as i128
            }
        } else {
            ensure!(
                c["ledger"].is_null() || array(&c["ledger"])?.is_empty(),
                "无法核对现金账本"
            )
        }
        let base = number(&draft["cash"]) as i128 - net;
        ensure!(base.abs() <= MAX as i128, "现金账本超出精度范围");
        draft["cash0"] = json!(base as i64);
    }
    Ok(draft)
}
pub fn sample() -> Snapshot {
    let hist=(1..=14).map(|n|json!({"n":n,"served":64+n*4,"rev":(n*41+980)*100,"profit":([320,560,430,680,710,515,670,850,735,910,1090,930,1080,1320][n-1]*100)})).collect::<Vec<_>>();
    let v = json!({"version":1,"settings":{"lastSlot":1,"music":true},"slots":{"1":{"schema":1,"phase":"afternoon","career":{"seed":101,"stage":4,"cash":3865020,"n":14,"tables":24,"branches":2,"rep":86,"hist":hist,"branchEarned":[268800,214500],"branchLv":[2,1],"ledger":{},"cash0":3865020}}}});
    Snapshot::decode(encode(1, &v).unwrap()).unwrap()
}
