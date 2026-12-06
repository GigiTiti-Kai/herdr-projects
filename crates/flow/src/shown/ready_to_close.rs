//! The ready to close section: a done task that leaves you nothing whose own pane is still open, its agent at rest in it
//! or gone from it. Nothing of it is left to do: exit its agent or archive the task whenever you like
//! (docs/ready-to-close.md). It stands under its own heading in the list and says so in herdr's sidebar; its group stays
//! `done` everywhere else.
use crate::json::*;

/// The heading it stands under, and the word herdr's sidebar says it with.
pub const READY_TO_CLOSE: &str = crate::status_words::words::CLOSE;

/// Done with nothing left for you (a done task that leaves you something waits for you: its state is `blocked`), not
/// archived, and its own pane open with no turn under way in it, as herdr was last read for the row (flow/live.rs:
/// `live_of`). A pane gone, another's, a session down or away, or no reading of its agent at all (a pane alone, as
/// what was saved is told to the sidebar at once): done, as ever.
pub fn ready_to_close(r: &Obj) -> bool {
    let live = r.at("live");
    let at_rest = match live.get("status") { Some(Value::Null) => true, Some(s) => ["idle", "done"].contains(&s.as_str().unwrap_or("")), None => false };
    !r.b("archivedAt") && r.s("stage") == "done" && r.s("state") == "done" && live.b("pane") && at_rest
}
