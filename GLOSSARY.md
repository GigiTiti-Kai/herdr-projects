# herdr-projects

The board's words for where a task stands, so that a row never makes you guess whether something is still left for
you. How each one is decided is in `docs/`.

## Where a task stands

**Needs you**:
A task that cannot go on without you: it asks, wants your OK, failed, or is **done** and leaves you something.
_Avoid_: blocked (the state's name inside the program, not a word for you)

**Ready to approve**:
Finished work that passed its review and waits for the one yes that merges it.

**Working**:
A task an agent, its reviewer or the board itself is on right now.

**Ready to close**:
A **done** task that leaves you nothing whose agent's pane is still open, its agent at rest: exit it or archive it whenever you like.
_Avoid_: can exit, finished, waiting to exit

**Done**:
A task whose work is merged, finished with nothing to merge, or called done by you.
_Avoid_: closed, complete

**Archived**:
A task taken off the list by you, its space closed; its worktree, branch and history stay, and it can be restored.

**Closing**:
A **done** task you asked to end properly: its agent saves its record and exits, its worktree goes once its work is
merged and nothing is unsaved, its space closes, and then it is **archived**.
_Avoid_: archiving (which closes the space at once), clean-up (what the board does by itself)

## What a task leaves

**Left for you**:
The items of a done task's closing note under `Waiting for the human`: what only you can do once it is merged.
_Avoid_: decisions, follow-ups (a follow-up is a task of its own)
