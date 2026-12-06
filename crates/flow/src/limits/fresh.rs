//! A fresh session near the token limit (`limit.handovers`, docs/limits.md): when a task comes near `limit.tokens`
//! (85% of it) while its agent works, or when a review's findings would go back to an agent that near it, the board
//! stops the agent and starts the same program again in the same pane and worktree, with a new conversation and a
//! hand-over note (the task, its commits, what is not committed, where it stood in its turn by its own saved
//! conversation, its last words, the open findings). `limit.tokens` counts again from there; `limit.total` never
//! does. At most `limit.handovers` times since you last carried on after a limit: then the task stops at its limit and waits for you, as it always did. Each one is a `handovers` entry of
//! `kind: "session"` with the tokens used, and the note is kept beside the task (`handover-<n>.md`).
use super::reached::{stopped_here, which};
use super::run::{limit_said, total_of, used_of};
use super::spent::{can_count, count, owe};
use crate::agents::installed;
use crate::agents::turn_progress::progress;
use crate::delegate::start_agent;
use crate::err::Res;
use crate::finish::hand_over::took_over_prompt;
use crate::finish::shared::{fail, failure, FailHow};
use crate::flow::live::terminals;
use crate::flow;
use crate::json::*;
use crate::runner::{claim, is_aborted, release, Guard};
use crate::store::files::dir_of;
use crate::store::repos::cwd_of;
use std::path::Path;
use crate::store::handovers::{handover_line, handovers, log_handover, on_now};
use crate::store::settings::lookup::{setting_text, work};
use crate::store::settings::values::{tokens_of, tokens_say, NONE};
use crate::store::marks::pending_events;
use crate::store::tasks::{get, update_wait, Change, Task};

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
const KEPT: [&str; 10] = ["session", "transcript", "handled", "usage", "spent", "freshSessions", "handovers", "review", "reviewRounds", "freshTerm"];
/// Start the task's agent afresh, when `due` says it may. `findings`: what goes to it besides the note (a review's
/// findings). `also`: what else changes on the task with it. True when the fresh session is on the task, or when it
/// could not be started after the agent was stopped: then the task has failed, visibly, with its old conversation kept.
pub fn fresh_session(id: &str, g: &mut Guard, findings: &str, also: impl FnOnce(&mut Task)) -> Res<bool> {
    let t = g.check()?;
    if words_waiting(&t) { return Ok(false); }
    let t = count(id, "agent", 10000).unwrap_or(t);
    let Some((limit, used)) = due(&t) else { return Ok(false) };
    let api = flow::task::h(&t);
    let pane = t.at("link").t("pane");
    if api.pane_get(&pane).is_none() { return Ok(false); }
    let Ok(a) = api.agent_get(&pane) else { return Ok(false) }; // herdr cannot say: nothing is stopped on a guess
    let Some((term, pids)) = owned_pids(&t, &api, &pane, a.as_ref()) else { return Ok(false) };
    g.check()?; // a turn that ended meanwhile goes to the finish line, and nothing is stopped
    // Every process it had must have ended (also one herdr no longer counts as the agent): until then it may still
    // write to its conversation, and nothing new is started.
    if !pids.is_empty() && !api.pids_quit(&pane, &pids, crate::finish::shared::ms("HERDR_PROJECTS_QUIT_MS", 6000)) {
        fail(&mut Guard::free(id), failure("agent", "Could not stop the agent for a fresh session", &format!("The task came near its token limit ({limit}), and the board stopped its agent to start it afresh, but not every process of it ended: no fresh session was started."), "Look at its pane, then retry or reply to it."), FailHow::default())?;
        return Ok(true);
    }
    // Read to its end now that it has stopped: what it used last may take the task past `limit.total`. Then no fresh
    // session is started, and the task stops there and waits for you.
    let t = count(id, "agent", 10000).unwrap_or(t);
    if let Some((_, total, all)) = which(&t).filter(|w| w.0 == "total") { stopped_here(id, "total", &total, all); return Ok(true); }
    let used = used_of(&t).max(used);
    let seen = if a.as_ref().map(|a| a.s("agent_status") == "working").unwrap_or(false) { stood(&t) } else { String::new() }; // mid-turn only
    let before: Obj = KEPT.iter().map(|k| (k.to_string(), t.at(k).clone())).collect();
    match started(id, g, &t, (&limit, used), findings, &seen, &term, also) {
        Ok(()) => Ok(true),
        // You stopped it, or archived it: it stays as you left it.
        Err(e) if get(id).map(|t| t.s("stage") == "stopped" || t.b("archivedAt")).unwrap_or(true) => Err(e),
        // Its agent is stopped and no fresh one is on it: said on the task, with its old conversation back for a retry.
        Err(e) => {
            let _ = update_wait(id, 10000, |t| { for (k, v) in before { t.insert(k, v); } Ok(Change::Write) });
            fail(&mut Guard::free(id), failure("agent", "Could not start a fresh session", &format!("The agent was stopped near its token limit ({limit}) to start it afresh, and the fresh session could not be started: {}", e.msg), "Retry to start the agent again in its old conversation, or reply to it."), FailHow::default())?;
            Ok(true)
        }
    }
}
/// For a fresh session's start (`freshTerm` on the task, the terminal its agent was stopped in): is the pane still that
/// terminal? Asked before each step of the start that types or starts something in the pane (delegate/launch.rs).
pub fn still_ours(api: &crate::herdr::Herdr, t: &Task, pane: &str) -> Res<()> {
    if t.b("freshTerm") && api.pane_get(pane).map(|p| p.t("terminal_id")).as_deref() != Some(t.s("freshTerm")) { crate::fail!("its pane is another terminal's now"); }
    Ok(())
}
/// The pane's terminal, when it is one the task's agent was seen in. herdr hands a closed pane's id to the next pane
/// opened.
fn own_terminal(t: &Task, api: &crate::herdr::Herdr, pane: &str) -> Option<String> {
    let term = api.pane_get(pane).map(|p| p.t("terminal_id")).unwrap_or_default();
    (!term.is_empty() && terminals(t).contains(&term)).then_some(term)
}
/// The processes of the task's own agent in its pane, the only ones that may be stopped: read while the pane's terminal
/// is the agent's, before and after (a terminal that took the pane's id over in between is seen), and the agent there
/// the one the task named. None: not its own, or herdr cannot say; then nothing is stopped.
pub(crate) fn owned_pids(t: &Task, api: &crate::herdr::Herdr, pane: &str, a: Option<&Value>) -> Option<(String, Vec<i64>)> {
    let (named, there) = (t.at("link").t("agent"), a.map(|a| a.t("name")).unwrap_or_default());
    if !(named.is_empty() || there.is_empty() || named == there) { return None; }
    let term = own_terminal(t, api, pane)?;
    // Only when the leader of what is in front is the agent's program, with what runs in its group: never a command of
    // yours that is in front while the agent waits stopped behind it (Ctrl-Z), whatever its arguments, nor a shell's.
    let (agent_in_front, pids) = api.front_of(pane, crate::agents::kinds::program(t.s("agent")))?;
    if a.is_some() && !agent_in_front { return None; } // its agent is not what is in front
    if a.is_none() && !pids.is_empty() { return None; } // no agent, and something runs: not the board's
    (own_terminal(t, api, pane)? == term).then_some((term, pids))
}
/// Where it stood in the turn it was stopped in, from its saved conversation: its own words of that turn and its
/// to-do list (Claude Code), else its last message of that turn. Nothing of its screen.
fn stood(t: &Task) -> String {
    let k = t.t("agent");
    let Some(turn) = installed::read_turn_of(&k, t.so("transcript").map(Path::new), t.s("session"), &cwd_of(t), false) else { return String::new() };
    let p = turn.file.as_deref().map(|f| progress(&k, f)).unwrap_or_default();
    let (todos, left_out) = (p.todos, p.left_out);
    let words = if p.words.is_empty() && !turn.said.trim().is_empty() && turn.said != t.s("said") { vec![turn.said.trim().to_string()] } else { p.words };
    let whole = turn.file.as_ref().map(|f| format!("Its whole conversation is saved at {}: read in it what you need of that turn.", f.display())).unwrap_or_default();
    [if words.is_empty() { String::new() } else { format!("It was stopped in the middle of a turn. What it wrote in that turn, oldest first (what it did, and what it meant to do next):\n{}{}", if left_out > 0 { format!("- ({left_out} earlier messages of that turn are left out here. {whole})\n") } else { String::new() }, words.iter().map(|w| format!("- {w}")).collect::<Vec<_>>().join("\n")) },
        if todos.is_empty() { String::new() } else { format!("Its to-do list when it was stopped:\n{}", todos.join("\n")) },
        if words.is_empty() && todos.is_empty() { String::new() } else { "Check what it says it did against the worktree before you build on it, then do what is not done.".into() }]
        .into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n")
}
/// The agent is stopped: the hand-over written on the task, and the same program started with a new conversation.
#[allow(clippy::too_many_arguments)]
fn started(id: &str, g: &mut Guard, t: &Task, (limit, used): (&str, f64), findings: &str, seen: &str, term: &str, also: impl FnOnce(&mut Task)) -> Res<()> {
    let (from, n, max) = (on_now(t, &work(Some(t)).t("worker.agent")), t.i("freshSessions") + 1, most(t));
    let why = format!("near its {limit} token limit, with {} used", tokens_say(used));
    let memo = dir_of(id).join(format!("handover-{}.md", handovers(t).len() + 1));
    let who = format!("You are a fresh session of this task's agent ({from}), the {} of at most {max}. The session before you came near the task's token limit ({why}), so the board stopped it and started you with an empty conversation, to keep the cost down. Read only what you need.", ["first", "second", "third"].get(n as usize - 1).map(|s| s.to_string()).unwrap_or_else(|| format!("number {n}")));
    let prompt = took_over_prompt(t, &who, findings, seen);
    let _ = std::fs::write(&memo, format!("{prompt}\n"));
    let mut entry = Value::Null;
    g.set(|t| {
        log_handover(t, "worker", &from, &from, &why);
        let mut all = handovers(t);
        if let Some(h) = all.last_mut().and_then(|h| h.as_object_mut()) { h.put("kind", "session"); h.put("tokens", used); h.put("limit", limit); h.put("memo", memo.display().to_string()); entry = Value::Object(h.clone()); }
        t.put("handovers", all);
        t.put("freshSessions", n);
        owe(t, "agent"); // what it wrote after the count above is read with the next count
        let base = t.at("spent").f("base") + used;
        t.obj_mut("spent").put("base", base);
        t.put("session", Value::Null); t.put("transcript", Value::Null); t.put("usage", Value::Null);
        let h = t.obj_mut("handled"); h.put("msg", Value::Null); h.put("pos", 0);
        // What the stopped session reported is handled: its turn's end is not the fresh one's.
        let seq = t.at("eventSeq").clone(); t.put("eventsHandled", seq); t.put("events", json!([]));
        t.put("freshTerm", term); // its start types and starts only while the pane is still this terminal (still_ours)
        also(t);
    })?;
    crate::memory_wait::hold(g)?; // too little memory for its program: it waits here
    // Once its program was started, it is on the task: a turn the hook saw begin meanwhile is the fresh session's own.
    let how = match start_agent(id, g, &prompt, None) { Err(e) if !is_aborted(&e) => return Err(e), Ok(h) => h, Err(_) => "" };
    // A note that waits behind a dialog keeps the terminal it may go to, until it goes (hook.rs).
    if let Ok(t) = update_wait(id, 10000, |t| { if t.s("stage") != "working" { return Ok(Change::Keep); } if how != "queued" { t.del("freshTerm"); } t.put("msg", handover_line(&entry)); t.put("since", crate::clock::now()); t.put("workAt", crate::clock::now()); Ok(Change::Write) }) { flow::sidebar::tell_sidebar(&t); }
    Ok(())
}
/// Words of yours its conversation holds and no note would: text typed and not taken yet, or a chat with it while its
/// work is reviewed. Its agent is not stopped then.
fn words_waiting(t: &Task) -> bool { t.b("sent") || t.b("unsent") || t.at("chat").b("during") }
/// A turn of yours (a reply, or words typed in its terminal) is not cut short either: it runs to its end, and stops
/// there at its limit as it always did.
fn yours(t: &Task) -> bool { !(t.at("expectedWake").is_object() || t.s("turnBy") == "start" || t.b("cutRetry")) || words_waiting(t) }
/// The runner the limits' pass starts (`fresh`): the agent is near its token limit mid-turn.
pub fn fresh_job(id: &str) {
    let Ok(Some(t)) = claim(id, "fresh", |_| {}) else { return };
    let mut g = Guard::new(id);
    g.expect(&t, &[]);
    // Its turn ended already (a report waits for the finish line), or it is not at work: nothing is stopped.
    let working = t.s("stage") == "working" && pending_events(&t).is_empty() && !yours(&t) && flow::task::h(&t).agent_get(t.at("link").s("pane")).ok().flatten().map(|a| a.s("agent_status") == "working").unwrap_or(false);
    if working {
        if let Err(e) = fresh_session(id, &mut g, "", |_| {}) {
            if !is_aborted(&e) { let _ = fail(&mut g, failure("agent", "Could not start a fresh session", &e.msg, "Retry to start the agent again, or reply to it."), FailHow::default()); }
        }
    }
    release(id, false);
}
