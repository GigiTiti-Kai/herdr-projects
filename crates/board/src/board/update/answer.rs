//! A reply on a row a seat tracks (actions/track.rs): the human's answer to the question it asks, kept on the row for
//! its seat. Never a message to a coordinator, never one to the seat, never an agent started; and never an answer to a
//! question other than the one the box was opened on (the seat may ask anew while you type: your words come back).
use super::Effect;
use crate::board::job::Job;
use crate::board::state::State;
use crate::json::*;

/// The question a row asks now, as an answer is held to it: "" when it asks none.
pub fn asked(r: &Obj) -> String { let q = r.at("tracking").at("question"); if q.is_object() { crate::actions::track::input::fingerprint(q) } else { String::new() } }
/// The box opened on a row: the question it asks then, which is the one answered.
pub fn opens(s: &mut State, r: &Obj) { s.reply_asked = asked(r); }
/// Enter in the box on a row a seat tracks: its answer, as a job of its own. False: no such row, the usual way goes on.
pub fn send(s: &mut State, r: &Obj, words: &str, fx: &mut Vec<Effect>) -> bool {
    if !crate::shown::tracking::tracked(r) { return false; }
    // Another machine's row: its own board keeps the answer, through that machine's `tell`.
    if r.b("host") {
        let m = s.remotes.get(r.s("host")).map(|m| m.machine.clone()).unwrap_or_default();
        fx.push(Effect::Run(Job::Far { machine: m, host: r.t("host"), action: "tell".into(), req: json!({ "id": r.t("rid"), "text": words }), quiet: false }));
        return true;
    }
    fx.push(Effect::Run(Job::Answer { id: r.t("id"), text: words.to_string(), asked: s.reply_asked.clone() }));
    true
}
