# What a finished task leaves for you

**A task can be done and still leave something for you**: an OK to install what merged, a switch to turn on in
production, a follow-up you are to start yourself. Its agent writes those under a heading of its closing note, headed
exactly `Waiting for the human`, one per line, or `none`.

When the task reaches done (merged by the board, merged on GitHub, marked done, done at a limit), the board reads that
section and keeps its lines on the task (`leftForHuman` in its `task.json`). While it has any:

- the task stays done: its work is merged and tasks queued after it start as usual;
- its clean-up waits for you: its space stays open, its agent at rest in it, so herdr's sidebar keeps its entry, which
  says it needs you. Archiving it runs the clean-up first (its worktree, branch and space go as for any done task). With
  `workspace.closeout` on, that clean-up first has its agent save its record: archiving then answers that it closes out
  first, closes nothing while the closeout waits for the agent, and the task is archived by itself once the closeout is
  through and its space closed. A closeout not proved in time is held, as any (its line says why), and closes nothing by
  itself: archiving it then is yours, and closes its space. Taken up again before then, the archive you asked for goes with
  that round: what a later round leaves you waits for you anew;
- its row waits for you, in the board's **needs you** section (the web board shows the same list), with the `!` mark
  and the line `Waiting for you: <item>; <item>`;
- `board.notify`, the voice chat's status and automations hear of it as `needs you`, as of any task that waits for you;
- the entry of the coordinator whose area it is in (the Coordinator's: every task) names it too, also where its own
  space was closed by hand: `Coordinator · idle · PRJ-1 waits for you` (`PRJ-1, PRJ-4 wait for you`, `5 done tasks
  wait for you`);
- a voice call reads it out once, also when the same task asked a question earlier in the call;
- archiving every done task at once (`archive --done`) leaves it, counted as waiting;
- a coordinator on autopilot may not archive it.

**Archive it once you have seen to what it leaves you.** That is how you say so: its row then goes, as any archived
task's does. What was kept stays on the task: restoring it (or undoing the archive) brings the row back to needs you.

Where the board reads it: what the task said last decides.

- Its newest note decides, by the file's time (to the nanosecond; at the very same time, the one that lists more):
  `closing.md` in the task's folder (the copy of its last closing note the finish line kept) or `closing-note.md` (the
  note its agent wrote). With the heading, its items; without it, nothing. An older note neither hides nor brings back
  anything.
- Its last words (the agent's last message, `said` in its `task.json`, with the time they came in, `saidAtNs`) decide
  instead when they have the heading and came in after that note (or at the same nanosecond). The end of a turn
  counts as when they came in, also when the board kept the same words while the agent was still at work: the note
  copied at that end never outdates them. Last words without the heading change nothing.

- The heading may be written as `## Waiting for the human`, `## Waiting for the human ##`, `**Waiting for the human**`
  or `Waiting for the human:`. The
  section ends at the next heading, or at a paragraph past a blank line after its items (`Also noticed:`, `**Notes**`):
  a blank line between two items of its list ends nothing. An indented line under an item (a wrapped line, or a
  paragraph of its own after a blank line), and any line at the margin straight under a list item's text, bold or ending
  in a colon (Markdown's lazy continuation), belong to that item and are shown with it: only a `#` heading interrupts
  that. So leave a blank line, or use a `#` heading, before what follows the section. A line such as `Also noticed:`
  before its items only leads in to them.
- `none`, `None.`, `**None**`, `n/a`, `nothing`, `なし`, `特になし`, alone on their line, or no lines at all: nothing is left, the
  task is done as ever. `None, but …` is an item.
- What is in a fenced block (```` ``` ```` or `~~~`, three or more) is an example, never the section: a template quoted
  after the real section neither hides it nor adds its own items. As Markdown reads it, only a fence of the same mark,
  at least as long, closes one: a shorter fence or the other mark inside is part of the example.
- A note with no such heading leaves nothing: tasks from before the rule are done as they were.
- Anything else under the heading is an item. When in doubt the board shows it rather than bury it.
- The section is read once, when the task reaches done. A task that leaves done (talked to again, sent back) drops what
  was kept, and it is read anew the next time it is done.
