//! The seat a tracking row is held by (actions/track.rs): the one that runs `track`, as herdr sees it, never as it
//! says of itself; whether two readings are the same seat; and where a row's seat is now: still there, gone, or not
//! known (herdr does not answer, or what was kept of it is not enough to tell).
use super::live::Session;
use crate::herdr::{cli::same_socket, Herdr};
use crate::json::*;

/// This machine, as a seat's record names it.
pub fn machine() -> String { crate::remote::check::hostname() }
/// The seat running this command: the agent herdr shows in the pane it runs in, by herdr's own name for its
/// conversation, with this command under that pane's shell. Err: why there is none, in words.
pub fn calling() -> Result<Obj, String> { match who() { Who::Seat(o) => Ok(o), Who::Nobody(why) | Who::Unknown(why) => Err(why) } }
/// Who runs this command: a seat herdr names; no seat (a shell outside herdr, the board's own pane, a herdr pane with
/// no agent: the human's); or not known (herdr does not answer, or what it says does not hold).
pub enum Who { Seat(Obj), Nobody(String), Unknown(String) }
pub fn who() -> Who {
    if crate::util::env_set("HERDR_PLUGIN_ID") { return Who::Nobody("it runs in the board's own pane, which is no seat".into()); }
    let Some(pane) = crate::util::env_val("HERDR_PANE_ID") else { return Who::Nobody("it does not run in a herdr pane (no HERDR_PANE_ID)".into()) };
    let socket = crate::herdr::cli::current_socket();
    let h = Herdr::new(Some(socket.clone()));
    let under = |why: String| match h.shell_pid(&pane) { None => Err(format!("herdr does not say what runs in pane {pane}")), Some(shell) if !runs_under(shell) => Err(format!("this command does not run in pane {pane}: herdr says that pane's shell is pid {shell}")), _ => Ok(why) };
    let a = match h.agent_get(&pane) { Ok(Some(a)) => a, Ok(None) => return under(format!("herdr shows no agent in pane {pane}")).map_or_else(Who::Unknown, Who::Nobody), Err(e) => return Who::Unknown(format!("herdr does not answer ({})", e.message)) };
    let session = a.at("agent_session").t("value");
    if session.is_empty() { return Who::Unknown(format!("herdr does not name the conversation of the agent in pane {pane}")); }
    if let Err(why) = under(String::new()) { return Who::Unknown(why); }
    Who::Seat(obj(json!({ "machine": machine(), "socket": socket, "agent": a.t("agent"), "name": a.t("name"), "session": session, "pane": pane, "terminal": a.t("terminal_id") })))
}
/// Who sends a `tell` to another machine, for a seat's question there (actions/talk.rs: answered_far).
pub fn far_caller(agent: bool) -> Value {
    match who() { Who::Seat(o) => json!({ "agent": agent, "seat": o }), Who::Nobody(_) => json!({ "agent": agent }), Who::Unknown(why) => json!({ "agent": agent, "unknown": why }) }
}
/// The one who answers a row's question: a seat (never the one that asked, change.rs), or Err("you"), the human; refused
/// while who runs it is not known.
pub fn answerer(id: &str) -> crate::err::Res<Result<Obj, String>> {
    match who() { Who::Seat(o) => Ok(Ok(o)), Who::Nobody(_) => Ok(Err("you".into())), Who::Unknown(why) => crate::fail!("{id}: who runs this is not known ({why}), and an answer is the human's. Nothing was done.") }
}
/// Is `pid` this process, or one it runs under.
fn runs_under(pid: i64) -> bool {
    let up = |p: i64| -> Option<i64> {
        match std::fs::read_to_string(format!("/proc/{p}/stat")) {
            Ok(s) => s.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok(),
            Err(_) => String::from_utf8(std::process::Command::new("ps").args(["-o", "ppid=", "-p", &p.to_string()]).output().ok()?.stdout).ok()?.trim().parse().ok(),
        }
    };
    let mut p = std::process::id() as i64;
    for _ in 0..64 { if p == pid { return true; } match up(p) { Some(n) if n > 0 => p = n, _ => return false } }
    false
}
/// The same seat: the same machine, herdr session, agent program and conversation. Its pane is no part of it: a seat
/// that comes back in another pane is the same seat, and another conversation in its old pane is not.
pub fn same(a: &Value, b: &Value) -> bool {
    !a.s("session").is_empty() && a.s("session") == b.s("session") && a.s("agent") == b.s("agent") && a.s("machine") == b.s("machine") && same_socket(a.s("socket"), b.s("socket"))
}
/// A seat in a person's words: `claude seat-1 (w1:p1)`.
pub fn words(s: &Value) -> String {
    let who = [s.t("agent"), s.t("name")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
    if s.b("pane") { format!("{who} ({})", s.s("pane")) } else { who }
}
/// Where a row's seat is now.
#[derive(Clone, Debug, PartialEq)]
pub enum Now { Here(Value), Gone, Unknown(String) }
/// Where `owner` is in the herdr session `socket` as read (`session`): there (its agent, in whatever pane), gone (herdr
/// answered, its conversation is in no pane, and its own pane shows no agent or another conversation), or not known,
/// and why: also when its pane's agent is there but herdr does not name its conversation. No seat kept: gone.
pub fn now_of(owner: &Value, session: &Session, socket: &str) -> Now {
    if !owner.is_object() { return Now::Gone; }
    if owner.s("machine") != machine() { return Now::Unknown(format!("its seat is on {}", owner.s("machine"))); }
    if !same_socket(owner.s("socket"), socket) { return Now::Unknown("its seat is in another herdr session".into()); }
    if owner.s("session").is_empty() { return Now::Unknown("its seat's conversation was never named".into()); }
    let Session::Up { agents, .. } = session else { return Now::Unknown("herdr does not answer".into()) };
    if let Some(a) = agents.values().find(|a| a.at("agent_session").s("value") == owner.s("session") && a.s("agent") == owner.s("agent")) { return Now::Here(a.clone()); }
    match agents.get(owner.s("pane")) {
        Some(a) if a.s("agent") == owner.s("agent") && a.at("agent_session").s("value").is_empty() => Now::Unknown(format!("herdr does not name the conversation in its pane {} now", owner.s("pane"))),
        _ => Now::Gone,
    }
}
/// Why a seat is not known, in the few words a row has room for (shown/tracking.rs), from the words above.
pub fn why_short(why: &str) -> String {
    if why == "herdr does not answer" { "herdr が応答しない".into() }
    else if why.starts_with("herdr does not name") { "元の pane の会話 ID が見えない".into() }
    else if why == "its seat is in another herdr session" { "別の herdr セッション".into() }
    else if let Some(m) = why.strip_prefix("its seat is on ") { format!("別のマシン {m}") }
    else { "会話 ID が記録されていない".into() }
}
/// The same as a row carries it (`trackingNow`): `here` with its pane now, `gone`, or `unknown` with why.
pub fn shown(n: &Now) -> Value {
    match n { Now::Here(a) => json!({ "state": "here", "pane": a.at("pane_id") }), Now::Gone => json!({ "state": "gone" }), Now::Unknown(why) => json!({ "state": "unknown", "why": why }) }
}
/// Put `trackingNow` on every row a seat tracks that is not done: where its seat is, from the one herdr reading of this
/// look. Another machine's row says it as that machine read it.
pub fn mark(rows: &mut [Obj], session: &Session, socket: &str) {
    for r in rows.iter_mut().filter(|r| r.at("tracking").is_object() && !r.b("archivedAt") && r.s("stage") != "done" && !r.b("host")) {
        let n = now_of(r.at("tracking").at("owner"), session, socket);
        r.put("trackingNow", shown(&n));
    }
}
