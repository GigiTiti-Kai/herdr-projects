//! The record-only closeout before a worker's space is closed or a coordinator is stopped or begun anew
//! (`workspace.closeout`, off unless you turn it on): the board types a `/session-close` that ships, pushes, merges and
//! reviews nothing into the agent, as a turn of its own that the finish line never takes for one (a done task's turns
//! are not finishes: hook.rs). Each step is proved apart, and the record (`closeout`) moves on only at a proved one
//! (`phase`): `checkpointing` (sent), `saved` (Agent Memory's queue holds a job accepted for that session, from that
//! folder, after it was sent: memory_queue.rs, looked up again on every pass), then the exit decided now (the agent's
//! own last reply, read from its saved conversation, is its reply to the closeout and says `safe to Exit`; it is at
//! rest with nothing under it), `/exit` typed (`closing`), `agent_exited` (herdr sees no agent in the pane, the
//! processes that were the agent have ended, and nothing runs at its shell) and, for a task, `pane_closed`
//! (cleanup.rs). New input (a reply that is not the closeout's, a turn beyond its own, another session, a new branch
//! tip), an agent gone before it was told to exit, a dialog, an Exit blocked, or anything still unproved once
//! `workspace.closeoutWait` has passed since the first look: nothing more is typed and nothing is closed, and the reason
//! is said. Nothing is ever sent twice. Only a worker's own pane and a coordinator's: no reviewer, watcher or planner.
use crate::agents::installed::read_turn_of;
use crate::clock::now;
use crate::flow::task::h;
use crate::herdr::Herdr;
use crate::json::*;
use crate::memory_queue::{accepted, jobs_of};
use crate::store::repos::{cwd_of, folder_of, git_out};
use crate::store::settings::lookup::setting;
use crate::store::settings::values::ms;
use crate::store::tasks::{update_wait, Change, Task};
use std::path::{Path, PathBuf};
/// Whether its input box is empty, read with its colours (input_box.rs).
pub use super::input_box::draft;

/// Go: clean up (or stop). Wait: look again on the next pass. Held: keep it as it is, say why, and stop trying.
#[derive(Debug, PartialEq)]
pub enum Gate { Go, Wait(String), Held(String) }
pub const WORDS: &str = "記録だけの session-close。ship・push・merge・PR・再 review・削除はしない。自分が所有し現在の権限で止められる背景処理（監視・cron・接続）だけ止めてから報告。他者・共有・所有不明のものは止めず、巻き込む可能性があれば残して理由付きで保留";
/// What is typed: the skill's own command for the agent's program (Codex names skills with `$`).
pub fn prompt(agent: &str) -> String { format!("{} {WORDS}{ASK}", if agent.starts_with("codex") { "$session-close" } else { "/session-close" }) }
/// The Exit decision asked for in a form the board can read without guessing: a last line of its own.
pub const ASK: &str = "。終了してよいと判断した時だけ、返事の最後の行に `safe to Exit` とだけ書く（それ以外は書かない）";
pub const EXIT: &str = "/exit";
/// The session-close skill's own words for its Exit decision.
pub const SAFE: &str = "safe to Exit";
pub fn on(t: Option<&Task>) -> bool { setting("workspace.closeout", t) == json!(true) }
pub fn held(why: impl std::fmt::Display) -> Gate { Gate::Held(format!("{HELD}: {why}. Nothing more was typed")) }
/// How a held closeout's line starts, kept with the task (`kept`) once it was held.
pub const HELD: &str = "closeout 未確認";
pub fn was_held(t: &Obj) -> bool { t.arr("kept").iter().any(|k| k.as_str().is_some_and(|k| k.starts_with(HELD))) }

