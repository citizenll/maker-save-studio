#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod input;
mod view;
use anyhow::{Context as _, Result, ensure};
use gpui::{prelude::*, *};
use maker_save_studio::{
    bbq::{self, EDIT, Snapshot, number},
    catalog::{self, Game},
    library::{Library, Op},
    maker::{self, Fetch, Job, Parts, Record, Session},
    vault,
};
use serde_json::Value as V;
use std::{fs, io::Write, path::PathBuf, sync::atomic::Ordering};
type Field = Entity<input::TextInput>;
fn value(f: &Field, cx: &App) -> String {
    f.read(cx).content.to_string()
}
fn watch(cx: &mut Context<Studio>, hint: &str, text: &str) -> Field {
    let f = input::field(cx, hint, text);
    cx.observe(&f, |_, _, cx| cx.notify()).detach();
    f
}
fn text(v: &V) -> String {
    v.as_str()
        .map(String::from)
        .unwrap_or_else(|| v.to_string())
}
fn json_rows(v: &V, path: &str, rows: &mut Vec<(String, String)>) {
    if rows.len() >= 30000 {
        return;
    }
    match v {
        V::Array(a) if !a.is_empty() => {
            for (i, x) in a.iter().enumerate() {
                json_rows(x, &format!("{path}/{i}"), rows);
                if rows.len() >= 30000 {
                    break;
                }
            }
        }
        V::Object(o) if !o.is_empty() => {
            for (k, x) in o {
                json_rows(
                    x,
                    &format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")),
                    rows,
                );
                if rows.len() >= 30000 {
                    break;
                }
            }
        }
        _ => rows.push((path.into(), text(v).chars().take(350).collect())),
    }
}
#[derive(Clone, PartialEq)]
enum Dialog {
    None,
    Connect,
    Keys,
    Diff,
    Versions,
    Edit(String),
    Reset,
    Project,
    Remove(String),
    Exit,
    Error(String),
}
#[derive(Clone)]
enum Act {
    Game(usize),
    Refresh,
    AddGame,
    Forget(String),
    ReloadAdapter,
    Open(Dialog),
    Close,
    Link,
    Logout,
    Sample,
    PickFile,
    Paste,
    Auto(bool),
    Key(String),
    Query,
    Lookup(String),
    Stop,
    ClearParts,
    Slot(usize),
    Tab(usize),
    Copy(String),
    Save(bool),
    Reset,
    Patch,
    Exit,
    Page(usize),
    Fold,
    Reveal,
    SearchFocus,
    LinkFile,
    Prompt,
    Adapter,
    LeaveAdapter,
    Toggle(String),
}
struct Opened {
    snap: Option<Snapshot>,
    base: V,
    raw: String,
    origin: String,
    uid: String,
    sample: bool,
    head: Option<Record>,
}
impl Opened {
    fn local(s: Snapshot, name: &str) -> Self {
        Self {
            origin: name.into(),
            uid: String::new(),
            base: V::Null,
            snap: Some(s),
            raw: String::new(),
            sample: false,
            head: None,
        }
    }
    fn cloud(h: Record, s: Snapshot) -> Self {
        let mut o = Self::local(s, &h.key);
        o.uid = h.uid.clone();
        o.head = Some(h);
        o
    }
    fn json(v: V, name: &str, uid: &str) -> Self {
        Self {
            raw: v.to_string(),
            base: v,
            origin: name.into(),
            uid: uid.into(),
            sample: false,
            snap: None,
            head: None,
        }
    }
    fn doc(&self) -> &V {
        self.snap.as_ref().map_or(&self.base, |s| &s.doc)
    }
    fn original(&self) -> &str {
        self.snap.as_ref().map_or(self.raw.as_str(), |s| &s.raw)
    }
}
struct Retrieved {
    doc: Opened,
    heads: Vec<Record>,
}
struct Studio {
    offline: Option<Game>,
    games: Vec<Game>,
    game: usize,
    library: Library,
    fold: bool,
    filter: Field,
    uid: Field,
    key: Field,
    find: Field,
    edit: Field,
    history: bool,
    session: Option<Session>,
    syncing: bool,
    library_state: String,
    session_busy: bool,
    expired: bool,
    job: Option<Job>,
    info: String,
    modal: Dialog,
    partial: Parts,
    heads: Vec<Record>,
    doc: Option<Opened>,
    slot: usize,
    tab: usize,
    forms: [Vec<Field>; 3],
    raw: Vec<(String, String)>,
    page: usize,
    changes: std::collections::BTreeMap<String, V>,
    last_file: Option<PathBuf>,
    focus: FocusHandle,
    exported: Vec<(String, String, String)>,
}
impl Studio {
    fn new(cx: &mut Context<Self>) -> Self {
        #[cfg(not(test))]
        let loaded = Library::load();
        #[cfg(test)]
        let loaded: Result<Library> = Ok(Library::default());
        let (library, notice) = match loaded {
            Ok(l) => (l, Dialog::None),
            Err(e) => (
                Library::default(),
                Dialog::Error(format!("游戏列表不可用 · {e:#}")),
            ),
        };
        #[cfg(not(test))]
        let games = library.games();
        #[cfg(test)]
        let games = {
            let mut second = catalog::builtin();
            second.title = "通用示例".into();
            second.folder = "generic".into();
            second.project_id = uuid::Uuid::new_v4().to_string();
            second.codec = "json".into();
            second.keys.clear();
            second.history.clear();
            vec![catalog::builtin(), second]
        };
        let mut me = Self {
            offline: None,
            games,
            game: 0,
            library,
            fold: false,
            filter: watch(cx, "搜索游戏", ""),
            uid: watch(cx, "输入玩家 UID", ""),
            key: watch(cx, "自动识别 · 4 份主档", ""),
            find: watch(cx, "搜索字段路径或值", ""),
            edit: input::field(cx, "新值", ""),
            history: false,
            session: None,
            syncing: false,
            library_state: String::new(),
            session_busy: false,
            expired: false,
            job: None,
            modal: notice,
            info: String::new(),
            partial: Parts::default(),
            heads: vec![],
            doc: None,
            slot: 1,
            tab: 0,
            forms: Default::default(),
            raw: vec![],
            page: 0,
            changes: Default::default(),
            last_file: None,
            focus: cx.focus_handle(),
            exported: vec![],
        };
        if me.games.first().is_some_and(Game::bbq) {
            me.demo(cx)
        } else if !me.games.is_empty() {
            let _ = me.switch(0, cx);
        }
        me
    }

