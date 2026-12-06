//! `limit.total` passed while the task's agent works (the limits' pass counts every 15 seconds): the agent is stopped
//! at once, by ending its own processes (those read while its pane is its terminal, limits/fresh.rs), not by a key a
//! terminal may not take. Only once every one of them has ended is the task marked stopped at its total, under "needs
//! you"; until then nothing is marked, and the next pass tries again. A reviewer is stopped at the end of its review.
use super::fresh::owned_pids;
use super::reached::{stopped_here, which};
use super::run::total_of;
use super::spent::count;
use crate::flow;
use crate::json::*;
use crate::runner::{claim, release};
use crate::store::marks::pending_events;
use crate::store::tasks::{get, update_wait, Change, Task};

/// The runner the limits' pass starts (`total`).
pub fn total_job(id: &str) {
    let Ok(Some(t)) = claim(id, "total", |_| {}) else { return };
    // Its turn ended already: the finish line counts it and stops it there.
    if t.s("stage") == "working" && pending_events(&t).is_empty() && which(&t).is_some_and(|w| w.0 == "total") {
        match ended(&t) {
            Ok(()) => {
                let t = count(id, "agent", 10000).or_else(|| get(id)).unwrap_or(t);
                let total = crate::store::settings::lookup::setting_text("limit.total", Some(&t));
                let _ = update_wait(id, 10000, |t| { t.del("totalPids"); Ok(Change::Write) });
                stopped_here(id, "total", &total, total_of(&t));
            }
            // Still alive: kept, so the next pass ends them even when herdr has lost sight of the agent.
            Err(left) => { let _ = update_wait(id, 10000, |t| { t.put("totalPids", left.clone()); Ok(Change::Write) }); }
        }
    }
    release(id, false);
}
/// End the task's own agent: its processes read now while its pane is its terminal, and those an earlier pass read and
/// could not end. Ok once every one of them has ended (or none runs); else the ones to end still. A pane that is not
/// its own, or herdr that cannot say, adds nothing.
fn ended(t: &Task) -> Result<(), Vec<i64>> {
    let api = flow::task::h(t);
    let pane = t.at("link").t("pane");
    let mut pids: Vec<i64> = t.arr("totalPids").iter().filter_map(|p| p.as_i64()).collect();
    if let Ok(a) = api.agent_get(&pane) {
        if let Some((_, own)) = owned_pids(t, &api, &pane, a.as_ref()) { for p in own { if !pids.contains(&p) { pids.push(p); } } }
        else if a.is_some() && pids.is_empty() { return Err(vec![]); } // another's, or not to be told apart: nothing done
    } else if pids.is_empty() { return Err(vec![]); }
    if pids.is_empty() || api.pids_quit(&pane, &pids, crate::finish::shared::ms("HERDR_PROJECTS_QUIT_MS", 6000)) { Ok(()) } else { Err(pids) }
}
