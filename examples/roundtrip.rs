//! Local regression helper. Reads one test fixture from stdin, changes cash, and emits BQ1.
use maker_save_studio::bbq::*;
fn main() -> anyhow::Result<()> {
    let s = Snapshot::decode(std::io::read_to_string(std::io::stdin())?)?;
    let mut d = s.doc.clone();
    let c = &mut d["slots"]["1"]["career"];
    let mut values = EDIT.map(|(k, _)| display(k, &c[k]));
    values[0] = "101.31".into();
    *c = edited(c, &values)?;
    let raw = encode(s.seq, &d)?;
    let verify = Snapshot::decode(raw.clone())?;
    anyhow::ensure!(verify.rows(1) == s.rows(1));
    print!("{raw}");
    Ok(())
}
