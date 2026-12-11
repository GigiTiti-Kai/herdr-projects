//! The ops on a tracking row once it is open (`update`, `offer`, `claim`, `answer`, `done`), each one change under the
//! row's lock: a resend answers as the first time; then the revision the caller read must still be the row's; then who
//! may: the seat that holds it changes it, offers it on and closes it; another seat claims it only once it was offered
//! or its seat is seen gone by a herdr that answered; the human answers its question, never the seat that asked.
use super::input::{self, words};
use super::open::exact_id;
use super::{note_op, replayed, reply, stage_fields, tracked, view};
use crate::err::{Error, Res};
use crate::flow::live::{read_session, Session};
use crate::flow::owner_seat::{machine, now_of, same, words as seat_words, Now};
use crate::json::*;
use crate::store::tasks::{get, update, Change};

/// Where the row's seat is, read from herdr before the row's lock is taken (nothing calls herdr under a lock).
fn seat_session(id: &str) -> (Session, String) {
    let owner = get(id).map(|t| t.at("tracking").at("owner").clone()).unwrap_or(Value::Null);
    let socket = owner.t("socket");
    if owner.s("machine") != machine() || socket.is_empty() { return (Session::Down, socket); }
    (read_session(&socket), socket)
}
/// How far the row is when it is said done: all its finish conditions, when it has a number of them.
fn all_done(p: &Value) -> bool { !p.at("total").is_number() || p.i("total") == 0 || p.i("confirmed") >= p.i("total") }

