//! One explicit registration per Maker UUID. Never enumerate directories.
use crate::{
    catalog::{self, Game},
    listings::{Binding, Verifier},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub bind: Binding,
    pub title: String,
    pub checked: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub warning: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub version: u8,
    pub projects: Vec<Entry>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 2,
            projects: vec![],
        }
    }
}
#[derive(Clone, Debug)]
pub enum Op {
    Add(PathBuf),
    Refresh,
    Forget(String),
}
const TTL: u64 = 86400;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn file() -> PathBuf {
    catalog::config_dir().join("library-v2.json")
}
impl Entry {
    pub fn read(&self) -> Result<Game> {
        let mut g = catalog::project(&self.path)?;
        ensure!(
            g.binding.as_ref() == Some(&self.bind),
            "本地项目绑定已变化，请核对后重新添加"
        );
        g.title = self.title.clone();
        Ok(g)
    }
    pub fn available(&self, time: u64) -> bool {
        self.checked > 0 && time >= self.checked && time - self.checked < TTL
    }
}
impl Library {
    pub fn load() -> Result<Self> {
        Self::load_from(&file())
    }
    fn load_from(path: &Path) -> Result<Self> {
        let raw = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        let library: Self = serde_json::from_slice(&raw).context("游戏列表损坏，原文件已保留")?;
        let mut ids = HashSet::new();
        ensure!(
            library.version == 2
                && library
                    .projects
                    .iter()
                    .all(|p| p.path.is_absolute() && ids.insert(&p.bind.uuid)),
            "游戏列表版本、路径或项目标识无效"
        );
        Ok(library)
    }
    pub fn current(&self, game: &Game) -> Result<()> {
        let entry = self
            .projects
            .iter()
            .find(|p| p.bind.uuid == game.project_id)
            .context("项目未在本机游戏库登记")?;
        ensure!(
            entry.available(now()),
            "上架核验已过期，请在游戏库管理中重新核对"
        );
        ensure!(entry.read()? == *game, "适配或项目已更改，请先重载适配");
        Ok(())
    }
    pub fn save(&self, previous: &Self) -> Result<()> {
        self.save_to(&file(), previous)
    }
    fn save_to(&self, path: &Path, previous: &Self) -> Result<()> {
        fs::create_dir_all(path.parent().context("无效的游戏库路径")?)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()
            .context("其他窗口正在更新游戏库，请稍后再试")?;
        ensure!(
            &Self::load_from(path)? == previous,
            "另一窗口已更新游戏库，请重新打开程序。未覆盖本机配置"
        );
        let tmp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        let mut f = fs::File::create_new(&tmp)?;
        let result = (|| -> Result<()> {
            f.write_all(&serde_json::to_vec_pretty(self)?)?;
            f.sync_all()?;
            drop(f);
            ensure!(Self::load_from(&tmp)? == *self, "游戏列表读回不一致");
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }
    pub fn games(&self) -> Vec<Game> {
        let time = now();
        self.projects
            .iter()
            .filter(|p| p.available(time))
            .filter_map(|p| p.read().ok())
            .collect()
    }
    /// Only a positive official response can add a project or renew its last verified time.
    pub fn apply(&mut self, op: &Op) -> Result<Option<String>> {
        let mut verifier = Verifier::default();
        self.apply_with(op, |b| verifier.title(b))
    }
    fn apply_with(
        &mut self,
        op: &Op,
        mut verify: impl FnMut(&Binding) -> Result<Option<String>>,
    ) -> Result<Option<String>> {
        match op {
            Op::Add(path) => {
                let path = catalog::project_root(path)?;
                let game = catalog::project(&path)?;
                let bind = game.binding.context("缺少上架信息")?;
                ensure!(
                    self.projects
                        .iter()
                        .all(|p| p.path != path || p.bind == bind),
                    "该目录已绑定其他游戏，请先核对并移除旧登记"
                );
                let existing = self.projects.iter().position(|p| p.bind.uuid == bind.uuid);
                if let Some(i) = existing {
                    ensure!(
                        self.projects[i].bind == bind,
                        "项目的应用绑定已变更，请确认后移除原登记再添加"
                    );
                }
                let title = verify(&bind)?
                    .context("未确认游戏已上架，或 Maker 绑定不匹配。未添加到游戏库。")?;
                let id = bind.uuid.clone();
                let item = Entry {
                    path,
                    bind,
                    title,
                    checked: now(),
                    warning: String::new(),
                };
                if let Some(i) = existing {
                    self.projects[i] = item;
                } else {
                    self.projects.push(item);
                }
                Ok(Some(id))
            }
            Op::Forget(id) => {
                let i = self
                    .projects
                    .iter()
                    .position(|p| &p.bind.uuid == id)
                    .context("项目已移除")?;
                self.projects.remove(i);
                Ok(None)
            }
            Op::Refresh => {
                for entry in &mut self.projects {
                    if let Err(e) = entry.read() {
                        entry.checked = 0;
                        entry.warning = e.to_string();
                        continue;
                    }
                    match verify(&entry.bind) {
                        Ok(Some(title)) => {
                            entry.title = title;
                            entry.checked = now();
                            entry.warning.clear();
                        }
                        Ok(None) => {
                            entry.checked = 0;
                            entry.warning = "未上架或应用绑定不匹配".into();
                        }
                        Err(e) => entry.warning = e.to_string(),
                    }
                }
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_project(p: &Path, id: &str, app: u64) -> Result<()> {
        fs::create_dir_all(p.join(".maker-mcp"))?;
        fs::create_dir_all(p.join(".project"))?;
        fs::write(
            p.join(".maker-mcp/config.json"),
            json!({"project_id":id}).to_string(),
        )?;
        fs::write(
            p.join(".project/project.json"),
            json!({"project_id":"m_fixture", "taptap_publish":{"developer_id":1,"app_id":app}})
                .to_string(),
        )?;
        Ok(())
    }
    fn live(b: &Binding) -> Result<Option<String>> {
        Ok(Some(format!("Game {}", b.app)))
    }
    #[test]
    fn add_one_reopen_relocate_and_forget_only_removes_registration() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let first = root.join("one");
        let moved = root.join("replacement");
        let second = root.join("another");
        let db = root.join("library.json");
        let a = uuid::Uuid::new_v4().to_string();
        let b = uuid::Uuid::new_v4().to_string();
        make_project(&first, &a, 11)?;
        make_project(&moved, &a, 11)?;
        make_project(&second, &b, 12)?;
        let mut lib = Library::load_from(&db)?;
        assert!(
            lib.apply_with(&Op::Add(root.into()), |_| panic!(
                "must not enumerate parent"
            ))
            .is_err()
        );
        lib.apply_with(&Op::Add(first.clone()), |bind| {
            assert_eq!(bind.app, 11);
            live(bind)
        })?;
        assert_eq!(lib.games().len(), 1);
        lib.save_to(&db, &Library::default())?;
        let disk = Library::load_from(&db)?;
        assert_eq!(lib, disk);
        lib.apply_with(&Op::Add(first.clone()), live)?;
        lib.apply_with(&Op::Add(moved.clone()), live)?;
        assert_eq!(lib.projects.len(), 1);
        assert_eq!(lib.projects[0].path, moved);
        lib.apply_with(&Op::Add(second), live)?;
        assert_eq!(lib.games().len(), 2);
        lib.apply_with(&Op::Forget(a), |_| panic!("removal must be offline"))?;
        assert_eq!(lib.games()[0].project_id, b);
        assert!(moved.join(".project/project.json").exists());
        lib.save_to(&db, &disk)?;
        assert!(disk.save_to(&db, &disk).is_err());
        assert_eq!(Library::load_from(&db)?, lib);
        Ok(())
    }
    #[test]
    fn failed_add_or_project_swap_cannot_grant_access() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path();
        let id = uuid::Uuid::new_v4().to_string();
        make_project(p, &id, 12)?;
        let add = Op::Add(p.to_owned());
        let mut lib = Library::default();
        assert!(lib.apply_with(&add, |_| Ok(None)).is_err());
        assert!(
            lib.apply_with(&add, |_| anyhow::bail!("CLI unavailable"))
                .is_err()
        );
        assert!(lib.projects.is_empty());
        lib.apply_with(&add, live)?;
        make_project(p, &id, 13)?;
        assert!(lib.games().is_empty());
        assert!(lib.apply_with(&add, live).is_err());
        lib.apply_with(&Op::Refresh, |_| panic!("reject before CLI"))?;
        assert_eq!(lib.projects[0].checked, 0);
        Ok(())
    }
    #[test]
    fn no_cache_extension_on_cli_failure_and_explicit_delisting_hides_project() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path();
        make_project(p, &uuid::Uuid::new_v4().to_string(), 12)?;
        let mut lib = Library::default();
        lib.apply_with(&Op::Add(p.to_owned()), live)?;
        let checked = lib.projects[0].checked;
        lib.apply_with(&Op::Refresh, |_| anyhow::bail!("offline"))?;
        assert_eq!(lib.projects[0].checked, checked);
        assert!(!lib.projects[0].warning.is_empty());
        assert!(!lib.projects[0].available(checked + TTL));
        assert!(!lib.projects[0].available(checked - 1));
        lib.apply_with(&Op::Refresh, |_| Ok(None))?;
        assert!(lib.games().is_empty());
        assert_eq!(lib.projects.len(), 1);
        lib.apply_with(&Op::Refresh, live)?;
        assert_eq!(lib.games().len(), 1);
        Ok(())
    }
}
