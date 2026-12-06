# Ready to close

**A task that is done, leaves you nothing, and still has its agent's pane open stands under its own heading, `ready to
close`.** Nothing of it is left to do: its work is merged (or finished with nothing to merge), its closing note leaves
you nothing, and its agent is at rest. Close it whenever you like: `Ctrl+A` on it has its agent save its record and
exit, removes its worktree once merged with nothing unsaved, closes its space and archives it
([closing a task](closing.md)). `Ctrl+A` again while it closes archives it at once instead, as archiving did before:
its space closes with whatever runs in it (the task's line then says what still runs). Look first if you set something
going in it.

```
 ▾ working
   ◐ APP-26 [自動] Move the logs to their new place                  ███░░░░░ 40%   2h
 ▾ ready to close
   ✓ APP-24 [自動] Rename the log folder                                          3m ago
 ▾ to do
   ○ APP-31 [運用] Why is the build slow?                                          1d ago
```

It is for the row that would otherwise make you wonder whether something is still left: it is not working, it does not
need you, and its pane is still there in Herdr.

## Which task stands there

All of these at once:

- it is **done**: merged here or on GitHub, finished with nothing to merge, or called done;
- it **leaves you nothing**: its closing note's `Waiting for the human` says `none` or has no items. One that leaves you
  something waits for you under **needs you** instead ([what a finished task leaves for you](left-for-human.md));
- it is **not archived**;
- **its own pane is open** in Herdr, as the board last read it, with its agent **at rest** in it (idle or done).
  A pane whose agent has exited stays under done: what runs at its shell may be yours.

It goes back under **done** by itself when any of that stops being so:

- its pane closes: the board's own clean-up ([when a task is done](how-work-gets-done.md#when-a-task-is-done)), the agent
  exiting and its pane closed, or archiving it. A task you asked to close stays here, whatever its agent does, until it
  is archived;
- a turn starts in its pane (you typed to it): it is not to be closed while it works;
- its agent exits, or Herdr cannot say where its agent stands;
- its pane cannot be read (Herdr not running, another session): the board does not guess.

The board closes a done task's space by itself once its agent has been quiet for ten minutes, so most rows stand here
only a short while. A row stays longer where the clean-up waits: `workspace.cleanup false`, a space you use beside it
([a pane beside yours](pane-beside-yours.md)), a closeout held ([closeout](closeout.md)).

## Where it shows

- **The list**: its own heading, after `working` and `運用中` and before `to do`, in the teal of done. Its rows are never folded
  away the way done rows are (`↓ 12 done`).
- **Herdr's sidebar**: row 2 of its entry says `ready to close` ([Herdr's sidebar](sidebar.md)).
- **The task panel**: its state says `ready to close`.
- **The web board**: the same heading.

## What stays as done

It is a heading, not a new state. Everything else reads it as done:

- `list` and `list --json` say `done` (its `state` and `stage`);
- `archive --done` archives it with the other done tasks;
- the filter row has no button of its own for it: it is under **All**, and under **Done** with every other done task
  (counted there too);
- a project's band, a hand-over tag (`[委任先 APP-24・完了]`), `board.notify` and automations treat it as done: it
  rings nothing.
