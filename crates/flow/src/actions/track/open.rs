//! `track open`: everything sent checked first; then, under the repo's numbering lock, a resend known by its op, the
//! open row of the same work found by its Issue or its key (the seat that holds it changes it; any other is told to
//! claim it), and else a new row written whole in one go, never a to-do row filled in after.
use super::input::{self, words, REASONS};
use super::{note_op, replayed, reply, stage_fields, tracked};
use crate::err::{Error, Res};
use crate::json::*;
use crate::store::tasks::{create_with, get, list, update, with_seq, Change, ListOpts, Task};
use std::path::PathBuf;

/// What is opened: the fields of the row's tracking, checked.
#[derive(Clone)]
struct Open { reason: String, title: String, completed: String, current: String, resume: String, issue: Option<String>, key: Option<String>, progress: Value, question: Value }

/// A repo named as the board knows it, or by its folder's absolute path: never the folder this runs in, never a guess.
pub fn repo_of(input: &Value) -> Res<(String, PathBuf)> {
    let want = words(input, "repo", true).map_err(|_| Error::new("track open needs repo: the repo the work is for, by its name on the board or its folder's absolute path. Nothing was done.".to_string()))?.unwrap_or_default();
    let known = crate::store::repos::known_repos();
    if let Some((name, path)) = known.iter().find(|(k, _)| k.to_lowercase() == want.to_lowercase()) { return Ok((name.clone(), PathBuf::from(text(path)))); }
    let p = PathBuf::from(&want);
    if !p.is_absolute() || !p.is_dir() { crate::fail!("{want} is not a repo the board knows: name it as the board does (herdr-projects list shows them) or by its folder's absolute path. Nothing was done."); }
    crate::store::repos::repo_of(&p)
}
/// An id as the board writes it (`app/7`): never a bare number another repo's task also has.
pub fn exact_id(input: &Value) -> Res<Option<String>> {
    let v = input.at("id");
    if v.is_null() { return Ok(None); }
    let s = v.as_str().unwrap_or("");
    if !crate::re!(r"^[A-Za-z0-9_.+-]+/[0-9]+$").is_match(s) { crate::fail!("id is a row's id as the board gives it (app/7, from track's answer or list --json). Nothing was done."); }
    Ok(Some(s.to_string()))
}
fn checked(i: &Value) -> Res<Open> {
    let reason = words(i, "reason", true)?.unwrap_or_default();
    if !REASONS.contains(&reason.as_str()) { crate::fail!("reason is ci_wait, handoff or resume_later: why the work goes on the board now. Nothing was done."); }
    let need = |k: &str| words(i, k, true).map(|x| x.unwrap_or_default());
    let issue = words(i, "issue", false)?.filter(|s| !s.is_empty()).map(|s| input::issue(&s)).transpose()?;
    let key = words(i, "key", false)?.filter(|s| !s.is_empty()).map(|s| input::key(&s)).transpose()?;
    if issue.is_none() && key.is_none() { crate::fail!("track open needs key (the work's own id, made once and kept in your notes) or issue. Nothing was done."); }
    Ok(Open { reason, title: need("title")?, completed: need("completed")?, current: need("current")?, resume: need("resumeWhen")?, issue, key, progress: input::progress(i.at("progress"))?, question: input::question(i.at("question"))? })
}
/// The row's tracking as this open makes it: on a row that had one, what was sent over what it had.
fn apply(tr: &mut Obj, o: &Open, seat: &Obj, now: i64) {
    tr.put("reason", o.reason.as_str());
    for (k, v) in [("completed", &o.completed), ("current", &o.current), ("resumeWhen", &o.resume)] { tr.put(k, v.as_str()); }
    if let Some(x) = &o.issue { tr.put("issue", x.as_str()); }
    if let Some(x) = &o.key { if !tr.b("key") { tr.put("key", x.as_str()); } }
    if !o.progress.is_null() { tr.put("progress", o.progress.clone()); }
    tr.put("question", o.question.clone());
    let mut owner = seat.clone();
    owner.put("at", now);
    tr.put("owner", owner);
    if !tr.b("openedAt") { tr.put("openedAt", now); }
    let rev = tr.i("revision") + 1;
    tr.put("revision", rev);
}
/// Does this open row's tracking stand for the work sent: the same Issue, or the same key.
fn same_work(t: &Task, o: &Open) -> bool {
    let tr = t.at("tracking");
    o.issue.as_deref().is_some_and(|x| tr.s("issue") == x) || o.key.as_deref().is_some_and(|x| tr.s("key") == x)
}
/// Is a task one the board's own agent works or worked (a pane linked, a stage of its agent's): never tracked.
fn the_boards(t: &Task) -> bool { t.at("link").b("pane") || !["todo", "progress", "asks"].contains(&t.s("stage")) }

