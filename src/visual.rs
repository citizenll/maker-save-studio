use super::*;
use std::sync::Arc;
#[::core::prelude::v1::test]
fn workbench() -> Result<()> {
    // Cargo may place its build cache outside the checkout.
    fs::create_dir_all("target")?;
    let mut cx = gpui::HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(view::Icons),
        gpui_platform::current_headless_renderer,
    );
    let h = cx.open_window(size(px(1300.), px(850.)), |_, cx| cx.new(Studio::new))?;
    cx.simulate_window_scale_factor_change(h.into(), 1.);
    let screenshot = |cx: &mut HeadlessAppContext, name: &str| -> Result<()> {
        cx.run_until_parked();
        let im = cx.capture_screenshot(h.into())?;
        let sz = im.size();
        let mut pixels = im.into_bytes();
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2)
        }
        let mut p = png::Encoder::new(
            fs::File::create(format!("target/{name}.png"))?,
            sz.width.0 as u32,
            sz.height.0 as u32,
        );
        p.set_color(png::ColorType::Rgba);
        p.set_depth(png::BitDepth::Eight);
        p.write_header()?.write_image_data(&pixels)?;
        Ok(())
    };
    if std::env::var_os("STUDIO_PREVIEW_CATALOG").is_some() {
        h.update(&mut cx, |me, _, cx| {
            me.library = Library::load().unwrap();
            let games = me.library.games();
            assert!(games.first().is_some_and(Game::bbq));
            me.games = games;
            me.library_state = "已核对 TapTap 上架状态".into();
            me.session =
                Some(Session::parse("Bearer synthetic-preview-credential-0000000").unwrap());
            cx.notify()
        })?;
    }
    screenshot(&mut cx, "home")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Open(Dialog::Project), w, cx)
    })?;
    screenshot(&mut cx, "library")?;
    h.update(&mut cx, |me, w, cx| me.act(Act::Close, w, cx))?;
    h.update(&mut cx, |me, w, cx| {
        assert_eq!(me.forms[0].len(), 6);
        assert!(me.doc.as_ref().unwrap().sample);
        me.forms[0][0] = watch(cx, "", "3276.27");
        assert_eq!(me.diff(cx).len(), 1);
        me.act(Act::Open(Dialog::Diff), w, cx);
        assert!(me.guard(cx).is_err());
    })?;
    screenshot(&mut cx, "diff")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Reset, w, cx);
        assert!(me.diff(cx).is_empty());
        me.act(Act::Open(Dialog::Keys), w, cx);
    })?;
    screenshot(&mut cx, "keys")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Key("bbq.h1.3".to_string()), w, cx);
        assert_eq!(value(&me.key, cx), "bbq.h1.3");
        me.act(Act::Tab(2), w, cx);
    })?;
    screenshot(&mut cx, "tree")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Tab(1), w, cx);
    })?;
    screenshot(&mut cx, "ledger")?;
    h.update(&mut cx, |me, w, cx| {
        if me.game().ui.is_some() {
            me.act(Act::Tab(3), w, cx);
        }
    })?;
    screenshot(&mut cx, "analysis")?;
    h.update(&mut cx, |me, w, cx| {
        if me.games.len() > 1 {
            me.act(Act::Game(1), w, cx);
            assert!(me.doc.is_none());
            me.import(
                vec![(
                    "sample.json".to_owned(),
                    r#"{"hello":"world","cash":345}"#.to_string(),
                )],
                cx,
            )
            .unwrap();
            me.act(Act::Open(Dialog::Edit("/cash".to_string())), w, cx);
            me.edit = input::field(cx, "", "777");
            me.act(Act::Patch, w, cx);
            assert_eq!(
                serde_json::from_str::<V>(&me.encoded(cx, false).unwrap()).unwrap()["cash"],
                777
            );
        }
    })?;
    cx.run_until_parked();
    h.update(&mut cx, |me, _, cx| {
        me.reset(cx);
        me.games.clear();
        me.library = Library::default();
        me.library_state.clear();
        me.session = None;
        me.doc = None;
        me.modal = Dialog::Project;
        cx.notify()
    })?;
    screenshot(&mut cx, "no-projects")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Close, w, cx);
        me.act(Act::Prompt, w, cx);
        let clipboard = cx.read_from_clipboard().and_then(|s| s.text()).unwrap();
        assert!(
            clipboard.contains("urn:maker-save-studio:1") && clipboard.contains("save-studio.json")
        );
        assert!(!clipboard.contains("Bearer ") && !clipboard.contains(":\\\\"));
        me.preview(
            Game::parse(include_str!("../protocol/samples/orchard.adapter.json")).unwrap(),
            cx,
        )
        .unwrap();
        assert!(me.query(None, cx).is_err());
        cx.notify();
    })?;
    screenshot(&mut cx, "orchard")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Open(Dialog::Edit("/player/coins".into())), w, cx);
        me.edit = input::field(cx, "", "1000001");
        me.act(Act::Patch, w, cx);
        assert!(matches!(me.modal, Dialog::Error(_)));
        assert!(me.changes.is_empty());
        me.act(Act::Close, w, cx);
        me.act(Act::Toggle("/player/auto".into()), w, cx);
        assert_eq!(me.changes["/player/auto"], false);
        me.act(Act::Open(Dialog::Diff), w, cx);
    })?;
    screenshot(&mut cx, "orchard-diff")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Reset, w, cx);
        me.preview(
            Game::parse(include_str!("../protocol/samples/relic.adapter.json")).unwrap(),
            cx,
        )
        .unwrap();
        me.import(
            vec![(
                "relic.save.json".into(),
                include_str!("../protocol/samples/relic.save.json").into(),
            )],
            cx,
        )
        .unwrap();
        me.act(Act::Open(Dialog::Edit("/hero/hp".into())), w, cx);
        me.edit = input::field(cx, "", "91");
        me.act(Act::Patch, w, cx);
        let data: V = serde_json::from_str(&me.encoded(cx, false).unwrap()).unwrap();
        assert_eq!(data["hero"]["hp"], 91);
        assert!(data["bag"]["items"].is_string());
        cx.notify();
    })?;
    screenshot(&mut cx, "relic")?;
    h.update(&mut cx, |me, w, cx| {
        me.act(Act::Reset, w, cx);
        me.act(Act::LeaveAdapter, w, cx);
        cx.notify()
    })?;
    screenshot(&mut cx, "welcome")?;
    h.update(&mut cx, |me, w, cx| {
        let mut orchard =
            Game::parse(include_str!("../protocol/samples/orchard.adapter.json")).unwrap();
        orchard.history.push("orchard.history".into());
        me.games = vec![orchard];
        me.act(Act::Game(0), w, cx);
        assert_eq!(value(&me.key, cx), "orchard.save");
        me.act(Act::Key("orchard.history".to_owned()), w, cx);
        assert_eq!(value(&me.key, cx), "orchard.history");
        let raw = include_str!("../protocol/samples/orchard.save.json");
        me.import(vec![("orchard.save.json".into(), raw.into())], cx)
            .unwrap();
        me.act(Act::Open(Dialog::Edit("/player/level".into())), w, cx);
        me.edit = input::field(cx, "", "100");
        me.act(Act::Patch, w, cx);
        assert!(matches!(me.modal, Dialog::Error(_)));
        assert!(me.changes.is_empty());
        me.act(Act::Close, w, cx);
        me.act(Act::Toggle("/player/auto".into()), w, cx);
        assert_eq!(me.encoded(cx, true).unwrap(), raw.trim());
        let v: V = serde_json::from_str(&me.encoded(cx, false).unwrap()).unwrap();
        assert_eq!(v["player"]["auto"], false);
    })?;

    h.update(&mut cx, |me, w, cx| {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir_all(base.join(".maker-mcp")).unwrap();
        fs::create_dir_all(base.join(".project")).unwrap();
        let g = Game::parse(include_str!("../protocol/samples/orchard.adapter.json")).unwrap();
        fs::write(
            base.join(".maker-mcp/config.json"),
            serde_json::json!({"project_id":g.project_id}).to_string(),
        )
        .unwrap();
        fs::write(
            base.join(".project/project.json"),
            r#"{"project_id":"m_demo","taptap_publish":{"developer_id":1,"app_id":2}}"#,
        )
        .unwrap();
        me.act(Act::Reset, w, cx);
        let generic = catalog::project(base).unwrap();
        me.library.projects.push(maker_save_studio::library::Entry {
            path: base.to_owned(),
            bind: generic.binding.clone().unwrap(),
            title: g.title.clone(),
            checked: 1,
            warning: String::new(),
        });
        me.games = vec![generic];
        me.act(Act::Game(0), w, cx);
        assert!(value(&me.key, cx).is_empty());
        assert!(me.reload_adapter(cx).is_err());
        fs::write(
            base.join("save-studio.json"),
            include_str!("../protocol/samples/orchard.adapter.json"),
        )
        .unwrap();
        me.reload_adapter(cx).unwrap();
        assert!(me.game().ui.is_some());
        assert_eq!(value(&me.key, cx), "orchard.save");
        me.act(Act::Sample, w, cx);
        assert!(me.offline.is_some());
        me.act(Act::LeaveAdapter, w, cx);
        assert_eq!(value(&me.key, cx), "orchard.save");
    })?;
    Ok(())
}
