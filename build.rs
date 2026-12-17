include!("windows-icon.rs");
use std::{env, fs, path::PathBuf};
fn main() {
    icon_resource();
    println!("cargo:rerun-if-changed=icons");
    let mut list = fs::read_dir("icons")
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect::<Vec<_>>();
    list.sort();
    let mut code = String::from("fn icon_bytes(name:&str)->Option<&'static [u8]>{match name {\n");
    for p in list {
        if p.extension().and_then(|x| x.to_str()) != Some("svg") {
            continue;
        }
        let id = p.file_stem().unwrap().to_str().unwrap();
        code.push_str(&format!(
            r#""{id}"=>Some(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/icons/{id}.svg"))),
"#
        ));
    }
    code.push_str("_=>None}}");
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("icons.rs"),
        code,
    )
    .unwrap();
}