/// The agent a closeout is for, as its owner knows it. `tip`: its branch; `work`: its worktree's own HEAD and what is
/// changed in it. `terminal`: the terminal its agent was started in ("" when not
/// known: then the one herdr shows at the send is the one every later look must see). `events`: the turn ends its hook
/// filed (0 without one). `own_turn`: a save it made in its own last turn before the send counts too (a close you asked
/// for: an agent that closed itself out already saves nothing new).
pub struct Who { pub api: Herdr, pub pane: String, pub terminal: String, pub session: String, pub transcript: String, pub agent: String, pub cwd: PathBuf, pub tip: String, pub work: String, pub events: i64, pub wait_ms: i64, pub own_turn: bool }
/// One look. `rec`: the record so far; `save(patch, whole)`: merge into it, or (`whole`) start it again from the patch,
/// false when it could not be written. What is typed is written down as on its way first (`sending`, `exiting`): a
/// record left so (it went in, or not; the record after could not be written) is never sent again.
pub fn step(w: &Who, rec: &Value, save: &dyn Fn(Value, bool) -> bool) -> Gate {
    let phase = rec.s("phase");
    if phase == "sending" || phase == "exiting" { return held(format!("whether {} went in is not known (herdr erred while it typed, or its record could not be written after it)", if phase == "sending" { "the closeout" } else { "/exit" })); }
    if phase.is_empty() && !rec.has("waitFrom") { save(json!({ "waitFrom": now() }), false); }
    let since = if phase == "closing" { rec.i("exitAt") } else if !phase.is_empty() { rec.i("sentAt") } else if rec.has("waitFrom") { rec.i("waitFrom") } else { now() };
    let late = now() - since > w.wait_ms.max(1);
    let wait = |why: &str| if late { held(why) } else { Gate::Wait(format!("Closeout not through yet: {why}")) };
    let (api, pane) = (&w.api, w.pane.as_str());
    let a = match api.agent_get(pane) {
        Err(e) => return wait(&format!("herdr did not answer for its agent ({})", e.code)), // an error is not a pane gone
        Ok(None) if phase == "closing" || phase == "agent_exited" => {
            // The pane is still the one its agent was in: its terminal as at the send.
            if api.pane_get(pane).map(|p| p.t("terminal_id")) != Some(rec.t("terminal")) || rec.t("terminal").is_empty() { return held("another terminal than its agent's is in its pane, or herdr does not say which"); }
            if !api.pids_gone(pane, &rec.arr("pids").iter().map(|p| p.as_i64().unwrap_or(0)).collect::<Vec<_>>()) { return wait("its agent's process has not ended"); }
            if !api.pane_idle(pane) { return wait("its agent left, but something still runs at its shell"); }
            if !shell_at_prompt(&api.pane_read(pane, "recent-unwrapped", Some(2000)).unwrap_or_default(), crate::agents::kinds::program(&w.agent)) { return held("its agent left, and its shell may hold words typed and not sent (or its prompt cannot be read)"); }
            if let Some(g) = still_saved(w, rec, &wait) { return g; } // nothing new since /exit, and the save still there
            if phase == "closing" { save(json!({ "phase": "agent_exited", "exitedAt": now() }), false); }
            return Gate::Go;
        }
        Ok(None) if phase.is_empty() => return held("no agent in its pane to save a record, so none can be proved"),
        Ok(None) => return held("its agent left its pane before it was told to exit"),
        Ok(Some(a)) => a,
    };
    if phase == "agent_exited" { return held("an agent is in its pane again"); }
    // The agent herdr shows there is the one this is for: its session, and its terminal.
    let (live_session, live_term) = (a.at("agent_session").t("value"), a.t("terminal_id"));
    if live_session != w.session { return held(if live_session.is_empty() { "herdr does not say which session is in its pane".to_string() } else { "another session than its own is in its pane".to_string() }); }
    let term = if phase.is_empty() { w.terminal.clone() } else { rec.t("terminal") };
    if live_term.is_empty() || (!term.is_empty() && live_term != term) { return held("another terminal than its agent's is in its pane, or herdr does not say which"); }
    let status = a.s("agent_status");
    if phase == "closing" { if let Some(g) = still_saved(w, rec, &wait) { return g; } return wait(&format!("its agent was told to exit and is still there ({status})")); }
    let busy = || if status == "working" { Some(wait("its agent's turn is under way")) } else if status != "idle" && status != "done" { Some(held(format!("its agent is {} (a dialog, or herdr cannot place it)", if status.is_empty() { "unknown" } else { status }))) } else { None };
    // Words of yours waiting unsent in its input box would go in with whatever is typed: nothing is typed then.
    let draft = || match draft(&api.agent_screen(pane).unwrap_or_default()) { Some(d) if d.is_empty() => None, Some(d) => Some(held(format!("words wait unsent in its input box ({})", crate::store::tasks::one_line(&d, 60)))), None => Some(held("its input box cannot be read, so it cannot be told empty")) };
    if phase.is_empty() {
        // Nothing sent yet: typed only into an agent plainly at rest, whose saved conversation can be read.
        if let Some(g) = busy() { return g; }
        if w.session.is_empty() { return held("its agent's session is not known, so its record could not be proved"); }
        if !api.pane_childless(pane, a.s("agent")) { return wait("a command still runs under its agent"); }
        if let Some(g) = draft() { return g; }
        let text = prompt(&w.agent);
        let sent = now(); // taken before it goes in
        // From when a save counts: the send, or the start of its last turn, when that turn is over and it may count.
        let from = if w.own_turn { last_turn(w).filter(|t| t.finished && t.began > 0).map(|t| t.began.min(sent)).unwrap_or(sent) } else { sent };
        if !save(json!({ "phase": "sending", "sentAt": sent, "saveFrom": from, "events": w.events, "session": w.session, "terminal": live_term, "tip": w.tip, "work": w.work, "cwd": w.cwd.display().to_string() }), true) { return wait("its record could not be written, so nothing was typed"); }
        return match type_in(w, &live_term, pane, &text, save) {
            Ok(_) => { save(json!({ "phase": "checkpointing" }), false); Gate::Wait("Closeout sent: waiting for Agent Memory to accept it".into()) }
            Err((e, false)) => { save(json!({ "phase": "", "failed": e.clone() }), false); held(format!("nothing was typed: {e}")) }
            Err((e, true)) => held(format!("whether the closeout went in is not known (herdr: {e})")), // its record stays `sending`
        };
    }
    // New input since it was sent: what any save proves is out of date, and nothing more is typed.
    if rec.s("session") != w.session { return held("its agent's session changed since it was sent"); }
    if rec.s("tip") != w.tip || rec.s("work") != w.work || rec.s("cwd") != w.cwd.display().to_string() { return held("its branch moved since it was sent"); }
    if w.events - rec.i("events") > 1 { return held("new input reached its agent after it was sent"); }
    if let Some(g) = busy() { return g; }
    // Its own last reply: the closeout's (begun by its words after it was sent, the same one each look), its Exit decision.
    let Some(turn) = last_turn(w) else { return wait("its saved conversation cannot be read") };
    if !turn.finished || turn.pending || turn.began < rec.i("sentAt") { return wait("its reply to the closeout has not ended yet"); }
    if !turn.asked.contains(WORDS) { return held("new input reached its agent after it was sent (its last turn answers something else)"); }
    if rec.has("turn") && rec.s("turn") != turn.id { return held("new input reached its agent after it was sent"); }
    if !rec.has("turn") { save(json!({ "turn": turn.id }), false); }
    if !safe(&turn.said) { return held(format!("its reply gives no Exit decision (a last line `{SAFE}`): {}", crate::store::tasks::one_line(&turn.said, 160))); }
    let job = match accepted_job(w, rec) { Ok(j) => j, Err(why) if why.starts_with(LATE_JOB) => return held(why), Err(why) => return wait(&why) };
    if phase == "checkpointing" { save(json!({ "phase": "saved", "job": job, "savedAt": now() }), false); }
    // The exit, decided now: at rest, nothing under it, nothing unsent, its processes known (to see them end).
    if !api.pane_childless(pane, a.s("agent")) { return wait("a command still runs under its agent"); }
    if let Some(g) = draft() { return g; }
    let pids = match api.front_pids(pane) { Some(p) if !p.is_empty() => p, _ => return wait("herdr does not say which process is its agent") };
    if !save(json!({ "phase": "exiting", "exitAt": now(), "job": job, "pids": pids }), false) { return wait("its record could not be written, so /exit was not typed"); }
    match type_in(w, &rec.t("terminal"), pane, EXIT, save) {
        Err((e, false)) => { save(json!({ "phase": "saved" }), false); return held(format!("/exit was not typed: {e}")); }
        Err((e, true)) => return held(format!("whether /exit went in is not known (herdr: {e})")), // its record stays `exiting`
        Ok(_) => {}
    }
    save(json!({ "phase": "closing" }), false);
    Gate::Wait("Closeout saved: its agent was told to exit".into())
}
fn last_turn(w: &Who) -> Option<crate::agents::read_turn::Turn> { read_turn_of(&w.agent, (!w.transcript.is_empty()).then(|| Path::new(&w.transcript)), &w.session, &w.cwd, false) }
/// The job that proves its save, accepted within `workspace.closeoutWait` of the send (one accepted later is past the
/// wait, and holds it like none).
fn accepted_job(w: &Who, rec: &Value) -> Result<String, String> {
    let jobs = jobs_of(&w.session)?;
    let j = accepted(&jobs, &w.cwd.display().to_string(), if rec.has("saveFrom") { rec.i("saveFrom") } else { rec.i("sentAt") }).ok_or_else(|| "Agent Memory has no accepted job for its session".to_string())?;
    if j.accepted - rec.i("sentAt") > w.wait_ms.max(1) { return Err(format!("{LATE_JOB} (its job came after the wait was over)")); }
    Ok(j.id)
}
const LATE_JOB: &str = "Agent Memory accepted its save too late";
/// After `/exit` went in: no turn since the closeout's but the exit itself, no turn end beyond, and its save still
/// accepted. None: so; else what to do.
fn still_saved(w: &Who, rec: &Value, wait: &dyn Fn(&str) -> Gate) -> Option<Gate> {
    if rec.s("session") != w.session { return Some(held("its agent's session changed since it was sent")); }
    if rec.s("tip") != w.tip || rec.s("work") != w.work || rec.s("cwd") != w.cwd.display().to_string() { return Some(held("its branch moved since it was sent")); }
    if w.events - rec.i("events") > 1 { return Some(held("new input reached its agent after /exit was typed")); }
    let Some(turn) = last_turn(w) else { return Some(wait("its saved conversation cannot be read")) };
    if turn.id != rec.s("turn") && !(is_exit(&turn.asked) && turn.began >= rec.i("exitAt")) { return Some(held("new input reached its agent after /exit was typed")); }
    accepted_job(w, rec).err().map(|why| if why.starts_with(LATE_JOB) { held(why) } else { wait(&why) })
}
/// The pane's shell, read from its screen, waits at a bare prompt: its last line is exactly the prompt its shell showed
/// before an earlier command (for a closeout: the line its agent's program was started from), with nothing after it.
/// A prompt's shape alone proves nothing: words typed after it may end like one. `program`: the command that earlier
/// line must start with ("" for any).
/// shortcut: a prompt that changes from line to line (a clock in it), or a launch line scrolled away, holds the closeout.
pub fn shell_empty(screen: &str) -> bool { shell_at_prompt(screen, "") }
pub fn shell_at_prompt(screen: &str, program: &str) -> bool {
    let lines: Vec<&str> = screen.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let Some((last, before)) = lines.split_last() else { return false };
    let head = format!("{last} ");
    !last.trim().is_empty() && before.iter().any(|l| l.strip_prefix(&head).is_some_and(|cmd| { let cmd = cmd.trim_start(); !cmd.is_empty() && (program.is_empty() || cmd == program || cmd.starts_with(&format!("{program} "))) }))
}
/// The prompt that began a turn is `/exit` itself: as typed, or as Claude Code keeps a command it ran (its name, its
/// message and its arguments, all empty but `/exit`), and nothing else besides.
fn is_exit(asked: &str) -> bool {
    let rest = ["<command-name>/exit</command-name>", "<command-message>exit</command-message>", "<command-args></command-args>"].iter().fold(asked.to_string(), |a, tag| a.replacen(tag, "", 1));
    asked.trim() == EXIT || (asked.trim_start().starts_with("<command-name>/exit</command-name>") && rest.trim().is_empty())
}
/// The last look right before anything is typed: its screen first, then herdr's answer the text goes in on: the same
/// session and terminal, at rest, nothing waiting unsent in its input box. Err: why, and whether it was handed to herdr
/// (then whether it went in is not known: an error from herdr does not prove nothing went in).
fn type_in(w: &Who, term: &str, pane: &str, text: &str, save: &dyn Fn(Value, bool) -> bool) -> Result<(), (String, bool)> {
    let no = |why: String| Err((why, false));
    let screen = w.api.agent_screen(pane).unwrap_or_default();
    let a = match w.api.agent_get(pane) { Ok(Some(a)) => a, Ok(None) => return no("its agent left its pane".into()), Err(e) => return no(format!("herdr did not answer ({})", e.code)) };
    if a.at("agent_session").t("value") != w.session || a.t("terminal_id") != term || term.is_empty() { return no("another session or terminal came into its pane right before".into()); }
    if !["idle", "done"].contains(&a.s("agent_status")) { return no(format!("its agent is {} right before", a.s("agent_status"))); }
    match draft(&screen) { Some(d) if d.is_empty() => {} Some(_) => return no("words wait unsent in its input box".into()), None => return no("its input box cannot be read".into()) }
    if !save(json!({}), false) { return no("its record is no longer this look's (another look took it over)".into()); } // last, right before it goes in
    match w.api.agent_prompt(pane, text) { Ok(_) => Ok(()), Err(e) if ["agent_prompt_stalled", "timeout"].contains(&e.code.as_str()) => Ok(()), Err(e) => Err((e.message, true)) } // these do not prove nothing went in: never typed twice
}
/// Its reply says it may exit: its own last line is `safe to Exit`, as is, at the line's start (not indented, quoted or
/// in a list: an example is no decision), said once, and nothing in it takes that back (`unsafe`, `not safe`, an Exit
/// blocked, a retraction).
pub fn safe(said: &str) -> bool {
    let low = said.to_lowercase();
    let last = said.lines().rev().map(str::trim_end).find(|l| !l.trim().is_empty()).unwrap_or("");
    let last = last.strip_prefix('`').and_then(|l| l.strip_suffix('`')).unwrap_or(last).trim_end_matches(['.', '。']);
    last == SAFE && said.matches(SAFE).count() == 1 && !["unsafe to exit", "not safe to exit", "never safe to exit", "exit blocked", "exit is blocked", "撤回", "do not exit", "don't exit"].iter().any(|n| low.contains(n))
}
/// Has the pane gone: herdr says there is no such pane. Some(false): it is there; None: herdr did not say.
pub fn pane_gone(api: &Herdr, pane: &str) -> Option<bool> {
    match api.call(crate::herdr::cli::args(&["pane", "get", pane])) { Ok(_) => Some(false), Err(e) if e.code.contains("not_found") => Some(true), Err(_) => None }
}
fn wait_ms(t: Option<&Task>) -> i64 { ms(setting("workspace.closeoutWait", t).as_str().unwrap_or("10m")) }

