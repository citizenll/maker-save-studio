use maker_save_studio::{catalog::Game, surface::*};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;
const ORCHARD: &str = include_str!("../protocol/samples/orchard.adapter.json");
const RELIC: &str = include_str!("../protocol/samples/relic.adapter.json");
fn changed(edit: impl FnOnce(&mut V)) -> String {
    let mut v: V = serde_json::from_str(ORCHARD).unwrap();
    edit(&mut v);
    v.to_string()
}
fn node<'a>(v: &'a mut V, id: &str) -> &'a mut V {
    v["ui"]["createSurface"]["components"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| n["id"] == id)
        .unwrap()
}
#[test]
fn prompt_and_both_distributed_examples_parse() {
    let prompt = include_str!("../protocol/适配Prompt.txt").replace("\r\n", "\n");
    Game::parse(&prompt[prompt.find("{\n  \"version\"").unwrap()..]).unwrap();
    for (manifest, raw) in [
        (
            ORCHARD,
            include_str!("../protocol/samples/orchard.save.json"),
        ),
        (RELIC, include_str!("../protocol/samples/relic.save.json")),
    ] {
        let g = Game::parse(manifest).unwrap();
        let decoded = g.decode(serde_json::from_str(raw).unwrap()).unwrap();
        assert_eq!(decoded, g.sample);
        let exported = g.encode(decoded, raw).unwrap();
        assert_eq!(
            serde_json::from_str::<V>(&exported).unwrap(),
            serde_json::from_str::<V>(raw).unwrap()
        );
    }
}
#[test]
fn bundle_and_nested_json_round_trip() {
    let g = Game::parse(RELIC).unwrap();
    let mut input: V =
        serde_json::from_str(include_str!("../protocol/samples/relic.save.json")).unwrap();
    input["hero"]["unknown"] = json!(9223372036854775809u64);
    input["bag"]["items"] = json!(format!("  {}  ", input["bag"]["items"].as_str().unwrap()));
    let raw = input.to_string();
    let mut v = g.decode(input.clone()).unwrap();
    v["hero"]["hp"] = json!(0);
    let out: V = serde_json::from_str(&g.encode(v.clone(), &raw).unwrap()).unwrap();
    assert_eq!(out["bag"], input["bag"]);
    assert_eq!(out["hero"]["unknown"], input["hero"]["unknown"]);
    v["bag"]["items"][0]["amount"] = json!(5);
    let out: V = serde_json::from_str(&g.encode(v.clone(), &raw).unwrap()).unwrap();
    assert!(out["bag"]["items"].is_string());
    assert_eq!(g.decode(out).unwrap(), v);
    assert!(g.decode(json!({"hero":{}})).is_err());
    assert!(g.decode(json!({"hero":{},"bag":{"items":"{"}})).is_err());
    assert!(g.decode(json!({"hero":{},"bag":{"items":[]}})).is_err());
}
#[test]
fn edits_require_declared_path_existing_value_and_bounds() {
    let g = Game::parse(ORCHARD).unwrap();
    let ui = g.ui.as_ref().unwrap();
    let check = |p: &str, v: V| ui.check_changes(&g.sample, &BTreeMap::from([(p.into(), v)]));
    for val in [json!(0), json!(1_000_000)] {
        check("/player/coins", val).unwrap()
    }
    for val in [
        json!(-1),
        json!(1_000_001),
        json!(1.25),
        json!("0"),
        json!(true),
        V::Null,
    ] {
        assert!(check("/player/coins", val).is_err())
    }
    assert!(check("/player/level", json!(10)).is_err());
    assert!(check("/player/auto", json!(1)).is_err());
    check("/player/auto", json!(false)).unwrap();
    let mut doc = g.sample.clone();
    doc["harvest"] = json!([]);
    ui.check_data(&doc).unwrap();
    doc["harvest"] = json!([{"yield":12}]);
    assert!(ui.check_data(&doc).is_err());
    doc["player"]["coins"] = json!("six");
    assert!(g.encode(doc, &g.sample.to_string()).is_err());
}
#[test]
fn invalid_bindings_and_executable_instructions_rejected() {
    let bad = |s: String| assert!(Game::parse(&s).is_err(), "{}", s);
    bad(changed(|v| node(v, "root")["children"] = json!(["root"])));
    bad(changed(|v| node(v, "root")["children"] = json!(["other"])));
    bad(changed(|v| node(v, "root")["children"] = json!(["wallet"])));
    bad(changed(|v| node(v, "wallet")["id"] = json!("root")));
    bad(changed(|v| {
        node(v, "wallet")["value"]["@path"] = json!("/missing")
    }));
    bad(changed(|v| {
        node(v, "wallet")["value"]["@path"] = json!("/player/level~3")
    }));
    bad(changed(|v| {
        node(v, "wallet")["action"] = json!({"url":"https://example.invalid"})
    }));
    bad(changed(|v| {
        node(v, "wallet")["value"]["call"] = json!("run")
    }));
    bad(changed(|v| {
        node(v, "wallet")["component"] = json!("Script")
    }));
    bad(changed(|v| node(v, "wallet")["max"] = json!(-1)));
    bad(changed(|v| {
        node(v, "wallet")["value"]["@path"] = json!("/player/auto")
    }));
    bad(changed(|v| node(v, "chart")["limit"] = json!(51)));
    bad(changed(|v| {
        v["ui"]["createSurface"]["catalogId"] = json!("https://example.invalid")
    }));
    bad(changed(|v| {
        v["jsonStrings"] = json!(["/player", "/player/coins"])
    }));
    bad(changed(|v| v["jsonStrings"] = json!(["/missing"])));
    bad(changed(|v| v["history"] = v["keys"].clone()));
    bad(changed(|v| v["keys"] = json!(["foo&uid=42"])));
    bad(changed(|v| v["bundle"] = json!(true)));
    bad(changed(|v| v["version"] = json!(1)));
    for key in [
        "uid",
        "user_id",
        "cdkClaims",
        "receipt",
        "session",
        "order_id",
        "checksum",
        "adWatch",
        "auth",
        "seed",
        "password",
    ] {
        bad(changed(|v| {
            v["sample"]["player"][key] = json!(1);
            node(v, "wallet")["value"]["@path"] = json!(format!("/player/{key}"));
        }))
    }
}
#[test]
fn escaped_pointer_and_type_formats() {
    let m = changed(|v| {
        v["sample"]["player"]["a/b~c"] = json!(100);
        node(v, "wallet")["value"]["@path"] = json!("/player/a~1b~0c");
    });
    let g = Game::parse(&m).unwrap();
    assert!(g.ui.unwrap().editor("/player/a~1b~0c").is_some());
    assert_eq!(show(&json!(-1005), Format::Cents), "-¥10.05");
    assert_eq!(show(&json!(0), Format::DateTime), "1970-01-01 08:00");
    assert_eq!(show(&json!(0.35), Format::Percent), "35.0%");
}

