use anyhow::Result;
use maker_save_studio::{bbq::*, catalog::*, maker::*};
use serde_json::{Value as V, json};
const UID: &str = "100001";
fn records(history: bool) -> (Record, Record) {
    let s = sample();
    let k = if history { "bbq.h1.1" } else { "bbq.j1.1" };
    let mut h = json!({"len":s.raw.len(),"hash":hash(&s.raw),"schema":1,"seq":6,"chunks":1,"savedAt":1797485219u64});
    let mut c = json!({"seq":6,"data":s.raw});
    if history {
        h["owner"] = json!(UID);
        c["hash"] = h["hash"].clone();
    }
    let r = |key: String, value: V| Record {
        uid: UID.into(),
        key,
        value,
    };
    (r(k.into(), h), r(format!("{k}.c1"), c))
}
#[test]
fn validated_record() {
    let r = records(false).1;
    let mut j = json!({"save":{"kind":"cliscore","sceId":UID,"env":"formal","key":r.key,"value":r.value.to_string()},"mock":false,"notPublished":false});
    assert_eq!(Record::parse(&j).unwrap().value, r.value);
    j["mock"] = json!(true);
    assert!(Record::parse(&j).is_err());
    j["mock"] = json!(false);
    j["save"]["env"] = json!("test");
    assert!(Record::parse(&j).is_err());
}
#[test]
fn missing_conflict_uid() {
    let (h, mut c) = records(false);
    let mut p = Parts::default();
    let g = builtin();
    p.add(h, &g).unwrap();
    assert_eq!(p.missing().unwrap(), ["bbq.j1.1.c1"]);
    c.uid = "007".into();
    assert!(p.add(c.clone(), &g).is_err());
    c.uid = UID.into();
    c.value["seq"] = json!(88);
    assert!(p.add(c.clone(), &g).is_err());
    assert!(p.join().is_err());
}
#[test]
fn outer_and_inner_checks() {
    let (h, mut c) = records(false);
    let mut p = Parts::default();
    let g = builtin();
    c.value["data"] = json!(sample().raw.replace("3865020", "3865021"));
    assert!(Snapshot::decode(text(&c.value["data"])).is_err());
    p.add(h, &g).unwrap();
    p.add(c, &g).unwrap();
    assert!(p.join().is_err());
}
fn text(v: &V) -> String {
    v.as_str().unwrap().into()
}
#[test]
fn both_kinds_out_of_order() {
    for hist in [false, true] {
        let (h, c) = records(hist);
        let mut p = Parts::default();
        let g = builtin();
        p.add(c, &g).unwrap();
        assert_eq!(p.missing().unwrap(), [h.key.clone()]);
        p.add(h, &g).unwrap();
        assert_eq!(p.join().unwrap().1.raw, sample().raw);
    }
}
#[test]
fn wrong_day_or_owner() {
    let (mut h, _) = records(true);
    h.value["owner"] = json!("9999");
    assert!(h.verify_head().is_err());
    h.value["owner"] = json!(UID);
    h.key = "bbq.h1.2".into();
    assert!(h.verify_head().is_err())
}
#[test]
fn integer_fen() {
    for n in [0, 1, 123, -9, -567, MAX, -MAX] {
        assert_eq!(cents(&money(n)).unwrap(), n)
    }
    for s in ["-", "123.999", "NaN", "1.2e4", "99999999999999999", "2x"] {
        assert!(cents(s).is_err())
    }
}
#[test]
fn ledger_and_limits() {
    let mut d = sample().doc;
    let c = &mut d["slots"]["1"]["career"];
    c["ledger"] = json!({"earn":800,"cost":-300});
    let mut a = EDIT.map(|(k, _)| display(k, &c[k]));
    a[0] = "18.33".to_string();
    let mut after = edited(c, &a).unwrap();
    assert_eq!(after["cash0"], 1333);
    assert_eq!(after["ledger"], c["ledger"]);
    after["tables"] = json!(29);
    *c = after;
    assert!(validate(&d).is_err());
}
#[test]
fn v2() {
    let mut doc = sample().doc;
    doc["version"] = json!(2);
    doc["slots"]["1"]["career"]
        .as_object_mut()
        .unwrap()
        .remove("hist");
    doc["histories"] =
        json!({"1":{"count":2,"keys":["n","profit","x"],"data":"FIBHCC","extra":["a"]}});
    let snap = Snapshot::decode(encode(123, &doc).unwrap()).unwrap();
    assert_eq!(
        snap.rows(1),
        &[
            json!({"n":1,"profit":-3,"x":"a"}),
            json!({"n":2,"profit":-3,"x":"a"})
        ]
    );
    doc["histories"]["1"]["data"] = json!("FIBHC");
    assert!(Snapshot::decode(encode(123, &doc).unwrap()).is_err());
}
#[test]
fn readback_conflict_and_latest() {
    let (h, c) = records(false);
    let mut older = h.clone();
    older.key = "bbq.j1.2".into();
    older.value["seq"] = json!(5);
    struct Queue(Vec<Record>);
    impl Fetch for Queue {
        fn fetch(&mut self, _: &str) -> Result<Option<Record>> {
            Ok(self.0.pop())
        }
    }
    let mut q = Queue(vec![h.clone(), older.clone()]);
    let list = heads(&mut q, &builtin().keys[..2]).unwrap();
    assert_eq!(list[0].key, h.key);
    let mut changed = h.clone();
    changed.value["seq"] = json!(7);
    assert!(download(&mut Queue(vec![changed, c.clone()]), &builtin(), h.clone()).is_err());
    assert!(download(&mut Queue(vec![h.clone(), c]), &builtin(), h).is_ok())
}
#[test]
fn reject_invalid_targets() {
    for key in ["", "a?x=y", "../saves", "key\nx: 1", "bbq&key=new"] {
        assert!(!valid_key(key))
    }
    assert!(!valid_uid("5&key=x"));
    assert!(!valid_uid("00"));
    assert!(
        Session::parse(
            "curl https://invalid.test/ -H 'Authorization: Bearer imaginary-bearer-for-a-test'"
        )
        .is_err()
    );
    let mut g = builtin();
    g.keys.push("wrong.key".to_string());
    assert!(g.validate().is_err())
}
#[test]
fn supplied_response_when_present() -> Result<()> {
    if let Ok(file) = std::env::var("STUDIO_TEST_RESPONSE") {
        let raw = std::fs::read_to_string(file)?;
        let r = Record::parse(&serde_json::from_str(raw.trim_start_matches('\u{feff}'))?)?;
        let mut parts = Parts::default();
        parts.add(r, &builtin())?;
        assert_eq!(
            parts.missing()?,
            ["bbq.j1.1", "bbq.j1.1.c2", "bbq.j1.1.c3", "bbq.j1.1.c4"]
        );
    }
    Ok(())
}