pub fn change(op: &str, i: &Value, seat: &Result<Obj, String>) -> Res<(Value, String)> {
    let id = exact_id(i)?.ok_or_else(|| Error::new(format!("track {op} needs id: the row's id, from track open's answer or list --json. Nothing was done.")))?;
    let Some(rev) = i.at("revision").as_i64() else { crate::fail!("track {op} needs revision: the row's revision as you last read it, a whole number. Nothing was done.") };
    let given = |k: &str| i.as_object().is_some_and(|o| o.contains_key(k));
    // Everything sent is checked before the row is read.
    let reason = words(i, "reason", false)?;
    if reason.as_ref().is_some_and(|r| !input::REASONS.contains(&r.as_str())) { crate::fail!("reason is ci_wait, handoff or resume_later. Nothing was done."); }
    let texts: Vec<(&str, String)> = ["completed", "current", "resumeWhen"].into_iter().filter_map(|k| words(i, k, false).transpose().map(|v| v.map(|v| (k, v)))).collect::<Res<_>>()?;
    let title = words(i, "title", false)?;
    let progress = if given("progress") { Some(input::progress(i.at("progress"))?) } else { None };
    let question = if given("question") { Some(input::question(i.at("question"))?) } else { None };
    let (to, answer) = (words(i, "to", false)?, if op == "answer" { words(i, "answer", true)? } else { None });
    if op == "done" && !texts.iter().any(|(k, v)| *k == "completed" && !v.is_empty()) { crate::fail!("track done needs completed: what was checked that says the work is done. Nothing was done."); }
    let me = seat.as_ref().map(|s| Value::Object(s.clone()));
    let need_seat = || me.clone().map_err(|why| Error::new(format!("track {op} needs the seat that runs it, as herdr names it: {why}. Nothing was done.")));
    if op != "answer" { need_seat()?; }
    let (session, socket) = if op == "claim" { seat_session(&id) } else { (Session::Down, String::new()) };
    let (op_id, fp) = (i.t("op"), input::fingerprint(i));
    let mut out = Value::Null;
    let mut word = "updated";
    update(&id, |t| {
        if !tracked(t) { crate::fail!("{id} is no tracking row: track changes only the rows it opened. Nothing was done."); }
        if let Some(r) = replayed(&id, t.at("tracking"), op, &op_id, &fp)? { out = r; word = "sent before"; return Ok(Change::Keep); }
        if t.b("archivedAt") { crate::fail!("{id} is archived. Nothing was done."); }
        if t.s("stage") == "done" { crate::fail!("{id} is done: its tracking is closed. Work that goes on is opened as a new row (track open). Nothing was done."); }
        let cur = t.at("tracking").i("revision");
        if rev != cur { crate::fail!("{id} is at revision {cur}, not {rev}: it changed since you read it. Read it again (herdr-projects list --json) and send what is still true with revision {cur}. Nothing was done."); }
        let owner = t.at("tracking").at("owner").clone();
        let mine = me.as_ref().is_ok_and(|m| same(&owner, m));
        let holds = || -> Res<()> { if mine { Ok(()) } else { crate::fail!("{id} is held by {}, not by this seat{}. Nothing was done. To take it over: track claim, once it is offered (track offer) or its seat is gone.", seat_words(&owner), me.as_ref().map(|m| format!(" ({})", seat_words(m))).unwrap_or_default()) } };
        let now = crate::clock::now();
        let tr = t.obj_mut("tracking");
        let had = tr.at("progress").at("total").as_i64().unwrap_or(0); // a done never drops conditions the row had
        match op {
            "update" | "offer" | "done" => {
                holds()?;
                for (k, v) in &texts { tr.put(k, v.as_str()); }
                if let Some(r) = &reason { tr.put("reason", r.as_str()); }
                match &progress { Some(Value::Null) => tr.del("progress"), Some(p) => tr.put("progress", p.clone()), None => {} }
                if let Some(q) = &question { tr.put("question", q.clone()); }
                if op == "offer" { tr.put("offer", json!({ "at": now, "from": seat_words(&owner), "to": to })); word = "offered"; }
                if op == "done" {
                    let p = tr.at("progress");
                    if !all_done(p) || p.i("confirmed") < had { crate::fail!("{id} has {} of {} finish conditions confirmed: it is done only once they all are. Send progress with them all, or update what is still to do. Nothing was done.", p.i("confirmed"), had.max(p.i("total"))); }
                    tr.put("question", Value::Null); tr.put("offer", Value::Null); tr.put("doneAt", now); word = "done";
                }
                let mut o = obj(me.clone().unwrap_or_default()); o.put("at", now); tr.put("owner", o); // the same seat, wherever it is now
            }
            "claim" => {
                let gone = matches!(now_of(&owner, &session, &socket), Now::Gone);
                if !mine && !tr.at("offer").is_object() && !gone {
                    match now_of(&owner, &session, &socket) {
                        Now::Here(a) => crate::fail!("{id} is held by {}, which is still there (pane {}) and offered it to no one. Ask that seat to offer it (track offer), or claim it once it is gone. Nothing was done.", seat_words(&owner), a.s("pane_id")),
                        Now::Unknown(why) => crate::fail!("{id} cannot be claimed now: whether its seat ({}) is still there is not known ({why}). A row is claimed once it is offered, or once herdr shows its seat gone. Nothing was done.", seat_words(&owner)),
                        Now::Gone => {}
                    }
                }
                let to = me.clone().unwrap_or_default();
                if !mine { let mut h: Vec<Value> = tr.arr("handoffs").to_vec(); h.push(json!({ "from": seat_words(&owner), "to": seat_words(&to), "at": now })); let from = h.len().saturating_sub(8); tr.put("handoffs", h[from..].to_vec()); }
                let mut o = obj(to); o.put("at", now); tr.put("owner", o);
                tr.put("offer", Value::Null);
                word = "claimed";
            }
            _ => {
                if mine { crate::fail!("{id} asks the human, and this is the seat that asked: an answer is the human's. Nothing was done."); }
                let q = tr.at("question").clone();
                if !q.is_object() { crate::fail!("{id} asks no question now. Nothing was done."); }
                put_answer(tr, &q, &answer.clone().unwrap_or_default(), me.as_ref().map(|m| seat_words(m)).unwrap_or_else(|_| "you".into()), now);
                word = "answered";
            }
        }
        let next = tr.i("revision") + 1;
        tr.put("revision", next);
        if let Some(x) = &title { let n = crate::store::titles::titled(x, t.s("description")); if !n.title.is_empty() { t.put("title", n.title); t.put("description", n.description); } }
        if op == "done" { t.put("stage", "done"); t.del("kind"); let c = t.at("tracking").t("completed"); t.put("msg", c); } else { stage_fields(t, now); }
        let tr = t.obj_mut("tracking");
        let mut r = reply(&id, tr, op != "answer");
        if op == "claim" { r.as_object_mut().unwrap().put("tracking", view(&Value::Object(tr.clone()))); }
        note_op(tr, op, &op_id, &fp, &r);
        out = r;
        Ok(Change::Write)
    })?;
    let said = format!("{id}: {word} (revision {})", out.t("revision"));
    Ok((out, said))
}
/// The human's answer, held on the row for its seat (nothing is sent to it): the words, the choice they name, the
/// question they answer. The question is answered: the row goes back to its seat's work.
fn put_answer(tr: &mut Obj, q: &Value, a: &str, by: String, now: i64) {
    let choice = q.arr("choices").iter().map(|c| c.t("label")).find(|l| l.to_lowercase() == a.trim().to_lowercase());
    tr.put("answer", json!({ "text": a, "choice": choice, "ask": q.at("ask"), "at": now, "by": by }));
    tr.put("question", Value::Null);
}
/// An answer typed on the board (its reply box, the web board's, `tell`), to the question the row asks now: held on the
/// row as `track answer` holds it. `by`: the seat that runs it, where there is one; never the seat that asked.
/// `asked`: the question it was typed for (input.rs: fingerprint), "" for whatever it asks now; another one now: refused.
pub fn answer_now(id: &str, text: &str, by: &Result<Obj, String>, asked: &str) -> Res<crate::store::tasks::Task> {
    let a = crate::store::tasks::one_line(text, 500);
    if a.is_empty() { crate::fail!("Nothing to send."); }
    update(id, |t| {
        if t.b("archivedAt") || t.s("stage") == "done" { crate::fail!("{id} is {}: nothing is asked there now.", if t.b("archivedAt") { "archived" } else { "done" }); }
        let owner = t.at("tracking").at("owner").clone();
        if by.as_ref().is_ok_and(|m| same(&owner, &Value::Object(m.clone()))) { crate::fail!("{id} asks the human, and this is the seat that asked: an answer is the human's. Nothing was done."); }
        let q = t.at("tracking").at("question").clone();
        if !q.is_object() { crate::fail!("{id} asks no question now. It is the own work of {}, and the board sends nothing to that seat: tell it in its own pane.", seat_words(&owner)); }
        if !asked.is_empty() && input::fingerprint(&q) != asked { crate::fail!("{id} asks another question since you began your answer: read it again. Your words were not used."); }
        let now = crate::clock::now();
        let tr = t.obj_mut("tracking");
        put_answer(tr, &q, &a, by.as_ref().map(|m| seat_words(&Value::Object(m.clone()))).unwrap_or_else(|_| "you".into()), now);
        let next = tr.i("revision") + 1;
        tr.put("revision", next);
        stage_fields(t, now);
        Ok(Change::Write)
    })
}
