//! A fresh session near the token limit (`limit.handovers`, docs/limits.md): when a task comes near `limit.tokens`
//! (85% of it) while its agent works, or when a review's findings would go back to an agent that near it, the board
//! stops the agent and starts the same program again in the same pane and worktree, with a new conversation and a
//! hand-over note (the task, its commits, what is not committed, its last words, the open findings). `limit.tokens`
//! counts again from there; `limit.total` never does. At most `limit.handovers` times since you last carried on after a
//! limit: then the task stops at its limit and waits for you, as it always did. Each one is a `handovers` entry of
//! `kind: "session"` with the tokens used, and the note is kept beside the task (`handover-<n>.md`).
use super::run::{limit_said, total_of, used_of};
use super::spent::{can_count, count, owe};
use crate::agents::screen_text::agent_words;
use crate::delegate::start_agent;
use crate::err::Res;
use crate::finish::hand_over::took_over_prompt;
use crate::finish::shared::{fail, failure, last_lines, FailHow};
use crate::flow;
use crate::herdr::api::read_screen;
use crate::json::*;
use crate::runner::{claim, is_aborted, release, Guard};
use crate::store::files::dir_of;
use crate::store::handovers::{handover_line, handovers, log_handover, on_now};
use crate::store::settings::lookup::{setting_text, work};
use crate::store::settings::values::{tokens_of, tokens_say, NONE};
use crate::store::tasks::Task;

/// From this share of `limit.tokens` on, the agent is started afresh.
pub const SHARE: f64 = 0.85;
/// How many fresh sessions the board may still start by itself, as the settings stand now.
fn most(t: &Task) -> i64 { setting_text("limit.handovers", Some(t)).parse().unwrap_or(0) }
/// May the board start this task's agent afresh now? (`limit.tokens`, what counts against it) when it may.
/// Not for a task done several times at once, a planner, a chat or a parked task: those stop at their limit.
pub fn due(t: &Task) -> Option<(String, f64)> {
    if !limit_said(t) || t.b("archivedAt") || t.b("attemptOf") || !t.arr("attempts").is_empty() || crate::plan::planner(t) || crate::chat_only::is_chat(t) || crate::land::park::parking(t) { return None; }
    if !t.at("link").b("pane") || !can_count(t.s("agent")) || t.i("freshSessions") >= most(t) { return None; }
    let (limit, total) = (setting_text("limit.tokens", Some(t)), setting_text("limit.total", Some(t)));
    if limit == NONE || (total != NONE && total_of(t) >= tokens_of(&total) as f64) { return None; }
    let used = used_of(t);
    (used >= SHARE * tokens_of(&limit) as f64).then_some((limit, used))
}
/// What a fresh session changes on the task, put back whole when it cannot be started.
const KEPT: [&str; 9] = ["session", "transcript", "handled", "usage", "spent", "freshSessions", "handovers", "review", "reviewRounds"];
/// Start the task's agent afresh, when `due` says it may. `findings`: what goes to it besides the note (a review's
/// findings). `also`: what else changes on the task with it. True when the fresh session is on the task.
pub fn fresh_session(id: &str, g: &mut Guard, findings: &str, also: impl FnOnce(&mut Task)) -> Res<bool> {
    let t = g.check()?;
    if due(&t).is_none() { return Ok(false); }
    let t = count(id, "agent", 10000).unwrap_or(t);
    let Some((limit, used)) = due(&t) else { return Ok(false) };
    let api = flow::task::h(&t);
    let pane = t.at("link").t("pane");
    if api.pane_get(&pane).is_none() { return Ok(false); }
    let a = api.agent_get(&pane).ok().flatten();
    // What it was at, read before it is stopped: its words, not its frames.
    let seen = last_lines(&agent_words(&read_screen(&api, &pane, a.as_ref().map(|a| a.s("agent_status")), 60)), 12);
    if a.is_some() && !api.pane_quit(&pane, 6000) { return Ok(false); }
    let (from, n, max) = (on_now(&t, &work(Some(&t)).t("worker.agent")), t.i("freshSessions") + 1, most(&t));
    let why = format!("near its {limit} token limit, with {} used", tokens_say(used));
    let memo = dir_of(id).join(format!("handover-{}.md", handovers(&t).len() + 1));
    let who = format!("You are a fresh session of this task's agent ({from}), the {} of at most {max}. The session before you came near the task's token limit ({why}), so the board stopped it and started you with an empty conversation, to keep the cost down. Read only what you need.", ["first", "second", "third"].get(n as usize - 1).map(|s| s.to_string()).unwrap_or_else(|| format!("number {n}")));
    let prompt = took_over_prompt(&t, &who, findings, &seen);
    let _ = std::fs::write(&memo, format!("{prompt}\n"));
    let before: Obj = KEPT.iter().map(|k| (k.to_string(), t.at(k).clone())).collect();
    let mut entry = Value::Null;
    g.set(|t| {
        log_handover(t, "worker", &from, &from, &why);
        let mut all = handovers(t);
        if let Some(h) = all.last_mut().and_then(|h| h.as_object_mut()) { h.put("kind", "session"); h.put("tokens", used); h.put("limit", limit.clone()); h.put("memo", memo.display().to_string()); entry = Value::Object(h.clone()); }
        t.put("handovers", all);
        t.put("freshSessions", n);
        owe(t, "agent"); // what it wrote after the count above is read with the next count
        let base = t.at("spent").f("base") + used;
        t.obj_mut("spent").put("base", base);
        t.put("session", Value::Null); t.put("transcript", Value::Null); t.put("usage", Value::Null);
        let h = t.obj_mut("handled"); h.put("msg", Value::Null); h.put("pos", 0);
        also(t);
    })?;
    crate::memory_wait::hold(g)?; // too little memory for its program: it waits here
    if let Err(e) = start_agent(id, g, &prompt, None) {
        if !is_aborted(&e) { g.set(|t| { for (k, v) in before { t.insert(k, v); } })?; }
        return Err(e);
    }
    let t = g.set(|t| { t.put("msg", handover_line(&entry)); t.put("since", crate::clock::now()); t.put("workAt", crate::clock::now()); })?;
    flow::sidebar::tell_sidebar(&t);
    Ok(true)
}
/// The runner the limits' pass starts (`fresh`): the agent is near its token limit mid-turn.
pub fn fresh_job(id: &str) {
    let Ok(Some(t)) = claim(id, "fresh", |_| {}) else { return };
    let mut g = Guard::new(id);
    g.expect(&t, &[]);
    let working = t.s("stage") == "working" && flow::task::h(&t).agent_get(t.at("link").s("pane")).ok().flatten().map(|a| a.s("agent_status") == "working").unwrap_or(false);
    if working {
        if let Err(e) = fresh_session(id, &mut g, "", |_| {}) {
            if !is_aborted(&e) { let _ = fail(&mut g, failure("agent", "Could not start a fresh session", &e.msg, "Retry to start the agent again, or reply to it."), FailHow::default()); }
        }
    }
    release(id, false);
}
