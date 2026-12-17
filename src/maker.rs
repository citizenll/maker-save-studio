//! Official client saves. The account session is supplied explicitly, never read from a browser.
use crate::{
    bbq::{self, Snapshot},
    catalog::{Game, valid_key},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value as V;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
#[derive(Clone)]
pub struct Session(Arc<zeroize::Zeroizing<String>>);
impl Session {
    pub(crate) fn bearer(&self) -> &str {
        self.0.as_str()
    }
    pub fn parse(input: &str) -> Result<Self> {
        ensure!(input.len() < 100_000, "请复制存档查询的 cURL");
        let clean = input.replace('^', "");
        let lower = zeroize::Zeroizing::new(clean.to_ascii_lowercase());
        let text = if let Some(pos) = lower.find("authorization:") {
            ensure!(
                lower.contains("https://maker.taptap.cn/api/v1/game-ops/")
                    && lower.contains("/saves?"),
                "请使用 Maker 存档查询的 cURL"
            );
            clean[pos + 14..].trim_start()
        } else {
            clean.trim()
        };
        let token = text
            .strip_prefix("Bearer ")
            .or_else(|| text.strip_prefix("bearer "))
            .context("未识别到 Maker 登录会话，请复制官方查询 cURL")?;
        let raw = token
            .split(['"', '\'', ' ', '\r', '\n', '\\'])
            .next()
            .unwrap_or("");
        ensure!(
            (24..=8192).contains(&raw.len())
                && raw
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-+/=".contains(&x)),
            "会话格式无效"
        );
        Ok(Self(Arc::new(zeroize::Zeroizing::new(format!(
            "Bearer {raw}"
        )))))
    }
}
pub fn valid_uid(id: &str) -> bool {
    !id.starts_with('0')
        && id.len() <= 20
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_digit())
}
#[derive(Clone)]
pub struct Record {
    pub key: String,
    pub uid: String,
    pub value: V,
}
impl Record {
    pub fn parse(v: &V) -> Result<Self> {
        let s = &v["save"];
        ensure!(
            s["kind"] == "cliscore"
                && s["env"] == "formal"
                && v["mock"] != true
                && v["notPublished"] != true,
            "仅支持正式环境的 cliscore 响应，非发布或模拟响应已拒绝"
        );
        let uid = s["sceId"]
            .as_str()
            .filter(|u| valid_uid(u))
            .context("UID 无效")?;
        let key = s["key"]
            .as_str()
            .filter(|k| valid_key(k))
            .context("Key 无效")?;
        let value = if let Some(t) = s["value"].as_str() {
            serde_json::from_str(t).unwrap_or_else(|_| V::String(t.into()))
        } else {
            s["value"].clone()
        };
        ensure!(!value.is_null(), "存档值为空");
        Ok(Self {
            key: key.into(),
            uid: uid.into(),
            value,
        })
    }
    pub fn name(&self) -> &str {
        self.key.split(".c").next().unwrap()
    }
    pub fn history(&self) -> bool {
        self.key.starts_with("bbq.h1.")
    }
    pub fn info(&self) -> String {
        let v = &self.value;
        if self.history() {
            format!(
                "{}  ·  {} 个档位",
                self.key,
                v["rows"].as_object().map_or(0, |o| o.len())
            )
        } else {
            format!(
                "{}  ·  #{}  ·  第 {} 晚",
                self.key, v["seq"], v["summary"]["night"]
            )
        }
    }
    pub fn verify_head(&self) -> Result<usize> {
        let h = &self.value;
        let n = h["chunks"].as_u64().context("存档头无分块数量")? as usize;
        let size = h["len"].as_u64().context("存档头无长度")? as usize;
        let (cap, count) = if self.history() {
            (400000, 5)
        } else {
            (30000, 64)
        };
        ensure!(
            h["schema"] == 1
                && (1..=count).contains(&n)
                && size <= bbq::LIMIT
                && size <= cap * n
                && size > (cap - 3) * (n - 1)
                && h["hash"]
                    .as_str()
                    .is_some_and(|s| s.len() == 8 && s.bytes().all(|x| x.is_ascii_hexdigit())),
            "{} 的存档头无效",
            self.key
        );
        if self.history() {
            ensure!(h["owner"] == self.uid, "历史档案的 UID 与玩家不符");
            let day = (h["savedAt"].as_u64().context("无备份时间")? as u128 + 28800) / 86400;
            ensure!(
                self.key == format!("bbq.h1.{}", day % 7 + 1),
                "历史日期与 Key 不符"
            );
        } else {
            ensure!(h["seq"].as_u64().is_some(), "没有同步序号")
        }
        Ok(n)
    }
}
#[derive(Default, Clone)]
pub struct Parts {
    pub records: BTreeMap<String, Record>,
}
impl Parts {
    pub fn add(&mut self, rec: Record, g: &Game) -> Result<()> {
        ensure!(
            g.bbq() && g.keys.iter().chain(&g.history).any(|k| k == rec.name()),
            "Key 不属于烧烤摊"
        );
        if let Some(first) = self.records.values().next() {
            ensure!(
                first.uid == rec.uid && first.name() == rec.name(),
                "请勿混入其他玩家或其他存档的分块"
            )
        }
        if rec.name() != rec.key {
            let part = rec
                .key
                .strip_prefix(rec.name())
                .and_then(|s| s.strip_prefix(".c"))
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(0);
            ensure!(
                (1..=if rec.history() { 5 } else { 64 }).contains(&part)
                    && rec.key == format!("{}.c{part}", rec.name()),
                "非法分块 Key"
            );
            ensure!(
                rec.value["data"].as_str().is_some_and(
                    |s| !s.is_empty() && s.len() <= if rec.history() { 400000 } else { 30000 }
                ),
                "分块正文无效"
            )
        } else {
            rec.verify_head()?;
        }
        for r in self.records.values() {
            let k = if rec.history() { "hash" } else { "seq" };
            ensure!(rec.value[k] == r.value[k], "分块版本不一致，请重新查询");
            ensure!(
                rec.key != r.key || rec.value == r.value,
                "重复 Key 的值不一致"
            )
        }
        self.records.insert(rec.key.clone(), rec);
        Ok(())
    }
    pub fn missing(&self) -> Result<Vec<String>> {
        let rec = self.records.values().next().context("未导入数据")?;
        let root = rec.name();
        let mut keys = vec![];
        let n = if let Some(head) = self.records.get(root) {
            head.verify_head()?
        } else {
            keys.push(root.into());
            if rec.history() {
                1
            } else {
                self.records
                    .get(&format!("{root}.c1"))
                    .and_then(|c| c.value["data"].as_str())
                    .and_then(|s| s.split_once('\n'))
                    .and_then(|(line, _)| {
                        line.split(' ')
                            .nth(2)?
                            .parse::<usize>()
                            .ok()?
                            .checked_add(line.len() + 1)
                    })
                    .filter(|n| *n <= bbq::LIMIT)
                    .unwrap_or(1)
                    .div_ceil(30000)
            }
        };
        for i in 1..=n {
            let key = format!("{root}.c{i}");
            if !self.records.contains_key(&key) {
                keys.push(key)
            }
        }
        Ok(keys)
    }
    pub fn join(&self) -> Result<(Record, Snapshot)> {
        let missing = self.missing()?;
        ensure!(missing.is_empty(), "缺少 {}", missing.join("、"));
        let first = self.records.values().next().unwrap();
        let head = &self.records[first.name()];
        let n = head.verify_head()?;
        ensure!(self.records.len() == n + 1, "存在多余分块");
        let mut raw = String::new();
        for i in 1..=n {
            let p = &self.records[&format!("{}.c{i}", head.key)];
            raw.push_str(p.value["data"].as_str().context("分块数据缺失")?);
        }
        ensure!(
            head.value["len"] == raw.len() && head.value["hash"] == bbq::hash(&raw),
            "外层长度或哈希不符，请重新读取"
        );
        Ok((head.clone(), Snapshot::decode(raw)?))
    }
}
#[derive(Default, Clone)]
pub struct Job {
    pub cancel: Arc<AtomicBool>,
    pub status: Arc<Mutex<String>>,
}
impl Job {
    pub fn note(&self, msg: String) {
        *self.status.lock().unwrap() = msg
    }
    pub fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), "已取消查询");
        Ok(())
    }
    fn wait(&self, time: Duration) -> Result<()> {
        let start = Instant::now();
        while let Some(rem) = time.checked_sub(start.elapsed()) {
            self.check()?;
            std::thread::sleep(rem.min(Duration::from_millis(100)));
        }
        self.check()
    }
}
pub trait Fetch {
    fn fetch(&mut self, key: &str) -> Result<Option<Record>>;
}
pub struct Client {
    agent: ureq::Agent,
    auth: Session,
    uid: String,
    id: String,
    last: Option<Instant>,
    job: Job,
}
impl Client {
    pub fn new(game: &Game, uid: &str, auth: Session, job: Job) -> Result<Self> {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        game.validate()?;
        ensure!(valid_uid(uid), "请填写正确的玩家 UID");
        let agent = ureq::config::Config::builder()
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .timeout_global(Some(Duration::from_secs(20)))
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(true)
            .build()
            .new_agent();
        Ok(Self {
            agent,
            auth,
            uid: uid.into(),
            id: game.project_id.clone(),
            job,
            last: None,
        })
    }
}
impl Fetch for Client {
    fn fetch(&mut self, key: &str) -> Result<Option<Record>> {
        ensure!(valid_key(key), "存档 Key 不合法");
        let url = format!(
            "https://maker.taptap.cn/api/v1/game-ops/{}/saves?env=formal&sceId={}&key={key}&kind=cliscore",
            self.id, self.uid
        );
        for attempt in 0..3 {
            self.job.note(format!("正在读取 {key}"));
            if let Some(ts) = self.last {
                self.job
                    .wait(Duration::from_millis(1300).saturating_sub(ts.elapsed()))?
            }
            self.job.check()?;
            let mut r = self
                .agent
                .get(&url)
                .header("Authorization", self.auth.0.as_str())
                .header("accept", "application/json")
                .call()
                .map_err(|e| {
                    anyhow::anyhow!(
                        "官方查询未完成，请检查网络或证书（{}）",
                        match e {
                            ureq::Error::Timeout(_) => "超时",
                            _ => "连接失败",
                        }
                    )
                })?;
            self.last = Some(Instant::now());
            self.job.check()?;
            let status = r.status().as_u16();
            match status {
                429 if attempt < 2 => {
                    let wait = r
                        .headers()
                        .get("retry-after")
                        .and_then(|s| s.to_str().ok()?.parse::<u64>().ok())
                        .unwrap_or(4 << attempt)
                        .max(2);
                    ensure!(wait <= 30, "官方查询限流，请在 {wait} 秒后重试");
                    self.job
                        .note(format!("官方查询限流，{wait} 秒后重试 {key}"));
                    self.job.wait(Duration::from_secs(wait))?;
                    continue;
                }
                401 => return Err(Expired.into()),
                403 => bail!("当前账号没有此项目的查询权限，已保留其他项目的会话（403）"),
                429 => bail!("官方查询限流，请稍后再试"),
                200 | 404 => {}
                _ => bail!("官方接口返回 HTTP {status}，未判定为空档"),
            }
            let bytes = r
                .body_mut()
                .with_config()
                .limit(8 * 1024 * 1024)
                .read_to_vec()
                .context("响应读取失败")?;
            let x: V = serde_json::from_slice(&bytes).context("官方返回格式异常")?;
            if status == 404 {
                ensure!(x["error"] == "未找到该存档", "接口路径或项目不可用（404）");
                return Ok(None);
            }
            let rec = Record::parse(&x)?;
            ensure!(
                rec.uid == self.uid && rec.key == key,
                "接口返回的 UID 或 Key 与请求不符"
            );
            return Ok(Some(rec));
        }
        bail!("查询失败")
    }
}
/// A second pass catches changing keys, but cannot provide server-side snapshot isolation.
pub fn read_bundle(api: &mut impl Fetch, game: &Game, uid: &str) -> Result<V> {
    game.validate()?;
    ensure!(
        game.bundle && valid_uid(uid),
        "组合查询需要合法的 UID 和组合配置"
    );
    let mut obj = V::Object(Default::default());
    let mut bytes = 0usize;
    for pass in 0..2 {
        for key in &game.keys {
            let r = api
                .fetch(key)?
                .with_context(|| format!("未找到组合中的 Key {key}"))?;
            ensure!(
                r.uid == uid && &r.key == key,
                "组合读取的 UID 或 Key 不匹配"
            );
            if pass == 0 {
                bytes += r.value.to_string().len();
                ensure!(bytes <= 16_000_000, "组合数据超过 16 MB");
                obj[key] = r.value;
            } else {
                ensure!(r.value == obj[key], "组合读取期间存档发生变化，请重试");
            }
        }
    }
    Ok(obj)
}
pub fn heads(api: &mut impl Fetch, keys: &[String]) -> Result<Vec<Record>> {
    let mut entries = vec![];
    for key in keys {
        if let Some(r) = api.fetch(key)? {
            r.verify_head()?;
            entries.push(r)
        }
    }
    entries
        .sort_by_key(|h| std::cmp::Reverse((h.value["seq"].as_u64(), h.value["savedAt"].as_u64())));
    ensure!(!entries.is_empty(), "查询的 Key 均未找到记录");
    Ok(entries)
}
pub fn download(api: &mut impl Fetch, g: &Game, head: Record) -> Result<Snapshot> {
    let n = head.verify_head()?;
    let mut parts = Parts::default();
    parts.add(head.clone(), g)?;
    for i in 1..=n {
        let key = format!("{}.c{i}", head.key);
        let rec = api
            .fetch(&key)?
            .with_context(|| format!("缺少分块 {key}"))?;
        parts.add(rec, g)?;
    }
    let (_, s) = parts.join()?;
    let after = api.fetch(&head.key)?.context("存档头已不存在")?;
    ensure!(
        head.value == after.value && head.uid == after.uid && head.key == after.key,
        "读取期间存档已发生变化，请重新查询"
    );
    Ok(s)
}

#[derive(Debug)]
pub struct Expired;
impl std::fmt::Display for Expired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Maker 登录已失效，请更新会话（401）")
    }
}
impl std::error::Error for Expired {}