    fn sync(&mut self, op: Op, cx: &mut Context<Self>) -> Result<()> {
        ensure!(!self.syncing, "正在核对游戏，请稍候");
        self.guard(cx)?;
        self.syncing = true;
        self.library_state = match op {
            Op::Add(_) => "正在添加游戏…",
            Op::Forget(_) => "正在移除登记…",
            Op::Refresh => "正在核对已添加游戏…",
        }
        .into();
        let mut next = self.library.clone();
        self.modal = Dialog::None;
        let task = cx.background_executor().spawn(async move {
            let focus = next.apply(&op)?;
            let games = next.games();
            Ok::<_, anyhow::Error>((next, games, focus, op))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |me, cx| {
                me.syncing = false;
                let update = (|| -> Result<()> {
                    let (next, games, focus, operation) = result?;
                    let added = focus.is_some();
                    let selected = focus
                        .as_ref()
                        .or_else(|| me.games.get(me.game).map(|g| &g.project_id));
                    let index = games.iter().position(|g| Some(&g.project_id) == selected);
                    ensure!(
                        !added || index.is_some(),
                        "添加期间项目发生变化，未写入游戏库。请重新选择项目。"
                    );
                    let reset = added
                        || (me.offline.is_none()
                            && index.is_none_or(|i| games.get(i) != me.games.get(me.game)));
                    if reset {
                        me.guard(cx)?;
                    }
                    next.save(&me.library)?;
                    let waiting = next
                        .projects
                        .iter()
                        .filter(|p| !p.warning.is_empty())
                        .count();
                    me.library = next;
                    me.games = games;
                    me.game = index.unwrap_or_default();
                    if reset {
                        me.offline = None;
                        me.doc = None;
                        me.modal = Dialog::None;
                        me.heads.clear();
                        me.partial = Parts::default();
                        me.uid = watch(cx, "输入玩家 UID", "");
                        me.reset(cx);
                        if !me.games.is_empty() {
                            me.switch(me.game, cx)?
                        }
                    }
                    if added {
                        me.filter = watch(cx, "搜索游戏", "");
                    }
                    me.library_state = if waiting > 0 {
                        format!("{waiting} 项待核对 · 查看游戏库")
                    } else if me.library.projects.is_empty() {
                        String::new()
                    } else {
                        "已核对 TapTap 上架状态".into()
                    };
                    match operation {
                        Op::Add(_) => {
                            me.info = if me.game().invalid.is_some() {
                                "已添加游戏，请修正适配文件"
                            } else if me.game().ui.is_none() {
                                "已添加游戏 · 可复制适配 Prompt 生成专属界面"
                            } else {
                                "已添加游戏 · 已载入适配"
                            }
                            .into();
                        }
                        Op::Forget(_) => {
                            me.info = "已从本机列表移除，项目文件未改动".into();
                        }
                        Op::Refresh if waiting > 0 => {
                            me.info = "部分游戏未能核验，请在游戏库管理中查看".into()
                        }
                        _ => {}
                    }
                    Ok(())
                })();
                if let Err(err) = update {
                    me.library_state = "游戏库未更新".into();
                    me.modal = Dialog::Error(format!("{err:#}"));
                }
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }
    fn reload_adapter(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        ensure!(
            !self.syncing && self.offline.is_none() && !self.games.is_empty(),
            "请在游戏库核验完成后选择已添加的游戏"
        );
        let game = self.game();
        let entry = self
            .library
            .projects
            .iter()
            .find(|p| p.bind.uuid == game.project_id)
            .context("游戏登记已失效")?;
        let candidate = entry.read()?;
        if candidate == *game && game.ui.is_some() {
            self.info = "当前适配已是最新版本".into();
            return Ok(());
        }
        if candidate != *game {
            self.games[self.game] = candidate;
            self.switch(self.game, cx)?;
        }
        if let Some(error) = &self.game().invalid {
            anyhow::bail!("适配文件错误 · {error}")
        }
        ensure!(
            self.game().ui.is_some(),
            "没有找到 v2 适配文件。请将右上角的适配 Prompt 粘贴给当前项目的 AI 助手，在项目根目录或 TTM 的 source 目录生成 save-studio.json。"
        );
        self.info = "适配已更新 · 请重新加载存档".into();
        Ok(())
    }
    fn bbq_index(&self) -> Result<usize> {
        self.games
            .iter()
            .position(Game::bbq)
            .context("此游戏库中没有已核实上线的烧烤摊")
    }
    fn game(&self) -> &Game {
        self.offline
            .as_ref()
            .unwrap_or_else(|| &self.games[self.game])
    }
    fn demo(&mut self, cx: &mut Context<Self>) {
        let Ok(i) = self.bbq_index() else { return };
        self.game = i;
        self.heads.clear();
        self.history = false;
        self.key = watch(cx, "自动识别 · 4 份主档", "");
        let mut o = Opened::local(bbq::sample(), "本地示例");
        o.sample = true;
        self.load(o, cx);
    }
    fn load(&mut self, o: Opened, cx: &mut Context<Self>) {
        self.modal = Dialog::None;
        self.info.clear();
        self.partial = Parts::default();
        self.last_file = None;
        self.tab = if o.snap.is_some() {
            0
        } else if self.game().ui.is_some() {
            3
        } else {
            2
        };
        self.slot = (1..=3)
            .find(|k| o.doc()["slots"][k.to_string()].is_object())
            .unwrap_or(1);
        if !o.uid.is_empty() {
            self.uid = watch(cx, "输入玩家 UID", &o.uid)
        }
        self.doc = Some(o);
        self.reset(cx)
    }
    fn reset(&mut self, cx: &mut Context<Self>) {
        self.exported.clear();
        self.changes.clear();
        self.forms = Default::default();
        self.page = 0;
        self.raw.clear();
        self.find = watch(cx, "搜索字段路径或值", "");
        cx.observe(&self.find, |s, _, cx| {
            s.page = 0;
            cx.notify()
        })
        .detach();
        if let Some(o) = &self.doc {
            if let Some(s) = &o.snap {
                for k in 1..=3 {
                    let c = &s.doc["slots"][k.to_string()]["career"];
                    if c.is_object() {
                        self.forms[k - 1] = EDIT
                            .iter()
                            .map(|(key, _)| watch(cx, "", &bbq::display(key, &c[*key])))
                            .collect()
                    }
                }
            }
            json_rows(o.doc(), "", &mut self.raw);
        }
    }
    fn diff(&self, cx: &App) -> Vec<(String, String, String)> {
        let mut out = vec![];
        let Some(o) = &self.doc else { return out };
        for (i, fields) in self.forms.iter().enumerate() {
            for ((k, title), f) in EDIT.iter().zip(fields) {
                let s = bbq::display(k, &o.doc()["slots"][(i + 1).to_string()]["career"][*k]);
                let t = value(f, cx);
                if s != t {
                    out.push((format!("{} 号档 · {title}", i + 1), s, t))
                }
            }
        }
        for (p, v) in &self.changes {
            if let Some(old) = o.doc().pointer(p) {
                out.push((
                    self.game()
                        .ui
                        .as_ref()
                        .and_then(|ui| ui.editor(p))
                        .map(|f| f.label().to_owned())
                        .unwrap_or_else(|| p.clone()),
                    text(old),
                    text(v),
                ))
            }
        }
        out
    }
    fn encoded(&self, cx: &App, original: bool) -> Result<String> {
        let o = self.doc.as_ref().context("尚未加载存档")?;
        ensure!(!o.sample, "本地示例仅演示界面，请导入真实存档后再导出");
        if original || self.diff(cx).is_empty() {
            return Ok(o.original().to_string());
        }
        let mut doc = o.doc().clone();
        if let Some(s) = &o.snap {
            for (i, fields) in self.forms.iter().enumerate() {
                if fields.is_empty() {
                    continue;
                }
                let c = &mut doc["slots"][(i + 1).to_string()]["career"];
                *c = bbq::edited(c, &fields.iter().map(|f| value(f, cx)).collect::<Vec<_>>())
                    .with_context(|| format!("{} 号档", i + 1))?;
            }
            bbq::validate(&doc)?;
            let raw = bbq::encode(s.seq, &doc)?;
            let verify = Snapshot::decode(raw.clone())?;
            ensure!(verify.doc == doc, "导出校验失败");
            Ok(raw)
        } else {
            ensure!(self.game().invalid.is_none(), "适配错误，禁止导出修改");
            if let Some(ui) = &self.game().ui {
                ui.check_changes(&doc, &self.changes)?
            }
            for (p, v) in &self.changes {
                *doc.pointer_mut(p).context("字段路径失效")? = v.clone()
            }
            self.game().encode(doc, &o.raw)
        }
    }
    fn guard(&self, cx: &App) -> Result<()> {
        ensure!(self.job.is_none(), "正在查询，请先取消");
        let diff = self.diff(cx);
        ensure!(
            diff.is_empty() || diff == self.exported,
            "当前有本地修改，请先导出副本或还原草稿。"
        );
        Ok(())
    }
    fn import(&mut self, files: Vec<(String, String)>, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        ensure!(
            self.offline.is_some() || !self.games.is_empty(),
            "请先选择适配文件"
        );
        let mut parts = self.partial.clone();
        let mut total = 0;
        let single = files.len() == 1;
        for (name, raw) in files {
            total += raw.len();
            ensure!(total <= 16_000_000, "本次导入超过 16 MB");
            let s = raw.trim_start_matches('\u{feff}').trim();
            if s.starts_with("BQ1 ") {
                ensure!(single, "请单独打开 BQ1 文件");
                let snap = Snapshot::decode(s.to_owned())?;
                if !self.game().bbq() {
                    ensure!(self.offline.is_none(), "请先选择 BQ1 适配");
                    self.game = self.bbq_index()?;
                }
                self.heads.clear();
                self.history = false;
                self.key = watch(cx, "自动识别 · 4 份主档", "");
                self.load(Opened::local(snap, &name), cx);
                return Ok(());
            }
            ensure!(
                !s.to_ascii_lowercase().contains("authorization:") && !s.starts_with("curl "),
                "此处只接受存档。登录 cURL 请在「连接 Maker」中使用。"
            );
            let data: V = serde_json::from_str(s).context("请导入 BQ1 文件或有效的 JSON 响应")?;
            if self.game().bundle && self.game().keys.iter().all(|k| data.get(k).is_some()) {
                ensure!(single, "请导入一份组合 JSON 对象");
                return self.load_json(data, &name, "", Some(s), cx);
            }
            let rows = if let Some(a) = data
                .as_array()
                .filter(|a| !a.is_empty() && a.iter().all(|x| x.get("save").is_some()))
            {
                a.clone()
            } else {
                vec![data]
            };
            for x in rows {
                if x.get("save")
                    .is_none_or(|q| q.get("key").is_none() || q.get("sceId").is_none())
                {
                    ensure!(
                        single && !self.game().bbq(),
                        "烧烤摊需要完整的 BQ1 文件，或含 save 的官方响应"
                    );
                    self.heads.clear();
                    return self.load_json(x, &name, "", Some(s), cx);
                }
                let r = Record::parse(&x)?;
                if !self.game().bbq() {
                    ensure!(single && !self.game().bbq(), "请在对应游戏下导入此 Key");
                    self.heads.clear();
                    ensure!(
                        !self.game().bundle,
                        "组合模式请导入完整的 Key 对象或在线查询"
                    );
                    ensure!(
                        self.game().version != 2
                            || self
                                .game()
                                .keys
                                .iter()
                                .chain(&self.game().history)
                                .any(|k| k == &r.key),
                        "响应 Key 与当前适配不符"
                    );
                    return self.load_json(r.value, &r.key, &r.uid, None, cx);
                }
                parts.add(r, self.game())?;
            }
        }
        let missing = parts.missing()?;
        let r = parts.records.values().next().context("请选择存档文件")?;
        let root = r.name().to_string();
        let uid = r.uid.clone();
        let full = if missing.is_empty() {
            Some(parts.join()?)
        } else {
            None
        };
        ensure!(self.game().bbq(), "请先选择 BQ1 适配");
        self.history = false;
        self.heads.clear();
        self.key = watch(cx, "自动识别 · 4 份主档", &root);
        self.uid = watch(cx, "输入玩家 UID", &uid);
        if let Some((h, s)) = full {
            self.load(Opened::cloud(h, s), cx);
        } else {
            self.doc = None;
            self.reset(cx);
            self.partial = parts;
            self.modal = Dialog::None;
            self.info.clear();
        }
        Ok(())
    }
    fn report(&mut self, r: Result<()>, cx: &mut Context<Self>) {
        if let Err(e) = r {
            self.modal = Dialog::Error(format!("{e:#}"))
        }
        cx.notify()
    }
    fn query(&mut self, selected: Option<String>, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        ensure!(!self.games.is_empty(), "游戏库中没有已上线的项目");
        ensure!(self.offline.is_none(), "离线预览不会发起网络请求");
        ensure!(self.game().invalid.is_none(), "适配文件无效，请修正后刷新");
        self.library.current(self.game())?;
        let mut uid = value(&self.uid, cx).trim().to_string();
        let mut key = value(&self.key, cx).trim().to_string();
        if let Some(k) = &selected {
            key = k.clone();
            uid = self
                .heads
                .iter()
                .find(|r| r.key == key)
                .context("版本已失效")?
                .uid
                .clone()
        }
        ensure!(maker::valid_uid(&uid), "请先填写数字格式的玩家 UID");
        let g = self.game().clone();
        let hist = self.history;
        if g.bbq() && !key.is_empty() {
            key = key.split(".c").next().unwrap().to_string();
            ensure!(
                g.keys.iter().chain(&g.history).any(|x| x == &key),
                "请选择主档或历史备份 Key"
            );
        } else if !g.bbq() && !g.bundle {
            ensure!(catalog::valid_key(&key), "请填写此项目的完整存档 Key");
            ensure!(
                g.version != 2 || g.keys.iter().chain(&g.history).any(|k| k == &key),
                "请选择适配声明的完整 Key"
            )
        }
        if self.expired {
            self.modal = Dialog::Connect;
            return Ok(());
        }
        let Some(session) = self.session.clone() else {
            self.modal = Dialog::Connect;
            return Ok(());
        };
        let job = Job::default();
        job.note("正在连接 Maker".into());
        self.job = Some(job.clone());
        self.modal = Dialog::None;
        self.info.clear();
        let worker = job.clone();
        let previous = if selected.is_some() {
            self.heads.clone()
        } else {
            vec![]
        };
        let task = cx.background_executor().spawn(async move {
            let mut api = maker::Client::new(&g, &uid, session, worker)?;
            if g.bundle {
                let obj = maker::read_bundle(&mut api, &g, &uid)?;
                let mut doc = Opened::json(obj, "组合存档", &uid);
                doc.base = g.decode(doc.base)?;
                return Ok(Retrieved { doc, heads: vec![] });
            }
            if !g.bbq() {
                let r = api.fetch(&key)?.context("此 Key 未找到存档")?;
                return Ok(Retrieved {
                    doc: {
                        let mut o = Opened::json(r.value, &key, &uid);
                        o.base = g.decode(o.base)?;
                        o
                    },
                    heads: vec![],
                });
            }
            let keys = if key.is_empty() {
                if hist {
                    g.history.clone()
                } else {
                    g.keys.clone()
                }
            } else {
                vec![key]
            };
            let mut list = maker::heads(&mut api, &keys)?;
            let h = list[0].clone();
            if !previous.is_empty() {
                ensure!(
                    previous
                        .iter()
                        .any(|x| x.key == h.key && x.value == h.value),
                    "所选记录已更新，请重新查询"
                );
                list = previous;
            }
            let snap = maker::download(&mut api, &g, h.clone())?;
            Ok::<_, anyhow::Error>(Retrieved {
                doc: Opened::cloud(h, snap),
                heads: list,
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |me, cx| {
                me.job = None;
                if result.as_ref().is_err_and(|e| e.is::<maker::Expired>()) {
                    me.expired = true;
                    me.info = "会话已失效，请更新 Maker 授权".into();
                    me.modal = Dialog::Connect;
                    cx.notify();
                    return;
                }
                let r = job
                    .check()
                    .and_then(|_| result)
                    .and_then(|result| {
                        me.guard(cx)?;
                        Ok(result)
                    })
                    .map(|result| {
                        me.heads = result.heads;
                        me.load(result.doc, cx);
                        me.info = if me.game().ui.is_some() && !me.game().bbq() {
                            "已读取存档".into()
                        } else {
                            "已读取并校验".into()
                        };
                    });
                me.report(r, cx);
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
                if !this
                    .update(cx, |s, cx| {
                        cx.notify();
                        s.job.is_some()
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        Ok(())
    }
    fn save(&mut self, original: bool, cx: &mut Context<Self>) -> Result<()> {
        let bytes = self.encoded(cx, original)?;
        let saved_diff = self.diff(cx);
        let o = self.doc.as_ref().unwrap();
        let file = format!(
            "{}_{}_{}.{}",
            if self.game().bbq() { "BBQ" } else { "Maker" },
            if o.uid.is_empty() { "local" } else { &o.uid },
            if original { "original" } else { "draft" },
            if o.snap.is_some() { "sav" } else { "json" }
        );
        let dir =
            PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Documents");
        let result = cx.prompt_for_new_path(&dir, Some(&file));
        cx.spawn(async move |this, cx| {
            if let Ok(path) = result.await {
                let _ = this.update(cx, |me, cx| {
                    let r = (|| -> Result<()> {
                        let Some(p) = path? else { return Ok(()) };
                        let mut f = fs::File::create_new(&p)
                            .context("无法新建文件。为保护已有存档，请使用新文件名")?;
                        f.write_all(bytes.as_bytes())?;
                        f.sync_all()?;
                        drop(f);
                        ensure!(fs::read(&p)? == bytes.as_bytes(), "读回文件不一致");
                        if !original {
                            me.exported = saved_diff;
                        }
                        me.modal = Dialog::None;
                        me.info = "已导出并校验 · 打开文件位置".into();
                        me.last_file = Some(p);
                        Ok(())
                    })();
                    me.report(r, cx)
                });
            }
        })
        .detach();
        Ok(())
    }
    fn pick(&mut self, folder: bool, auth: bool, cx: &mut Context<Self>) -> Result<()> {
        if !auth {
            self.guard(cx)?
        }
        let future = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder && !auth,
            prompt: Some(
                if folder {
                    "添加这款游戏 · 选择单个 Maker 项目或 TTM 工作区"
                } else if auth {
                    "选择官方查询 cURL 文本"
                } else {
                    "选择存档或响应文件"
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(answer) = future.await {
                let _ = this.update(cx, |me, cx| {
                    let r = (|| -> Result<()> {
                        let Some(paths) = answer? else { return Ok(()) };
                        ensure!(!paths.is_empty() && paths.len() <= 65, "最多选择 65 个文件");
                        if folder {
                            let path = &paths[0];
                            me.sync(Op::Add(path.clone()), cx)?;
                            me.modal = Dialog::None;
                        } else {
                            let mut files = vec![];
                            let mut total = 0u64;
                            for path in paths {
                                let meta = fs::metadata(&path)?;
                                total = total.saturating_add(meta.len());
                                ensure!(
                                    meta.is_file() && total <= if auth { 100000 } else { 16000000 },
                                    "文件超出限制"
                                );
                                files.push((
                                    path.file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .to_string(),
                                    fs::read_to_string(&path)?,
                                ))
                            }
                            if auth {
                                me.connect(&files[0].1, cx)?
                            } else {
                                me.import(files, cx)?
                            }
                        }
                        Ok(())
                    })();
                    me.report(r, cx)
                });
            }
        })
        .detach();
        Ok(())
    }

    fn connect(&mut self, s: &str, cx: &mut Context<Self>) -> Result<()> {
        let next = Session::parse(s)?;
        self.persist(Some(next), cx);
        Ok(())
    }
    fn persist(&mut self, next: Option<Session>, cx: &mut Context<Self>) {
        self.session_busy = true;
        let task = cx.background_executor().spawn(async move {
            if let Some(s) = &next {
                vault::save(s)?
            } else {
                vault::forget()?
            }
            Ok::<_, anyhow::Error>(next)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |me, cx| {
                me.session_busy = false;
                let r = result.map(|session| {
                    me.expired = false;
                    me.session = session;
                    me.modal = Dialog::None;
                    me.info = if me.session.is_some() {
                        "已保存到 Windows 凭据管理器"
                    } else {
                        "已断开并移除本机保存的会话"
                    }
                    .into()
                });
                me.report(r, cx)
            });
        })
        .detach();
    }
    fn load_json(
        &mut self,
        data: V,
        name: &str,
        uid: &str,
        raw: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let mut o = Opened::json(data, name, uid);
        if let Some(raw) = raw {
            o.raw = raw.into()
        }
        o.base = self.game().decode(o.base)?;
        self.heads.clear();
        self.load(o, cx);
        Ok(())
    }
    fn preview(&mut self, game: Game, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        game.validate()?;
        ensure!(game.ui.is_some(), "预览需要 v2 适配文件");
        let mut o = Opened::json(game.sample.clone(), "适配示例", "");
        o.sample = true;
        self.offline = Some(game);
        self.uid = watch(cx, "输入玩家 UID", "");
        self.heads.clear();
        self.load(o, cx);
        Ok(())
    }
    fn choose_adapter(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        let next = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("选择 save-studio.json 或示例适配文件".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(choice) = next.await {
                let _ = this.update(cx, |me, cx| {
                    let r = (|| -> Result<()> {
                        let Some(paths) = choice? else { return Ok(()) };
                        let path = paths.first().context("请选择适配文件")?;
                        ensure!(
                            fs::metadata(path)?.len() <= 262144,
                            "适配文件不能超过 256 KiB"
                        );
                        me.preview(Game::parse(&fs::read_to_string(path)?)?, cx)
                    })();
                    me.report(r, cx)
                });
            }
        })
        .detach();
        Ok(())
    }
    fn switch(&mut self, i: usize, cx: &mut Context<Self>) -> Result<()> {
        self.guard(cx)?;
        ensure!(i < self.games.len(), "游戏列表已更新");
        self.offline = None;
        self.game = i;
        self.modal = Dialog::None;
        self.heads.clear();
        self.history = false;
        self.info.clear();
        self.key = if self.game().bbq() {
            watch(cx, "自动识别 · 4 份主档", "")
        } else {
            watch(
                cx,
                "填写完整存档 Key",
                self.game().keys.first().map_or("", |s| s),
            )
        };
        self.uid = watch(cx, "输入玩家 UID", "");
        self.partial = Parts::default();
        self.doc = None;
        self.reset(cx);
        Ok(())
    }
    fn exec(&mut self, a: Act, w: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        if self.session_busy
            || (self.job.is_some() && !matches!(a, Act::Stop | Act::Exit | Act::Close))
        {
            return Ok(());
        }
        match a {
            Act::Prompt => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    include_str!("../protocol/适配Prompt.txt").to_string(),
                ));
                self.info = "已复制适配 Prompt，粘贴到目标 Maker 项目的 AI 助手即可".into();
            }
            Act::Adapter => self.choose_adapter(cx)?,
            Act::LeaveAdapter => {
                self.guard(cx)?;
                self.offline = None;
                self.doc = None;
                self.partial = Parts::default();
                self.info.clear();
                self.uid = watch(cx, "输入玩家 UID", "");
                self.reset(cx);
                if !self.games.is_empty() {
                    self.switch(self.game.min(self.games.len() - 1), cx)?
                }
            }
            Act::Toggle(p) => {
                let old = self
                    .doc
                    .as_ref()
                    .and_then(|o| o.doc().pointer(&p))
                    .context("无对应字段")?;
                let f = self
                    .game()
                    .ui
                    .as_ref()
                    .and_then(|ui| ui.editor(&p))
                    .context("未授权编辑")?;
                let new = V::Bool(
                    !self
                        .changes
                        .get(&p)
                        .unwrap_or(old)
                        .as_bool()
                        .context("需要布尔值")?,
                );
                f.validate_edit(&new)?;
                if old == &new {
                    self.changes.remove(&p);
                } else {
                    self.changes.insert(p, new);
                }
            }
            Act::Game(i) => self.switch(i, cx)?,
            Act::Fold => self.fold = !self.fold,
            Act::Refresh => self.sync(Op::Refresh, cx)?,
            Act::AddGame => {
                ensure!(!self.syncing, "正在核对已添加的游戏，请稍候");
                self.pick(true, false, cx)?;
            }
            Act::Forget(id) => self.sync(Op::Forget(id), cx)?,
            Act::ReloadAdapter => self.reload_adapter(cx)?,
            Act::PickFile => self.pick(false, false, cx)?,
            Act::LinkFile => self.pick(false, true, cx)?,
            Act::Open(d) => {
                if let Dialog::Edit(p) = &d {
                    let v = self
                        .changes
                        .get(p)
                        .or_else(|| self.doc.as_ref()?.doc().pointer(p))
                        .context("字段不存在")?;
                    self.edit = input::field(cx, "新值", &text(v));
                    self.edit.focus_handle(cx).focus(w, cx);
                } else {
                    self.focus.focus(w, cx)
                }
                self.modal = d
            }
            Act::Patch => {
                if let Dialog::Edit(p) = &self.modal {
                    let v = self
                        .doc
                        .as_ref()
                        .and_then(|o| o.doc().pointer(p))
                        .context("路径无效")?;
                    ensure!(self.game().invalid.is_none(), "适配文件错误，不能编辑");
                    let raw = value(&self.edit, cx);
                    let val = if v.is_string() {
                        V::String(raw)
                    } else {
                        let x: V = serde_json::from_str(&raw).context("请输入合法的同类型值")?;
                        ensure!(
                            v.is_number() && x.is_number() || v.is_boolean() && x.is_boolean(),
                            "字段类型必须保持不变"
                        );
                        x
                    };
                    if let Some(ui) = &self.game().ui {
                        let field = ui.editor(p).context("此路径未声明为可编辑")?;
                        field.validate_edit(v)?;
                        field.validate_edit(&val)?;
                    }
                    if v == &val {
                        self.changes.remove(p);
                    } else {
                        self.changes.insert(p.clone(), val);
                    }
                    self.modal = Dialog::None
                }
            }
            Act::Close => {
                self.modal = Dialog::None;
                self.focus.focus(w, cx)
            }
            Act::Exit => {
                if let Some(j) = &self.job {
                    j.cancel.store(true, Ordering::Relaxed)
                }
                cx.quit()
            }
            Act::Link => self.connect(
                &cx.read_from_clipboard()
                    .and_then(|x| x.text())
                    .context("剪贴板里没有文字")?,
                cx,
            )?,
            Act::Logout => self.persist(None, cx),
            Act::Sample => {
                self.guard(cx)?;
                if self.offline.is_some() || !self.game().bbq() {
                    self.preview(self.game().clone(), cx)?
                } else {
                    self.demo(cx)
                }
            }
            Act::Paste => {
                let s = cx
                    .read_from_clipboard()
                    .and_then(|x| x.text())
                    .context("剪贴板里没有文字")?;
                self.import(vec![("剪贴板".into(), s)], cx)?
            }
            Act::Auto(h) => {
                self.history = h;
                self.key = watch(
                    cx,
                    if h {
                        "自动识别 · 7 份历史"
                    } else {
                        "自动识别 · 4 份主档"
                    },
                    "",
                );
                self.modal = Dialog::None
            }
            Act::Key(k) => {
                self.history = false;
                self.key = watch(cx, "存档 Key", &k);
                self.modal = Dialog::None
            }
            Act::Query => self.query(None, cx)?,
            Act::Lookup(k) => self.query(Some(k), cx)?,
            Act::Stop => {
                if let Some(j) = &self.job {
                    j.cancel.store(true, Ordering::Relaxed);
                    j.note("正在取消…".into())
                }
            }
            Act::ClearParts => {
                self.partial = Parts::default();
                self.info.clear()
            }
            Act::Slot(k) => {
                self.slot = k;
                self.tab = 0;
                self.page = 0
            }
            Act::Tab(t) => {
                self.tab = t;
                self.page = 0
            }
            Act::Page(p) => self.page = p,
            Act::Copy(s) => {
                cx.write_to_clipboard(ClipboardItem::new_string(s));
                self.info = "已复制到剪贴板".into()
            }
            Act::Save(b) => self.save(b, cx)?,
            Act::Reset => {
                self.reset(cx);
                self.modal = Dialog::None;
                self.info = "已还原至导入时的数据".into()
            }
            Act::Reveal => {
                if let Some(f) = &self.last_file {
                    cx.reveal_path(f)
                }
            }
            Act::SearchFocus => self.uid.focus_handle(cx).focus(w, cx),
        }
        Ok(())
    }
    fn act(&mut self, a: Act, w: &mut Window, cx: &mut Context<Self>) {
        let r = self.exec(a, w, cx);
        if self.job.is_some() {
            self.focus.focus(w, cx)
        }
        self.report(r, cx)
    }
}
fn main() {
    let saved = vault::load();
    gpui_platform::application()
        .with_assets(view::Icons)
        .run(move |cx: &mut App| {
            input::init(cx);
            let bounds = Bounds::centered(None, size(px(1300.), px(850.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.), px(620.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Maker Save Studio  ·  存档工作台".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let opening = cx.open_window(options, move |w, cx| {
                let app = cx.new(|cx| {
                    let mut studio = Studio::new(cx);
                    match saved {
                        Ok(v) => studio.session = v,
                        Err(e) => studio.info = format!("读取本机会话失败 · {e}"),
                    }
                    if !studio.library.projects.is_empty() {
                        let _ = studio.sync(Op::Refresh, cx);
                    }
                    studio
                });
                let weak = app.downgrade();
                w.on_window_should_close(cx, move |_, cx| {
                    weak.update(cx, |s, cx| {
                        let diff = s.diff(cx);
                        if !diff.is_empty() && diff != s.exported {
                            s.modal = Dialog::Exit;
                            cx.notify();
                            false
                        } else {
                            if let Some(j) = &s.job {
                                j.cancel.store(true, Ordering::Relaxed)
                            }
                            true
                        }
                    })
                    .unwrap_or(true)
                });
                app.read(cx).focus.clone().focus(w, cx);
                app
            });
            cx.spawn(async move |cx| {
                let _ = opening.await?;
                cx.update(|cx| cx.activate(true));
                anyhow::Ok(())
            })
            .detach_and_log_err(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
        });
}

#[cfg(all(test, feature = "visual-test"))]
mod visual;