pub fn open(i: &Value, seat: &Result<Obj, String>) -> Res<(Value, String)> {
    let o = checked(i)?;
    let id = exact_id(i)?;
    let (name, folder) = repo_of(i)?;
    let me = seat.as_ref().map_err(|why| Error::new(format!("track open needs the seat that runs it, as herdr names it: {why}. Nothing was done.")))?.clone();
    let (op, fp) = (i.t("op"), input::fingerprint(i));
    with_seq(&name, || {
        let rows: Vec<Task> = list(ListOpts { include_archived: true, ..Default::default() }).into_iter().filter(|t| t.s("repo") == name && tracked(t)).collect();
        for t in &rows { if let Some(r) = replayed(t.s("id"), t.at("tracking"), "open", &op, &fp)? { return Ok((r.clone(), format!("{}: tracked (revision {}, sent before)", t.s("id"), r.t("revision")))); } }
        let open: Vec<&Task> = rows.iter().filter(|t| !t.b("archivedAt") && t.s("stage") != "done" && same_work(t, &o)).collect();
        // The id named comes first, whatever else matches what was sent.
        let target = match (&id, open.as_slice()) {
            (Some(id), _) => Some(get(id).filter(|t| t.s("repo") == name).ok_or_else(|| Error::new(format!("No task {id} in {name}. Nothing was done.")))?),
            (None, []) => None,
            (None, [t]) => Some((*t).clone()),
            (None, many) => crate::fail!("{} open rows match this work: {}. Send the one you mean as \"id\". Nothing was done.", many.len(), many.iter().map(|t| t.t("id")).collect::<Vec<_>>().join(", ")),
        };
        // What another open row is found by stays that row's: the row named never takes its Issue or its key.
        let mut o = o.clone();
        let theirs = |k: &str, v: &Option<String>| v.as_ref().is_some_and(|v| open.iter().any(|t| target.as_ref().is_none_or(|x| x.s("id") != t.s("id")) && t.at("tracking").s(k) == v));
        if theirs("issue", &o.issue) { o.issue = None; }
        if theirs("key", &o.key) { o.key = None; }
        let now = crate::clock::now();
        let Some(t) = target else {
            let mut tr = Obj::new();
            apply(&mut tr, &o, &me, now);
            let mut row = obj(json!({ "tracking": tr }));
            stage_fields(&mut row, now);
            let r = reply("", row.obj_mut("tracking"), false);
            note_op(row.obj_mut("tracking"), "open", &op, &fp, &r);
            row.put("app", crate::store::files::me()); // as `report --state working` has it: the row's owner, you
            row.del("owner");
            let id = create_with(&folder, &o.title, "", None, row)?.t("id");
            return Ok((json!({ "id": id, "revision": 1 }), format!("{id}: tracked (revision 1)")));
        };
        let tid = t.t("id");
        let mut out = Value::Null;
        update(&tid, |t| {
            if t.b("archivedAt") || t.s("stage") == "done" { crate::fail!("{tid} is {}: work that goes on is opened as a new row (no id). Nothing was done.", if t.b("archivedAt") { "archived" } else { "done" }); }
            if !tracked(t) && the_boards(t) { crate::fail!("{tid} is worked by its own agent, the board's: it is tracked by the board already. Nothing was done."); }
            if tracked(t) && !crate::flow::owner_seat::same(t.at("tracking").at("owner"), &Value::Object(me.clone())) {
                crate::fail!("{tid} tracks this work already, held by {}. Nothing was done. To take it over: track claim with its id and revision {}, once it is offered to you (track offer) or its seat is gone.", crate::flow::owner_seat::words(t.at("tracking").at("owner")), t.at("tracking").i("revision"));
            }
            apply(t.obj_mut("tracking"), &o, &me, now);
            stage_fields(t, now);
            let r = reply(&tid, t.obj_mut("tracking"), true);
            note_op(t.obj_mut("tracking"), "open", &op, &fp, &r);
            out = r;
            Ok(Change::Write)
        })?;
        let said = format!("{tid}: tracked (revision {})", out.t("revision"));
        Ok((out, said))
    })
}
