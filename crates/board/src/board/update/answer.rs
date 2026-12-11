//! A reply on a row a seat tracks (actions/track.rs): the human's answer to the question it asks, kept on the row for
//! its seat. Never a message to a coordinator, never one to the seat, never an agent started; and never an answer to a
//! question other than the one the box was opened on (the seat may ask anew while you type: your words come back).
use super::Effect;
use crate::board::job::Job;
use crate::board::state::State;
use crate::json::*;

/// The question a row asks now, as an answer is held to it: `none` when it asks none (a question asked after words
/// were begun refuses them as well).
pub fn asked(r: &Obj) -> String { let q = r.at("tracking").at("question"); if q.is_object() { crate::actions::track::input::fingerprint(q) } else { "none".into() } }
/// After every event: while the box holds no words for the row you talk to (or it is another row now), the question
/// an answer is held to is the one that row shows; once words are begun, it holds still.
pub fn follow(s: &mut State) {
    if !s.reply || (s.reply_asked_for == s.reply_id && !s.value().trim().is_empty()) { return; }
    s.reply_asked = s.items.iter().find(|r| r.s("id") == s.reply_id).map(|r| asked(r)).unwrap_or_else(|| "none".into());
    s.reply_asked_for = s.reply_id.clone();
}
/// What words put away for `to` were held to, to come back with them.
pub fn held(s: &State, to: &str) -> String { if s.reply_asked_for == to { s.reply_asked.clone() } else { String::new() } }
/// Words brought back: the question they were typed for comes back with them.
pub fn restore(s: &mut State, d: &crate::board::state::Away) { if !d.asked.is_empty() { s.reply_asked = d.asked.clone(); s.reply_asked_for = d.to.clone(); } }
/// An answer refused: what the row asks now is what the words, back in the box, are held to.
pub fn refused(s: &mut State, id: &str, now: String) { if s.reply_id == id { s.reply_asked = now; s.reply_asked_for = id.to_string(); } }
/// Enter in the box on a row a seat tracks: its answer, as a job of its own. False: no such row, the usual way goes on.
pub fn send(s: &mut State, r: &Obj, words: &str, fx: &mut Vec<Effect>) -> bool {
    if !crate::shown::tracking::tracked(r) { return false; }
    // Another machine's row: its own board keeps the answer, through that machine's `tell`.
    if r.b("host") {
        let m = s.remotes.get(r.s("host")).map(|m| m.machine.clone()).unwrap_or_default();
        fx.push(Effect::Run(Job::Far { machine: m, host: r.t("host"), action: "tell".into(), req: json!({ "id": r.t("rid"), "text": words, "asked": held(s, r.s("id")) }), quiet: false }));
        return true;
    }
    let asked = if s.reply_asked_for == r.s("id") { s.reply_asked.clone() } else { asked(r) };
    fx.push(Effect::Run(Job::Answer { id: r.t("id"), text: words.to_string(), asked }));
    true
}