/// What a worktree holds, by content, read from disk itself: every tracked and untracked file's kind, mode and bytes
/// (a symbolic link's own target; a tracked file gone is noted as gone), and its index (what is staged), as one digest. Git only lists the paths, so
/// what it is told to overlook (`assume-unchanged`, `core.fileMode false`) still counts. None when any of it cannot be
/// read, a warning from git included (it skips a folder it cannot open, and says so only there), or a path is a
/// folder (a submodule): an unknown version is never taken for the same one.
pub fn changes_of(wt: &std::path::Path) -> Option<String> {
    let clean = |args: &[&str]| { let o = std::process::Command::new("git").args(args).current_dir(wt).stdin(std::process::Stdio::null()).output().ok()?; (o.status.success() && o.stderr.is_empty()).then_some(o.stdout) };
    // The index too: each tracked path's staged blob, mode and stage, so what is staged and not on disk still counts.
    let index = String::from_utf8(clean(&["ls-files", "--stage", "-z"])?).ok()?;
    let tracked: String = index.split('\0').filter(|e| !e.is_empty()).map(|e| e.split_once('\t').map(|(_, path)| path).unwrap_or(e)).collect::<Vec<_>>().join("\0");
    let untracked = String::from_utf8(clean(&["ls-files", "--others", "--exclude-standard", "-z"])?).ok()?;
    let mut d = sha1_smol::Sha1::new();
    d.update(index.as_bytes());
    for (side, list) in [("tracked", &tracked), ("untracked", &untracked)] {
        for f in list.split('\0').filter(|f| !f.is_empty()) {
            use std::os::unix::fs::PermissionsExt;
            let p = wt.join(f);
            let (kind, mode, body) = match std::fs::symlink_metadata(&p) {
                Err(e) if side == "tracked" && e.kind() == std::io::ErrorKind::NotFound => ("gone", 0, vec![]),
                Err(_) => return None,
                Ok(m) if m.file_type().is_symlink() => ("link", m.permissions().mode(), std::fs::read_link(&p).ok()?.into_os_string().into_encoded_bytes()),
                Ok(m) if m.is_file() => ("file", m.permissions().mode(), std::fs::read(&p).ok()?),
                Ok(_) => return None,
            };
            d.update(format!("\0{side}\0{f}\0{kind} {mode:o} {}\0", body.len()).as_bytes()); d.update(&body);
        }
    }
    Some(d.digest().to_string())
}
/// A done task's worker, before its space is closed.
/// A task's worker as the task knows it, its work as it stands: the branch, the worktree's own HEAD (detached or not)
/// and what is changed in it. None: its worktree cannot be read.
pub fn who_of(t: &Task) -> Option<Who> {
    let branch = if t.b("branch") { git_out(&folder_of(t.s("id")), &["rev-parse", "--verify", &format!("refs/heads/{}", t.s("branch"))]).unwrap_or_default() } else { String::new() };
    let wt = std::path::Path::new(t.s("worktree"));
    let (Ok(head), Some(changed)) = (git_out(wt, &["rev-parse", "HEAD"]), changes_of(wt)) else { return None };
    Some(Who { work: format!("{head} {changed}"), api: h(t), pane: t.at("link").t("pane"), terminal: t.at("link").t("terminal"), session: t.t("session"), transcript: t.t("transcript"), agent: t.t("agent"), cwd: cwd_of(t), tip: branch, events: t.i("eventSeq"), wait_ms: wait_ms(Some(t)), own_turn: crate::actions::close::closing(t) })
}
/// `step`'s `save` for a task's own record (`closeout`): the line before the first hold (`was`) stays.
pub fn save_to(id: &str, patch: Value, whole: bool) -> bool { save_if(id, patch, whole, &|_| true) }
/// `save_to`, only while `ok` holds for the task as it is now (a park's driver still owns it): false, nothing written.
pub fn save_if(id: &str, patch: Value, whole: bool, ok: &dyn Fn(&Obj) -> bool) -> bool {
    let wrote = std::cell::Cell::new(false);
    update_wait(id, 10000, |c| {
        if !ok(c) { return Ok(Change::Keep); }
        wrote.set(true);
        let was = c.at("closeout").at("was").clone();
        let park = c.at("closeout").at("park").clone(); // a park's record stays one
        if whole { c.put("closeout", patch.clone()); if was.is_string() { c.obj_mut("closeout").put("was", was.clone()); } if park == json!(true) { c.obj_mut("closeout").put("park", true); } } else { for (k, v) in patch.as_object().cloned().unwrap_or_default() { c.obj_mut("closeout").insert(k, v); } }
        Ok(Change::Write)
    }).is_ok() && wrote.get()
}
pub fn gate(t: &Task) -> Gate {
    let asked = crate::actions::close::closing(t); // a close you asked for: whatever the setting says
    if !(on(Some(t)) || asked) || !t.at("link").b("pane") { return Gate::Go; }
    let id = t.s("id");
    // With no agent in its pane before anything went in, or its pane gone before anything went in or after its agent was
    // proved gone, there is no one to close out: the clean-up looks at its space.
    let phase = t.at("closeout").s("phase");
    if asked && phase.is_empty() && matches!(h(t).agent_get(t.at("link").s("pane")), Ok(None)) { return Gate::Go; }
    if asked && (phase.is_empty() || phase == "agent_exited") && pane_gone(&h(t), t.at("link").s("pane")) == Some(true) { return Gate::Go; }
    // A park that never got as far as its agent's exit proves nothing for this closeout: it starts anew (park.rs).
    let t = &if super::park::unfinished(t) { super::park::drop_record(id); crate::store::tasks::get(id).unwrap_or_else(|| t.clone()) } else { t.clone() };
    let Some(w) = who_of(t) else { return held("its worktree cannot be read, so whether its work moved cannot be told; archive the task to close its space") };
    let g = step(&w, t.at("closeout"), &|p, whole| save_to(id, p, whole));
    // in its chat, as the board's own words
    if matches!(g, Gate::Wait(_)) && t.at("closeout").s("phase").is_empty() && crate::store::tasks::get(id).map(|c| c.at("closeout").s("phase") == "checkpointing").unwrap_or(false) { crate::store::said_by::note_board(id, &prompt(t.s("agent"))); }
    if let Gate::Held(why) = g { return Gate::Held(format!("{why}; archive the task to close its space")); }
    g
}
/// A closeout not through yet: the task's line says so (what it said before is kept in `closeout.was`), and a held one
/// leaves the space as it is, out of the housekeeping pass's retries (`tidy` cleared), with the reason in `kept`.
pub fn hold(id: &str, same: &dyn Fn(&Task) -> bool, g: &Gate) {
    let (Gate::Wait(line) | Gate::Held(line)) = g else { return };
    let _ = update_wait(id, 10000, |c| {
        if !same(c) { return Ok(Change::Keep); }
        let was = if c.at("closeout").has("was") { c.at("closeout").t("was") } else { c.t("msg") };
        c.obj_mut("closeout").put("was", was.clone());
        c.put("msg", format!("{}{}{line}.", was, if was.is_empty() { "" } else if was.ends_with('.') { " " } else { ". " }));
        if matches!(g, Gate::Held(_)) { c.put("tidy", Value::Null); c.put("kept", json!([line])); }
        // A close you asked for is over once held: nothing archives it; asked again, it starts from its record.
        if matches!(g, Gate::Held(_)) && c.b("closeNow") { c.del("closeNow"); c.del("archiveAfterTidy"); }
        Ok(Change::Write)
    });
}
/// Through: the task's line is what it was before the closeout, for the clean-up to add to.
pub fn through(id: &str) -> Option<Task> {
    update_wait(id, 10000, |c| { if !c.at("closeout").has("was") { return Ok(Change::Keep); } let was = c.at("closeout").t("was"); c.put("msg", was); c.obj_mut("closeout").remove("was"); Ok(Change::Write) }).ok()
}
