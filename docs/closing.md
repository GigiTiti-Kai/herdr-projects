# Closing a task

**`Ctrl+A` on a done task whose own pane is still open closes it properly**, in this order:

1. its agent gets the [record-only closeout](closeout.md): `/session-close` (`$session-close` for Codex) that ships,
   pushes, merges and deletes nothing, and saves its record in Agent Memory. Then the agent is told to `/exit`;
2. its worktree goes, once its work is merged and nothing in it is unsaved, and so does its branch, as the board's own
   clean-up removes them: never a commit that landed nowhere (a branch that moved past what was merged is kept);
3. its space closes;
4. it is archived.

From the shell: `herdr-projects close <id>`. Rows under [ready to close](ready-to-close.md) are what it is for.

```
 ▾ ready to close
▌  ✓ APP-24 [自動] Rename the log folder                                          3m ago
```

It is done whatever `workspace.closeout` and `workspace.cleanup` say: you asked for this task. It does not wait the
ten quiet minutes the board's own clean-up waits after a turn of the agent. The housekeeping pass carries it on, about
every half minute, board open or closed. Until it is archived the task stays under **ready to close**, whatever its agent
does meanwhile, and its line says what it waits for (`Closeout not through yet: …`).

## What is never lost

- **Unsaved or unmerged work stays.** A worktree with changes, or with commits that landed nowhere, stays on disk with
  its branch, and its line says why (`Kept: …/work-24-x (uncommitted changes)`). The task is archived all the same:
  archiving keeps everything, and restoring it brings the row back.
- **What cannot be proved closes nothing.** Each step of the closeout is proved apart, as for the board's own closeout:
  its save accepted, its own `safe to Exit`, its process ended, its shell at its prompt. When one cannot be proved the
  task says so (`closeout 未確認: …`), nothing more is typed, it is not archived, and the close is over (below). An
  error from herdr while it typed proves nothing either way: whether it went in is not known, and it is never typed
  again.
- **An agent that closed itself out already** (its own `session-close` in its last turn) saves nothing new when asked
  again. A save Agent Memory accepted during that last turn counts, so it is not held for want of a new one.
- **No agent in its pane** (it exited by itself): nothing is typed, and the clean-up goes on. A command still running at
  its shell keeps the space, as it keeps it for the board's own clean-up.

## Archiving it at once instead

`Ctrl+A` again on a task that is closing asks first: `Archive APP-24 "Rename the log folder" now, without waiting for
its closeout?` `y` archives it at once, as `Ctrl+A` always did: its space closes with whatever runs in it, and its
worktree stays. From the shell: `herdr-projects archive <id> --now`.

On a close that was held, `Ctrl+A` asks `APP-24 "Rename the log folder" was not closed. Archive it now?`: `y` archives
it at once, `n` closes it again from where it stood (nothing typed twice, and no new wait: what it waited for before is
held at once). From the shell: `herdr-projects close <id>` again, or `archive <id>`.

On any other task `Ctrl+A` archives at once, as before: one that is not done, one with no pane of its own (or a pane
herdr does not show open), one whose agent herdr cannot place (a dialog, status unknown), another machine's task, and in
the archive it restores. `herdr-projects archive <id>`, `archive --done` and archiving a whole
project archive at once too, and never type into an agent.

## Claude Code and Codex

The closeout types only into an input box it can tell is empty, read from the agent's screen with its colours:

- Claude Code's box: a bare `❯` between two rules of `─`;
- Codex's box: a `›` with its placeholder drawn faint (`Ask Codex to do anything`), on the box's own background.

Words of yours left unsent in either, or a box of another shape, hold it (`words wait unsent in its input box`).
Codex puts the skill it was asked for into its conversation as a message of its own; the board still reads its reply as
the closeout's. Both were checked against real screens and conversations of each program, not against a live closeout
of a Codex agent.
