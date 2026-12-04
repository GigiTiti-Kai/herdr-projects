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
  through and its space closed (or, where the clean-up keeps its checkout for changes in it, once its agent is proved
  gone since you first asked, and the closeout not held after that: the checkout stays, as archiving always leaves
  it). A closeout not proved in time is held, as any (its line says why), and closes nothing by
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
  or `Waiting for the human:`.
- Under a `#` heading, the section ends only at the next `#` heading of its level or higher, up to three spaces in. A
  deeper one (`###` under `##`) is part of it: what is under it is read as under the section's own heading. Every
  paragraph in the section is an item, past a blank line too, bold or not: shown rather than buried. So end the section
  with a `#` heading (`## Also noticed`) before anything that is no decision.
- Under a heading in bold or plain words, any `#` heading ends it, and so does a paragraph past a blank line after its
  items (`Also noticed:`, `**Notes**`).
- A line that ends in a colon on its own (`Also noticed:`, `The following need your OK:`) is never an item: it leads in
  to what follows it.
- Inside a list item is what is as far in as its text (`  ## Context` under `- Approve …`, a paragraph after a blank
  line), as Markdown reads a list, and so is a line at the margin straight under its text (a lazy continuation, bold or
  ending in a colon): it goes on that item, and the list goes on after it. Only a `#` heading at the margin interrupts a
  lazy continuation. A blank line between two items of its list ends nothing. Under a nested list (`  - [ ] …`), a
  line as far in as the outer item's text is still inside that outer item.
- A horizontal rule (`---`, `***`, `___`, `- - -`) is never an item. At the margin it separates, as a blank line
  does; inside a list item (as far in as its text, `    - - -` under `1. None.`) it is part of that item.
- `none`, `None.`, `**None**`, `n/a`, `nothing`, `なし`, `特になし`, alone on their line, or no lines at all: nothing is left, the
  task is done as ever. `None, but …` is an item.
- A list mark may be followed by a space or a tab (`2.<tab>Confirm …`). A line in bold is words like any other: a
  decision written in bold (`**Approve the staging rollout.**`) is one.
- Lines indented four spaces or more (or a tab) outside a list item, before its items or past a blank line, are a
  code block: an example, neither the heading nor its items.
- What is in a fenced block (```` ``` ```` or `~~~`, three or more) is an example, never the section: a template quoted
  after the real section neither hides it nor adds its own items. As Markdown reads it, only a fence of the same mark,
  at least as long and at most three spaces in, closes one: a shorter fence, the other mark, or a fence indented
  further inside is part of the example. A list item that is a fenced example (`- ```sh`) is no decision.
- A note with no such heading leaves nothing: tasks from before the rule are done as they were.
- Anything else under the heading is an item. When in doubt the board shows it rather than bury it.
- The section is read once, when the task reaches done. A task that leaves done (talked to again, sent back) drops what
  was kept, and it is read anew the next time it is done. Its last words of the round before decide nothing then: the next round's
  note does, until that round's turn ends with words of its own.

## What it sets off, and why

A done task that leaves you something is a task that needs you: what you set up to hear of one hears of it too. These
are on purpose, the board's own reading of "keep it visible wherever waiting items are shown"; none runs anything you
did not set up yourself, and each runs once.

- **`board.notify`.** Your bell rings, or your command runs, once, when the task reaches done with something left
  (`HERDR_PROJECTS_EVENT=needs you`, with its id and title), as for a task that asks. `none`, the default, does
  neither. Why: a decision buried in a done task is what this page is against, and the notification is how you hear
  of a waiting task when you are not looking at the board.
- **Automations on `needs you`.** One you made for that event fires once for it, as for a task that asks (its mark is
  `needs-you:done:<when>`). It does only what you wrote it to do; an automation on another event is not touched. Why:
  the same as above; an automation you wrote for "a task needs me" is meant for this one too. Write it for asks alone
  and it would have to know the stage, which it does not see.
- **A voice call.** In a call you started, and not while it is told to be quiet, the call reads it out once as it does
  any task that came to need you: `PRJ-1 needs you: <title>`, its number and title, never the decisions themselves.
  That line goes to the voice provider of the call, as every such line does. Why: the call reads out what waits for you.
- **Archiving it.** It runs the clean-up the task skipped at done, the same as every done task gets at once: its space
  closes, its worktree goes, its branch is deleted as for any merged task (an unmerged one is kept). With
  `workspace.closeout` on (off by default), the record-only closeout goes first, and nothing closes before that closeout
  is through (see above). Nothing runs that a done task without decisions would not have run already. Why: the clean-up
  waited only so that the task's entry stays in herdr's sidebar while it waits for you; your archive says it waits no
  more.
