// GPUI's Windows backend loads the main module's icon group at resource ID 1.
fn icon_resource() {
    use resvg::{tiny_skia, usvg};
    use std::process::Command;
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let art = fs::read_to_string("icons/studio.svg").unwrap();
    let mark = art
        .split_once('>')
        .unwrap()
        .1
        .split("</svg>")
        .next()
        .unwrap();
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96" width="96" height="96">
 <defs><linearGradient id="bg" x1="0" y1="0" x2=".33" y2="1"><stop stop-color="#159b80"/><stop offset=".6" stop-color="#087263"/><stop offset="1" stop-color="#07473f"/></linearGradient></defs>
 <rect x="2" y="2" width="92" height="92" rx="22" fill="url(#bg)"/>
 <rect x="3" y="3" width="90" height="90" rx="21" fill="none" stroke="#fff" stroke-opacity=".16" stroke-width="1.5"/>
 <g transform="translate(16 15)">{mark}</g></svg>"##
    );
    let tree =
        usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut payload = vec![];
    for size in sizes {
        let mut pix = tiny_skia::Pixmap::new(size, size).unwrap();
        let scale = size as f32 / 96.;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pix.as_mut(),
        );
        let png = pix.encode_png().unwrap();
        if size == 256 {
            fs::write(out.join("studio.png"), &png).unwrap()
        }
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + payload.len()) as u32).to_le_bytes());
        payload.extend(png);
    }
    ico.extend(payload);
    fs::write(out.join("studio.ico"), ico).unwrap();
    let path = env::var_os("ProgramFiles(x86)").expect("Windows SDK directory");
    let mut sdks = fs::read_dir(PathBuf::from(path).join("Windows Kits/10/bin"))
        .unwrap()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .collect::<Vec<_>>();
    sdks.sort();
    let rc = sdks
        .pop()
        .expect("Install the Windows SDK resource compiler");
    let res = out.join("studio.res");
    fs::write(
        out.join("studio.rc"),
        r#"1 ICON "studio.ico"
1 VERSIONINFO
FILEVERSION 0,4,0,0
PRODUCTVERSION 0,4,0,0
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription","Maker Save Studio"
   VALUE "FileVersion","0.4.0"
   VALUE "ProductName","Maker Save Studio"
   VALUE "ProductVersion","0.4.0"
   VALUE "OriginalFilename","MakerSaveStudio.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation",0x409,1200
 END
END
"#,
    )
    .unwrap();
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "/fo", "studio.res", "studio.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=maker-save-studio={}",
        res.display()
    );
    println!("cargo:rerun-if-changed=windows-icon.rs");
}
