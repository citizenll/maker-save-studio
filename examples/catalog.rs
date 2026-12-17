use maker_save_studio::{catalog, listings};
fn main() -> anyhow::Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("请指定一个 Maker 项目目录"))?;
    let g = catalog::project(std::path::Path::new(&path))?;
    let title = listings::Verifier::default()
        .title(g.binding.as_ref().unwrap())?
        .ok_or_else(|| anyhow::anyhow!("未核实上架或绑定不匹配"))?;
    println!("{title} · {} · {} 个主键", g.codec, g.keys.len());
    Ok(())
}
