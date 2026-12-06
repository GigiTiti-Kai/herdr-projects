//! The ready to close section: a done task that leaves you nothing whose own pane is still open, its agent at rest in
//! it. Nothing of it is left to do: archive the task (or exit its agent) whenever you like (docs/ready-to-close.md).
//! It stands under its own heading in the list and says so in herdr's sidebar; its group stays `done` everywhere else.
use crate::json::*;

/// The heading it stands under, and the word herdr's sidebar says it with.
pub const READY_TO_CLOSE: &str = crate::status_words::words::CLOSE;

/// Done with nothing left for you (a done task that leaves you something waits for you: its state is `blocked`), not
/// archived, and its own pane open with its agent in it at rest (idle or done), as herdr was last read for the row
/// (flow/live.rs: `live_of`). A turn under way, a status herdr cannot place or does not give, its agent gone from the
/// pane (its shell may run a command of yours), a pane gone or another's, a session down or away, or no reading of
/// its agent at all (a pane alone, as what was saved is told to the sidebar at once): done, as ever.
/// One you asked to close (actions/close.rs) stays here, whatever its agent does, until it is archived: its line says
/// what it waits for.
pub fn ready_to_close(r: &Obj) -> bool {
    let live = r.at("live");
    !r.b("archivedAt") && r.s("stage") == "done" && r.s("state") == "done" && (crate::actions::close::closing(r) || (live.b("pane") && live.b("agent") && ["idle", "done"].contains(&live.s("status"))))
}
