//! A direct seat's own work on the board (`herdr-projects track <open|update|offer|claim|answer|done>`, docs/tracking.md):
//! a seat that took work from the human puts it on the board only when it waits for CI, hands it to another seat or
//! leaves it for later. One row per piece of work (by its Issue, else its key), however often or at once it is sent;
//! changed only by the seat that holds it, at the revision it read; a resend (the same op) answers as the first time.
//! The row is the board's: no pane, worktree, branch, pull request or Issue of the seat's is ever its own to act on.
pub mod change;
pub mod input;
pub mod open;

use crate::err::Res;
use crate::json::*;

/// The operations, in the order a piece of work meets them.
pub const OPS: [&str; 6] = ["open", "update", "offer", "claim", "answer", "done"];
/// How many of its other ops a row keeps to know a resend by. Every `open` is kept for good: it takes no revision, so
/// an old one sent again found nowhere would set the row back. An older op of the others carries an old revision, and
/// is refused for it.
const KEPT_OPS: usize = 16;

/// The command line's `track <op>`: its input read only for an op there is, its seat from herdr.
pub fn command(pos: &[String], input: impl FnOnce() -> Res<Value>) -> Res<(Value, String)> {
    let op = pos.get(1).map(|s| s.as_str()).unwrap_or("");
    if !OPS.contains(&op) { crate::fail!("track takes: {} (herdr-projects track open --json < what.json, docs/tracking.md). Nothing was done.", OPS.join(", ")); }
    if pos.len() > 2 { crate::fail!("track {op} takes no words after it: what it is sent is one JSON object on its input. Nothing was done."); }
    let i = input()?;
    let seat = if op == "answer" { crate::flow::owner_seat::answerer(&i.t("id"))? } else { crate::flow::owner_seat::calling() };
    run(op, &i, &seat)
}
/// One op, run by `seat` (Err: no seat herdr can name, and why).
pub fn run(op: &str, input: &Value, seat: &Result<Obj, String>) -> Res<(Value, String)> {
    input::check_fields(op, input)?;
    if op == "open" { open::open(input, seat) } else { change::change(op, input, seat) }
}
/// `track` from a task's own agent or reviewer: that task is the board's own, tracked by the board already. Nothing is
/// written, whatever was sent, and it says so.
pub fn managed(t: &Obj, role: &str) -> (Value, String) {
    (json!({ "id": t.at("id"), "managed": true }), format!("{} is the board's own task and you are its {role}: the board tracks it already, so nothing was written. Report on it as your rules say.", t.s("id")))
}
/// Is this a tracking row.
pub fn tracked(t: &Obj) -> bool { t.at("tracking").is_object() }
/// What a tracking row is found by besides its title (`list --query`): what was done, what it does, its key and Issue.
pub fn found_by(t: &Obj) -> String { let tr = t.at("tracking"); ["completed", "current", "key", "issue"].iter().map(|k| tr.t(k)).collect::<Vec<_>>().join(" ") }

/// What a row's tracking tells whoever reads it (`list --json`, a claim's answer): all but how its seat is known.
pub fn view(tr: &Value) -> Value {
    let owner = tr.at("owner");
    let mut v = obj(json!({ "revision": tr.at("revision"), "reason": tr.at("reason"), "key": tr.at("key"), "issue": tr.at("issue"),
        "completed": tr.at("completed"), "current": tr.at("current"), "resumeWhen": tr.at("resumeWhen"), "progress": tr.at("progress"), "question": tr.at("question"),
        "answer": tr.at("answer"), "offer": tr.at("offer"), "owner": if owner.is_object() { json!({ "agent": owner.at("agent"), "name": owner.at("name"), "pane": owner.at("pane") }) } else { Value::Null },
        "openedAt": tr.at("openedAt"), "doneAt": tr.at("doneAt") }));
    v.retain(|_, x| !x.is_null());
    Value::Object(v)
}
/// An op's answer, for the row `id` at its revision now. The answer the human gave, while its seat has not had it,
/// goes with it, and is had from then on (`read`).
pub fn reply(id: &str, tr: &mut Obj, give_answer: bool) -> Value {
    let mut r = obj(json!({ "id": id, "revision": tr.at("revision") }));
    if give_answer && tr.at("answer").is_object() && !tr.at("answer").b("read") {
        r.put("answer", tr.at("answer").clone());
        tr.obj_mut("answer").put("read", crate::clock::now());
    }
    Value::Object(r)
}
/// A resend: the answer that op had, or a refusal when it now carries other words. None: an op not seen.
pub fn replayed(id: &str, tr: &Value, kind: &str, op: &str, fingerprint: &str) -> Res<Option<Value>> {
    let Some(rec) = tr.arr("opens").iter().chain(tr.arr("ops").iter()).find(|r| r.s("op") == op) else { return Ok(None) };
    if rec.s("fp") != fingerprint || rec.s("kind") != kind { crate::fail!("op {op} was sent before with other words (track {} on {id}): an op is sent again only as it was. A new change is a new op. Nothing was done.", rec.s("kind")); }
    let mut r = obj(json!({ "id": id }));
    for (k, v) in rec.at("reply").as_object().cloned().unwrap_or_default() { r.insert(k, v); }
    r.put("replayed", true);
    Ok(Some(Value::Object(r)))
}
/// The op kept, to know it by when it is sent again: every `open` for good (a small receipt), the others among the
/// last few.
pub fn note_op(tr: &mut Obj, kind: &str, op: &str, fingerprint: &str, reply: &Value) {
    let mut kept = reply.clone();
    if let Some(o) = kept.as_object_mut() { o.remove("id"); }
    let rec = json!({ "op": op, "kind": kind, "fp": fingerprint, "reply": kept, "at": crate::clock::now() });
    if kind == "open" { let mut all = tr.arr("opens").to_vec(); all.push(rec); tr.put("opens", all); return; }
    let mut ops: Vec<Value> = tr.arr("ops").to_vec();
    ops.push(rec);
    let from = ops.len().saturating_sub(KEPT_OPS);
    tr.put("ops", ops[from..].to_vec());
}
/// The row's own fields from its tracking: a question waits for the human (`asks`), else it is at work by hand
/// (`progress`, as `report --state working` has it), its line what it does now.
pub fn stage_fields(t: &mut Obj, now: i64) {
    let tr = t.at("tracking").clone();
    let q = tr.at("question");
    if q.is_object() { t.put("stage", "asks"); t.put("kind", "question"); t.put("msg", q.t("ask")); }
    else { t.put("stage", "progress"); t.del("kind"); t.put("msg", tr.t("current")); }
    let owner = t.at("owner").clone();
    t.put("app", owner);
    t.put("since", now);
    if !t.b("progressFrom") { t.put("progressFrom", now); }
}
