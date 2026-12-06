//! A limit is reached: the agent is stopped, its work is kept as it is, nothing is merged, and the task waits for you
//! under "needs you" with one plain line (`stopped at its 2h limit`, `stopped at 2m tokens`). The stop is the board's
//! own stop (the stage is "stopped"), marked with what stopped it: `limitStop: { what, limit, role, used, at, freshSessions }`. From
//! there the task only moves when somebody says so: a reply or "continue", "take it as it is", or a higher limit,
//! which the tick sees and carries on with by itself.
use super::run::{limit_said, stop_line, stopped_at_limit, total_of, used_of};
use super::spent::count;
use crate::clock::now;
use crate::json::*;
use crate::store::settings::lookup::setting_text;
use crate::store::settings::values::{ms, tokens_of, NONE};
use crate::store::tasks::{get, update_wait, Change, Task};

#[derive(Default)]
pub struct StopHow { pub role: String, pub review: bool, pub ready: bool, pub done: String }
/// Stop a task at a limit. `review`: the reviewer's findings were kept and are what "continue" sends back. `ready`: the
/// work is finished and carrying on puts it up for approval. `done`: there is nothing to land, and carrying on ends it.
pub fn stop_at(id: &str, what: &str, limit: &str, used: f64, how: StopHow) -> Option<Task> {
    let role = if how.role.is_empty() { "agent".to_string() } else { how.role.clone() };
    count(id, &role, 2000); // what it used up to here, read while the task still names its conversation
    let _ = crate::actions::talk::board_stop(id);
    // A stop at the tokens is the one at `limit.total` when that is the one reached.
    let (what, limit, used) = match get(id).as_ref().and_then(which) { Some(w) if what == "tokens" => w, _ => (what.to_string(), limit.to_string(), used) };
    let fresh = get(id).map(|t| t.i("freshSessions")).unwrap_or(0);
    let t = update_wait(id, 10000, move |t| {
        if t.s("stage") != "stopped" { return Ok(Change::Keep); }
        mark(t, &what, &limit, &role, used, &how, fresh);
        Ok(Change::Write)
    }).ok();
    if let Some(t) = &t { crate::flow::sidebar::tell_sidebar(t); }
    t
}
/// The stop's mark: what stopped it, and the row's line.
fn mark(t: &mut Task, what: &str, limit: &str, role: &str, used: f64, how: &StopHow, fresh: i64) {
    let mut ls = obj(json!({ "what": what, "limit": limit, "role": role, "used": used, "at": now() }));
    if how.review { ls.put("review", true); }
    if how.ready { ls.put("ready", true); }
    if !how.done.is_empty() { ls.put("done", how.done.clone()); }
    if fresh > 0 && what != "time" { ls.put("freshSessions", fresh); }
    t.put("limitStop", ls);
    t.put("msg", format!("{}{}", stop_line(what, limit), if fresh > 0 && what != "time" { format!(" after {fresh} fresh session{}", if fresh == 1 { "" } else { "s" }) } else { String::new() }));
    t.put("runCarry", Value::Null);
}
/// The same stop for a task whose agent the caller has ended already (limits/fresh.rs: the agent stopped for a fresh
/// session, and its last tokens took the task past `limit.total`). The runner that calls it is not stopped with it.
pub fn stopped_here(id: &str, what: &str, limit: &str, used: f64) -> Option<Task> {
    let fresh = get(id).map(|t| t.i("freshSessions")).unwrap_or(0);
    let t = update_wait(id, 10000, |t| {
        t.put("stage", "stopped"); t.put("stoppedAt", now()); t.put("turnOpen", false);
        for k in ["expectedWake", "watch", "mergeIntent", "waiting"] { t.put(k, Value::Null); }
        mark(t, what, limit, "agent", used, &StopHow::default(), fresh);
        Ok(Change::Write)
    }).ok();
    if let Some(t) = &t { crate::flow::sidebar::tell_sidebar(t); }
    t
}
/// Has this task used its tokens? Counted now, at the end of a turn. Returns (limit, used) when it has.
pub fn tokens_over(id: &str, role: &str) -> Option<(String, f64)> {
    let t = if role.is_empty() { get(id) } else { count(id, role, 10000) };
    over_now(t.as_ref()?)
}
/// The same of a task as it stands, with nothing read: asked before anything merges by itself.
pub fn over_now(t: &Task) -> Option<(String, f64)> { which(t).map(|(_, limit, used)| (limit, used)) }
/// Which token limit the task has reached, `limit.total` first (carrying on after it gives both), then `limit.tokens`:
/// (what, limit, used).
pub fn which(t: &Task) -> Option<(String, String, f64)> {
    if !limit_said(t) { return None; }
    for (what, used) in [("total", total_of(t)), ("tokens", used_of(t))] {
        let limit = setting_text(&format!("limit.{what}"), Some(t));
        if limit != NONE && used >= tokens_of(&limit) as f64 { return Some((what.to_string(), limit, used)); }
    }
    None
}
/// Is a task that a limit stopped under that limit again, as the settings stand now? (It was raised, or taken away.)
pub fn lifted(t: &Task) -> bool {
    if !stopped_at_limit(t) { return false; }
    let ls = t.at("limitStop");
    let limit = setting_text(&format!("limit.{}", ls.s("what")), Some(t));
    if limit == NONE { return true; }
    match ls.s("what") { "time" => ms(&limit) as f64 > ls.f("used"), "total" => tokens_of(&limit) as f64 > total_of(t), _ => tokens_of(&limit) as f64 > used_of(t) }
}
