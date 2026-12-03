# What a finished task leaves for you

**A task can be done and still leave something for you**: an OK to install what merged, a switch to turn on in
production, a follow-up you are to start yourself. Its agent writes those under a heading of its closing note, headed
exactly `Waiting for the human`, one per line, or `none`.

When the task reaches done (merged by the board, merged on GitHub, marked done, done at a limit), the board reads that
section and keeps its lines on the task (`leftForHuman` in its `task.json`). While it has any:

- the task stays done: its work is merged, cleaned up, and tasks queued after it start as usual;
- its row waits for you, in the board's **needs you** section (the web board shows the same list), with the `!` mark
  and the line `Waiting for you: <item>; <item>`;
- archiving every done task at once (`archive --done`) leaves it, counted as waiting;
- a coordinator on autopilot may not archive it.

**Archive it once you have seen to what it leaves you.** That is how you say so: its row then goes, as any archived
task's does. What was kept stays on the task: restoring it (or undoing the archive) brings the row back to needs you.

Where the board reads it, the first that has the heading: the closing note its agent wrote (`closing-note.md` in the
task's folder), the copy the finish line kept (`closing.md`), and the agent's last words.

- The heading may be written as `## Waiting for the human`, `**Waiting for the human**` or `Waiting for the human:`. The
  section ends at the next heading, at a line such as `Also noticed:` after its items, or at the first blank line
  after them. Such a line before its items only leads in to them.
- `none`, `None.`, `n/a`, `nothing`, `なし`, `特になし`, alone on their line, or no lines at all: nothing is left, the
  task is done as ever. `None, but …` is an item.
- A note with no such heading leaves nothing: tasks from before the rule are done as they were.
- Anything else under the heading is an item. When in doubt the board shows it rather than bury it.
- The section is read once, when the task reaches done. A task that leaves done (talked to again, sent back) drops what
  was kept, and it is read anew the next time it is done.
