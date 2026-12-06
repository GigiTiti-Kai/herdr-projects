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

Where the board reads it: its closing note, `closing.md` in the task's folder, decides.

- `closing.md` is the copy of the task's closing note the finish line keeps, written anew at the end of each turn that
  left a fresh note. Whenever it is there it alone decides, with or without the heading: neither a note its agent
  wrote since (`closing-note.md`) nor its last message overrides it, to hide a decision or to add one.
- With no `closing.md` (a task marked done before any turn of it ended), the note its agent wrote decides; with
  neither, its last message.

- The section is read as Markdown reads it (CommonMark, by the `pulldown-cmark` library), never line by line: what a
  Markdown viewer shows as a list item, a paragraph, a heading or code is that here too.
- The heading may be written as `## Waiting for the human` (any level, `## … ##` too, or underlined with `---`), or as
  a line of its own in bold or plain words (`**Waiting for the human**`, `Waiting for the human:`).
- Under a `#` heading the section ends at the next heading of its level or higher; a deeper one (`###` under `##`) is
  part of it. Under a heading in bold or plain words, it ends at any heading, or at a paragraph after its items.
- Each list item is one decision, its own words joined (its paragraphs, a heading inside it, lines that continue it),
  without those of a list nested in it, which are items of their own. Each line of a paragraph in the section is one
  decision too, in bold or not: shown rather than buried. So end the section with a heading (`## Also noticed`)
  before anything that is no decision.
- Code (fenced or indented, in a list item too), horizontal rules, HTML and quotes (`> …`) are never decisions. A
  list item that is only a code example is none. A quoted note (an old closing note quoted under `## Also noticed`) is
  never the section either: its heading, its items and its `none` count for nothing.
- A line that ends in a colon on its own (`The following need your OK:`) leads in to what follows: never an item.
- `none`, `None.`, `**None**`, `n/a`, `nothing`, `なし`, `特になし` at the start of an item or line: nothing is left (what it
  explains after it changes nothing), and a section with no lines at all leaves nothing. So does a none with its why in
  brackets after it: `none（記録は decisions/x.md に残した）`, `None (recorded in the PR).` `None, but …` is an item, and so
  is a bracket with a but or an ask anywhere in it (`なし（記録済み。ただし本番は要承認）`, `none (restart the board)`,
  `none (unless prod needs a restart)`), a second bracket, or words after the bracket. A bare `要` or `need` asks nothing
  (`なし（対応不要）`, `none (no need to act)`). Only those words are read: an ask in other words inside the bracket
  (`なし（本番は承認が必要）`, `none (prod needs approval)`) leaves nothing, so write a decision as an item of its own.
- A note with no such heading leaves nothing: tasks from before the rule are done as they were.
- Anything else under the heading is an item. When in doubt the board shows it rather than bury it.
- The section is read once, when the task reaches done. A task that leaves done (talked to again, sent back) drops what
  was kept, and it is read anew the next time it is done.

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
