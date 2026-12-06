//! `limit.total` passed while the task's agent works (the limits' pass counts every 15 seconds): the agent is stopped
//! at once, by ending its own processes (those read while its pane is its terminal, limits/fresh.rs), not by a key a
//! terminal may not take, and only while herdr shows the task's agent there. Only once every one of them has ended is
//! the task marked stopped at its total, under "needs you"; until then nothing is marked, and the next pass reads them
//! again and tries again. A reviewer is stopped at the end of its review.
use super::fresh::owned_pids;
use super::reached::{stopped_here, which};
use super::run::total_of;
use super::spent::count;
use crate::flow;
use crate::json::*;
use crate::runner::{claim, release};
use crate::store::marks::pending_events;
use crate::store::tasks::{get, Task};

/// The runner the limits' pass starts (`total`).
pub fn total_job(id: &str) {
    let Ok(Some(t)) = claim(id, "total", |_| {}) else { return };
    // Its turn ended already: the finish line counts it and stops it there. Not ended yet: the next pass tries again.
    if t.s("stage") == "working" && pending_events(&t).is_empty() && which(&t).is_some_and(|w| w.0 == "total") && ended(&t) {
        let t = count(id, "agent", 10000).or_else(|| get(id)).unwrap_or(t);
        let total = crate::store::settings::lookup::setting_text("limit.total", Some(&t));
        stopped_here(id, "total", &total, total_of(&t));
    }
    release(id, false);
}
/// End the task's own agent: the processes in its pane's foreground, read now while the pane is its terminal and herdr
/// shows the task's agent there. True once every one of them has ended. False when herdr shows no agent there (what
/// runs then may be anything: nothing is ended, and an agent that exited is stopped by the finish line), when the pane
/// is not its own, when herdr cannot say, or when one of them is still alive. Nothing read on an earlier pass is ended:
/// a process number may have gone to another program since.
fn ended(t: &Task) -> bool {
    let api = flow::task::h(t);
    let pane = t.at("link").t("pane");
    let Ok(Some(a)) = api.agent_get(&pane) else { return false };
    let Some((_, pids)) = owned_pids(t, &api, &pane, Some(&a)) else { return false };
    !pids.is_empty() && api.pids_quit(&pane, &pids, crate::finish::shared::ms("HERDR_PROJECTS_QUIT_MS", 6000))
}