#[test]
fn two_pass_bundle_rejects_changes_missing_keys_and_other_players() {
    use maker_save_studio::maker::{Fetch, Record, read_bundle};
    struct Mock {
        n: usize,
        fault: usize,
        data: V,
    }
    impl Fetch for Mock {
        fn fetch(&mut self, k: &str) -> anyhow::Result<Option<Record>> {
            self.n += 1;
            if self.fault == 1 && self.n == 2 {
                return Ok(None);
            }
            Ok(Some(Record {
                key: if self.fault == 2 { "unknown" } else { k }.to_owned(),
                uid: if self.fault == 3 && self.n == 4 {
                    "2"
                } else {
                    "1"
                }
                .to_owned(),
                value: if self.fault == 4 && self.n == 3 {
                    json!(0)
                } else {
                    self.data[k].clone()
                },
            }))
        }
    }
    let game = Game::parse(RELIC).unwrap();
    for fault in 0..=4 {
        let mut mock = Mock {
            n: 0,
            fault,
            data: serde_json::from_str(include_str!("../protocol/samples/relic.save.json"))
                .unwrap(),
        };
        let result = read_bundle(&mut mock, &game, "1");
        if fault == 0 {
            assert_eq!(mock.n, 4);
            assert_eq!(result.unwrap(), mock.data)
        } else {
            assert!(result.is_err())
        }
    }
}

#[test]
fn one_project_only_no_parent_scan_or_swapped_adapters() -> anyhow::Result<()> {
    use maker_save_studio::catalog::project;
    use std::fs;
    // All files in this generated, isolated fixture are synthetic.
    let root = std::env::temp_dir().join(format!("studio-discovery-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&root)?;
    let ttm = root.join("game-a");
    let solo = root.join("game-b");
    fs::create_dir_all(ttm.join("source"))?;
    for (dir, manifest, spark, app) in [
        (ttm.join("maker"), ORCHARD, "m_orchard", 12),
        (solo.clone(), RELIC, "p_relic", 13),
    ] {
        let game = Game::parse(manifest)?;
        fs::create_dir_all(dir.join(".maker-mcp"))?;
        fs::create_dir_all(dir.join(".project"))?;
        fs::write(
            dir.join(".maker-mcp/config.json"),
            json!({"project_id":game.project_id}).to_string(),
        )?;
        fs::write(
            dir.join(".project/project.json"),
            json!({"project_id":spark,"taptap_publish":{"developer_id":"5","app_id":app}})
                .to_string(),
        )?;
    }
    fs::write(ttm.join("source/save-studio.json"), ORCHARD)?;
    fs::write(solo.join("save-studio.json"), RELIC)?;
    assert!(project(&root).is_err());
    assert_eq!(project(&ttm.join("source"))?.keys, ["orchard.save"]);
    assert_eq!(project(&ttm)?.keys, ["orchard.save"]);
    assert_eq!(project(&ttm.join("maker"))?.keys, ["orchard.save"]);
    assert!(project(&solo)?.bundle);
    fs::write(solo.join("save-studio.json"), ORCHARD)?;
    let wrong = project(&solo)?;
    assert!(wrong.invalid.is_some() && wrong.keys.is_empty());
    for dir in [ttm.join("maker"), solo.clone()] {
        for (d, file) in [(".maker-mcp", "config.json"), (".project", "project.json")] {
            fs::remove_file(dir.join(d).join(file))?;
            fs::remove_dir(dir.join(d))?;
        }
    }
    fs::remove_file(ttm.join("source/save-studio.json"))?;
    fs::remove_file(solo.join("save-studio.json"))?;
    for dir in [ttm.join("maker"), ttm.join("source"), ttm, solo, root] {
        fs::remove_dir(dir)?
    }
    Ok(())
}
