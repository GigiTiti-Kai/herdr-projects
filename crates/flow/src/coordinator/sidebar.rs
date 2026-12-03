//! A coordinator in herdr's sidebar: named as the board names it (`Coordinator`, `vm-str coordinator`), standing as the
//! line above the board's box says, with its last message under it. herdr names its pane after the agent's inner name
//! (`sw-coordinator`) and reads a finished turn as `done`: the board says its name and `idle`. Written by whoever
//! ticks, and only when a word changed.
use super::co::Co;
use super::look::look;
use super::state::get;
use crate::flow::sidebar::tell_pane;
use crate::flow::sidebar_entry::{named_coordinator_entry, with_more};
use crate::herdr::cli::socket_exists;
use crate::status_words::coordinator_stands;
use crate::store::marks::due;
use crate::json::*;

pub fn tell_sidebar(co: impl Into<Co>) {
    let co = co.into();
    let Some(c) = get(&co) else { return };
    if !c.b("pane") || !socket_exists(&co.socket) || !due(&co.mark("coordinator-sidebar"), 2000) { return; }
    let v = look(&co);
    if !v.pane.is_empty() && v.status.is_some() {
        let said = if v.error.is_empty() { v.said.clone() } else { v.error.clone() };
        let e = with_more(named_coordinator_entry(&co.name(), &coordinator_stands(&v.state, &v.error), v.queue, &said), &left_line(&co));
        tell_pane(&co.socket, &v.pane, &e, &v.agent);
    }
}
/// The done tasks of its area whose closing notes leave you something (store/left_for_human.rs): their own panes went
/// with their clean-up, so the coordinator's entry, which stays, names them. "" when there are none.
pub fn left_line(co: &Co) -> String {
    let keys = crate::store::keys::repo_keys();
    let ids: Vec<String> = crate::store::tasks::list(Default::default()).iter()
        .filter(|t| t.s("stage") == "done" && t.b(crate::store::left_for_human::FIELD) && !t.b("archivedAt") && crate::autopilot::care::in_area(co, t))
        .map(|t| crate::store::keys::say_id(t.s("id"), &keys)).collect();
    match ids.len() { 0 => String::new(), 1 => format!("{} waits for you", ids[0]), 2..=3 => format!("{} wait for you", ids.join(", ")), n => format!("{n} done tasks wait for you") }
}
