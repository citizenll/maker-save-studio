//! Join local Maker UUID, Spark project, developer and app IDs with the read-only TapTap catalogue.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value as V;
use std::{
    collections::HashMap,
    fs,
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
pub struct Binding {
    pub dev: u64,
    pub app: u64,
    pub spark: String,
    pub uuid: String,
}
pub fn binding(dir: &Path, uuid: &str) -> Option<Binding> {
    let path = dir.join(".project/project.json");
    if fs::metadata(&path).ok()?.len() > 4_000_000 {
        return None;
    }
    let json = fs::read_to_string(path).ok()?;
    let v: V = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let p = &v["taptap_publish"];
    let spark = v["project_id"].as_str()?;
    let num = |x: &V| {
        x.as_u64()
            .or_else(|| x.as_str()?.parse().ok())
            .filter(|v| *v != 0)
    };
    if !spark.starts_with("m_") && !spark.starts_with("p_") {
        return None;
    }
    Some(Binding {
        dev: num(&p["developer_id"])?,
        app: num(&p["app_id"])?,
        spark: spark.into(),
        uuid: uuid.into(),
    })
}
fn cli_path() -> Result<PathBuf> {
    let mut paths = vec![];
    if let Some(dir) = std::env::var_os("NVM_SYMLINK") {
        paths.push(PathBuf::from(dir))
    }
    if let Some(dir) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(dir).join("nodejs"))
    }
    if let Some(dir) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(dir).join("npm"))
    }
    if let Some(env_path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&env_path).filter(|d| d.is_absolute()) {
            let installed = d.join("taptap-cli.exe");
            if installed.is_file() {
                return Ok(installed);
            }
            paths.push(d);
        }
    }
    paths
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join("node_modules/@taptap/cli/bin/taptap-cli-windows-amd64.exe"))
        .find(|p| p.is_file())
        .context("找不到 TapTap CLI，请检查本机安装")
}
fn cli(exe: &Path, args: &[&str]) -> Result<V> {
    // No shell or auth on argv. Drain stdout while waiting to avoid blocking on a full pipe.
    let mut ch = Command::new(exe)
        .args(args)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("无法启动 TapTap CLI")?;
    let stdout = ch.stdout.take().unwrap();
    let stream = std::thread::spawn(move || {
        let mut buf = vec![];
        stdout.take(4_000_001).read_to_end(&mut buf).map(|_| buf)
    });
    let begin = Instant::now();
    let code = loop {
        if let Some(status) = ch.try_wait()? {
            break status;
        }
        if begin.elapsed() > Duration::from_secs(24) {
            let _ = ch.kill();
            let _ = ch.wait();
            anyhow::bail!("TapTap 游戏库查询超时")
        }
        std::thread::sleep(Duration::from_millis(60))
    };
    let bytes = stream
        .join()
        .map_err(|_| anyhow::anyhow!("游戏库读取中止"))??;
    ensure!(
        code.success() && bytes.len() <= 4_000_000,
        "TapTap CLI 未能读取应用，请检查开发者登录和权限"
    );
    let result: V = serde_json::from_slice(&bytes).context("TapTap 列表返回格式错误")?;
    ensure!(result["ok"] == true, "TapTap 列表读取失败");
    Ok(result["data"].clone())
}
fn online(data: &V, dev: u64) -> Result<HashMap<u64, String>> {
    let rows = data["list"].as_array().context("未收到应用列表")?;
    ensure!(
        data["developer_id"] == dev
            && data["pagination"]["page_all"] == true
            && data["pagination"]["truncated"] == false
            && data["total"] == rows.len(),
        "应用列表不完整或厂商不符"
    );
    let mut map = HashMap::new();
    for v in rows {
        if v["review_status_availability"] != "available" || v["review_status_label"] != "已上线"
        {
            continue;
        }
        let id = v["id"].as_u64().context("未返回 appId")?;
        let title = v["title"].as_str().context("无标题")?;
        ensure!(
            !title.is_empty() && map.insert(id, title.into()).is_none(),
            "无效或重复的已上线项目"
        )
    }
    Ok(map)
}
/// Created per requested action. A single app's addition never triggers checks of other projects.
#[derive(Default)]
pub struct Verifier {
    developers: HashMap<u64, Result<HashMap<u64, String>, String>>,
}
impl Verifier {
    pub fn title(&mut self, b: &Binding) -> Result<Option<String>> {
        let exe = cli_path()?;
        let ds = b.dev.to_string();
        let available = self
            .developers
            .entry(b.dev)
            .or_insert_with(|| {
                cli(
                    &exe,
                    &[
                        "app",
                        "+list",
                        "--dev-id",
                        &ds,
                        "--page-all",
                        "--page-size",
                        "50",
                    ],
                )
                .and_then(|data| online(&data, b.dev))
                .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let Some(title) = available.get(&b.app) else {
            return Ok(None);
        };
        let result = cli(
            &exe,
            &[
                "app",
                "get-spark-binding-info",
                "--dev-id",
                &ds,
                "--app-id",
                &b.app.to_string(),
            ],
        )?;
        ensure!(
            result["status"] == "completed",
            "上架绑定核验尚未完成，请稍后重试"
        );
        Ok(
            (result["result"]["binding_status"] == 1 && result["result"]["project_id"] == b.spark)
                .then(|| title.clone()),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_explicit_live() {
        let mut data = json!({"developer_id":7,"total":4,"pagination":{"page_all":true,"truncated":false},"list":[
   {"id":20,"title":"发布","review_status_label":"已上线","review_status_availability":"available"},
   {"id":21,"title":"无","review_status_label":"未发布","review_status_availability":"available"},
   {"id":22,"title":"未知","review_status_label":"已上线","review_status_availability":"unknown"},
   {"id":23,"title":"下","review_status_label":"已下架","review_status_availability":"available"}]});
        assert_eq!(online(&data, 7).unwrap().len(), 1);
        assert!(online(&data, 8).is_err());
        data["pagination"]["truncated"] = json!(true);
        assert!(online(&data, 7).is_err());
    }
}
