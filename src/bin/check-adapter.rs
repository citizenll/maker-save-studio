use anyhow::{Context, Result, ensure};
use maker_save_studio::catalog::Game;
use std::{env, fs, path::Path};
fn read(p: &Path, limit: u64) -> Result<String> {
    ensure!(fs::metadata(p)?.len() <= limit, "输入文件过大");
    Ok(fs::read_to_string(p)?
        .trim_start_matches('\u{feff}')
        .to_owned())
}
fn check() -> Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    ensure!(
        (1..=2).contains(&args.len()),
        "CheckAdapter.exe <save-studio.json> [本地 JSON]"
    );
    let manifest = Path::new(&args[0]);
    let g = Game::parse(&read(manifest, 262144)?)?;
    let ui = g.ui.as_ref().context("仅校验 v2 适配文件")?;
    let mut path = manifest.parent();
    for _ in 0..2 {
        if let Some(base) = path {
            for key in ["maker/.maker-mcp/config.json", ".maker-mcp/config.json"] {
                let p = base.join(key);
                if p.is_file() {
                    let v: serde_json::Value = serde_json::from_str(&read(&p, 262144)?)?;
                    ensure!(
                        v["project_id"] == g.project_id,
                        "当前 Maker 工作区 UUID 不一致"
                    );
                }
            }
            if base.file_name().is_none_or(|s| s != "source") {
                break;
            }
            path = base.parent();
        }
    }
    if let Some(raw) = args.get(1) {
        ensure!(!g.bbq(), "BQ1 原件需在桌面编辑器中校验");
        let raw = read(Path::new(raw), 16000000)?;
        let doc = g.decode(serde_json::from_str(&raw)?)?;
        ui.check_data(&doc)?;
        g.encode(doc, &raw)?;
    }
    println!(
        "OK  {} · {} 个主键 · {} 个组件 · 样例路径已验证{}",
        g.title,
        g.keys.len(),
        ui.surface.components.len(),
        if args.len() == 2 {
            " · 文件解码与回读通过"
        } else {
            ""
        }
    );
    Ok(())
}
fn main() {
    if let Err(e) = check() {
        eprintln!("适配未通过 · {e:#}");
        std::process::exit(1)
    }
}
