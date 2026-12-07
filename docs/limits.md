# Limits: time and tokens

**Three settings put a cap on what a task may cost.** When a task reaches one, its agent is stopped, its work is kept,
and it waits for you. Nothing is merged. All three are `none` until you set them, so a board that sets none works as
before. A fourth, `limit.handovers`, lets the board start the agent afresh near `limit.tokens` before it stops
([a fresh session near the limit](#a-fresh-session-near-the-limit)).

| Setting | Values | Means |
|---|---|---|
| `limit.time` | a time (`2h`, `45m`, `90s`) or `none` | the longest one run of an agent may take |
| `limit.tokens` | a count (`2m`, `500k`, `1.5m`) or `none` | the most tokens a task may use, in all (since its last fresh session, when it had one) |
| `limit.handovers` | a count, `2` by default; `0` for never | how many times the agent is started afresh near `limit.tokens` |
| `limit.total` | a count (`10m`, `15m`) or `none` | the most tokens a task may use, every fresh session together |

```
herdr-projects set limit.time 2h                      # for every task of yours
herdr-projects set limit.tokens 2m --repo my-app      # for one repo
herdr-projects set limit.time 45m --task my-app/12    # for one task, also while it is under way
herdr-projects delegate 12 --limit.time 2h --limit.tokens 5m
herdr-projects add "Tidy the docs" --limit.time 1h     # with or without --delegate
herdr-projects set limit.tokens 1m --automation "Nightly look"
herdr-projects unset limit.time --task my-app/12
```

Or tell the Coordinator: "never more than two hours on this one", "at most two million tokens a task".

They are settings like every other ([settings](settings.md)):

- looked up nearest answer first: the task, your entry for the repo, you, built in;
- listed by `show` and `show <id>` with where the value came from, and on the settings page of a task and of an
  automation;
- a refused value changes nothing and names the nearest right one (`2 hours`: "Did you mean 2h?");
- **a repo's own `.herdr-projects.json` cannot hold them**, so code an agent writes can neither set a limit nor lift one.

## What happens at a limit

- The agent is stopped: its turn is interrupted, as the stop key does. A reviewer's tab is closed.
- **Its work is kept as it is**: the worktree, the branch and the conversation stay. Nothing is committed, pushed or
  thrown away for it.
- **Nothing is merged**, and no check or review is started for it.
- The task waits for you under "needs you", with one plain line: `stopped at its 2h limit`, or `stopped at 2m tokens`.
  Herdr's sidebar says the same, `board.notify` tells you ("needs you"), and an automation that waits for `needs-you`
  fires.
- It never happens twice by itself: a stopped task is checked against no limit until somebody carries on.

Where the tokens run out decides what stops:

- **At the end of the agent's turn**: the task stops there, before the check and the review.
- **At the end of a review whose findings would go back to the agent**: the findings are kept on the task and do not go
  back by themselves.
- **At the end of a review that passed**: the task stops like any other at its limit, under "needs you", with what was
  reviewed kept. It is not put up for ordinary approval, and it does **not** merge: not by itself (`merge.by itself`),
  and not as a merge you had approved that the board was repairing.
- **At the end of a review of work with nothing to land** (a report, work outside a repo): it stops too, instead of
  ending as done. Carrying on is what ends it.
- **A turn the provider cut off**, the agent's or the reviewer's, is not retried by itself on a task at its limit.

## A fresh session near the limit

A long conversation costs more with every step: each request reads the whole conversation again. So near
`limit.tokens` the board starts the agent afresh, with an empty conversation, instead of letting it run into the limit.

- **When**: the task has used 85% of `limit.tokens` and either its agent is at work on a turn the board gave it (the
  board counts every 15 seconds while it works), or a review failed and its findings would go back to the agent. A turn
  of yours (a reply, words typed in its terminal, a message it has not taken yet, a chat with it while its work is
  reviewed) is not cut short: your words are in no note. It runs to its end, and stops there at the limit as before.
  Neither is a turn whose end was already reported.
- **What**: the agent is stopped, and the same program starts again in the same pane, worktree and branch, with a new
  conversation. Nothing is committed, pushed or thrown away.
- **The note** it is given: the task as it was given, that it is a fresh session (the first of at most 2) and why, the
  worktree and branch, its commits on the branch, the files changed and not committed, where it stood in the turn it
  was stopped in (all it wrote in that turn and its last plan or to-do list, read from its saved conversation: Claude
  Code, Codex and pi; for another program its last message; past 40,000 characters the oldest of its words are left
  out, and the note says how many and where its whole conversation is), its last message before, and the open
  findings. Nothing of its screen goes in it. The note is kept beside the task, `handover-<n>.md` in its folder.
- **Only its own agent**: the processes stopped are those read while the pane's terminal is the one its agent was seen
  in, and only while the agent's own program leads what is in front: by its name or the program it runs (`claude`),
  or a shell or script runner running a file of that name (`node …/codex`, or `bash …/codex` for a wrapper script
  that does not `exec` it). A word elsewhere on a command line does not count. A command of yours in front of an agent
  stopped with Ctrl-Z is left alone, whatever its arguments, and so is anything that runs while herdr shows no agent
  there. When the board cannot tell its agent is what runs in front, it starts no fresh session: the turn runs on and
  stops at the limit as before. When another terminal has the pane's id, nothing is stopped and nothing happens.
  Every one of them must have ended before anything new starts; one that does not end fails the task (`Could not stop the agent for a fresh
  session`). The start looks again before each step that types or starts something in the pane, and the note goes only
  to an agent herdr shows in that same terminal: when the pane has become another terminal's meanwhile, nothing is
  typed there and the task fails with its old conversation back.
- **What is left**: herdr addresses a pane only by its id (no request takes a terminal). The herdr this board is used
  with does not give a closed pane's id to another pane: pane numbers in a workspace only go up, and are kept across a
  restart. Two ways remain for an id to name another terminal: herdr restarted and restored the pane with a new
  terminal, or, after a restart, a new workspace took the number of one closed before it (workspace numbers are not
  kept across a restart). The board's look at the terminal catches both, except in the time of one call to herdr
  between that look and the step. Every other start in the same pane (a retry, a fallback agent) has the same gap.
  Closing it needs herdr to refuse a step when the pane's terminal is not the one named.
- **Past `limit.total`**: the stopped agent's conversation is read to its end before the fresh session starts. When
  what it wrote last took the task past `limit.total`, no fresh session is started: the task stops at its total and
  waits for you.
- **The count**: `limit.tokens` counts again from zero for the new session; the tokens of the session that was stopped
  all count, also what it wrote in its last seconds. `limit.total` never counts again: it counts every session
  together, and unlike `limit.tokens` it is a hard cap. It is counted every 15 seconds while the agent works, and past
  it the agent is stopped at once, mid-turn, its work kept: by ending its own processes (those read while its pane is
  its terminal and herdr shows its agent there), not by a key its terminal may miss. The task is marked stopped only
  once every one of them has ended; until then the next pass tries again. While herdr shows no agent there, nothing is
  ended (what runs may be anything) and an agent that exited is stopped at the finish line. A reviewer is stopped at
  the end of its review.
- **How many**: at most `limit.handovers` (2 by default) since you last carried on after a limit. Then near the limit
  nothing more happens: at the limit the task stops and waits for you under "needs you", as below, with the count in
  its line (`stopped at 5m tokens after 2 fresh sessions`). Your word (a reply, "continue", "take it as it is") gives
  it its fresh sessions once more; the agent seen at work again alone does not. `limit.handovers 0` turns them off.
- **If the fresh session cannot be started** after the agent was stopped, the task fails and says so (`Could not start a
  fresh session`), with its old conversation back: retry starts the agent in it again.
- **What it may cost**: at most `limit.handovers` + 1 times `limit.tokens`, plus what one turn passes it by, unless
  `limit.total` is lower. Set `limit.total` when you want one number for the whole task. A board that set
  `limit.tokens` as its cap per task before fresh sessions existed may now spend up to three times that: set
  `limit.handovers 0` or a `limit.total` to keep the old cap. The tokens of a request cut off by the stop are billed by
  the provider but never written down, so they are not counted.
- **Not for**: a task done several times at once, a planner, a chat, a parked task, or a program whose tokens cannot
  be counted. Those stop at their limit as before. Nor for the reviewer: a review is one conversation of its own.
- **What is lost**: what the stopped agent had in mind and had not written down. Its changes stay in the worktree.

**A fresh session is not a way to give an agent a bigger task.** Split a big task into small ones from the start, as
before: each small task has its own review, and its agent knows all of it. A fresh session knows only its note and what
is in the worktree, reads the code again, and pays for that. It is a safety net for a task that turned out bigger than
it looked, not a plan.

## Carrying on

| You want | Do |
|---|---|
| it to continue | `Ctrl+R` on the task, or `herdr-projects retry <id>`, or reply to its agent with your own words |
| to give it more | set a higher limit (or `none`): `herdr-projects set limit.time 4h --task <id>` |
| to take the work as it is | `Ctrl+L`, or `herdr-projects finish <id>` |

- **Continue** is your word, so the task has its limit once more. The stopped agent is told to carry on where it left
  off; its run starts at zero, and the tokens count on from where they stood. A review that was stopped is done again. A
  review whose findings were kept goes to the agent. Work that was finished and reviewed is put up for your approval as
  it stood (and merges by itself where `merge.by` says so).
- **A higher limit** carries on by itself within a couple of seconds, with nobody asked. The count goes on: a run stopped
  at 2h and given 4h has two hours left; a task stopped at 2m tokens and given 3m has one million left. (This is the one
  change of `limit.time` that the stopped run itself takes up.)
- **As it is** sends the stopped agent's work through the check and review like any finished turn. From there it is an
  ordinary task: `merge.by` decides how it lands.

Stopping the task yourself (`Ctrl+X`, `herdr-projects stop <id>`) takes the limit's mark off: it is then simply stopped.

## What the board shows

- **The task panel**, while an agent runs on a task with a limit, under Status: `Time 1h12m of 2h, this run` and
  `Tokens 1.2m of 2m`. From four fifths of a limit on, they turn amber. Under Settings: `Limits 2h a run · 2m tokens`.
  Under Session, full screen: `Used so far`, the tokens counted for the task (once a limit was set for it).
- **The row** says it from four fifths on, before what the agent is doing: `1h40m of its 2h · Running the tests`.
- **A stopped task** has a part of its own, "Stopped at a limit": what stopped it, what it had used, and the three ways
  on.
- **A fresh session** says so on the row while the new one starts: `a fresh session of claude took over: near its 5m
  token limit, with 4.3m used`. The task panel lists it under "Took over".
- **`details <id>`** has a `limits` entry: each limit, what has been used against it (`total` too), the fresh sessions
  made and the most there may be (`freshSessions: { made, most }`), and the stop if there was one. Each fresh session
  is in its `handovers` too, with `kind: "session"`, why, the tokens it was started at, the limit, and its note.
  **`show <id>`** lists both settings with where each value came from.

The web Board shows the same panel and rows, with "Send back" and "Yes" as buttons for continue and as it is. Its
**Settings** button on a task opens that task's settings page: every work setting, the two limits among them, with its
plain label, its value, where that comes from, what it may be and what it means. A row is changed there
([the board in the web UI](web-ui.md)).

## What is measured

### A run

One stretch of an agent's work: from the moment it is set going (by you, or by the board with a failed check's output or
a review's findings) until that turn ends. For the reviewer, a run is one review.

The clock is the board's own, looked at every couple of seconds by whoever keeps the board up to date (the keeper, or an
open board), so it works with the board closed. An agent that shows a dialog and waits for your answer is not stopped
for waiting.

### Tokens

Counted for the whole task: its agent, every review, every round, and any new chat its agent started. The board reads
them from each program's own saved conversation: everything the model read and wrote, every request added up, as the
provider counts it.

**What a request reads again from the provider's cache counts too.** A request reads the whole conversation so far, so
the number grows fast: fifty steps at 100k of context are five million tokens, and a review is easily half a million.
Choose the count with that in mind (`show <id>` and the task panel say what a task has used).

| Program | Counted |
|---|---|
| Claude Code | input, cache-write, cache-read and output tokens |
| Codex | its running total of input and output |
| pi | input, cache-read, cache-write and output |

- **The count is made at the end of each turn**, the agent's and the reviewer's. So one turn can pass the limit: a task
  with `limit.tokens 5m` whose agent uses 6m in its first turn is stopped at 6m, not 5m. A long turn is what
  `limit.time` is for.
- **While no limit is set for a task, the board reads no conversation at all**: it only writes down which ones the task
  had. The moment a limit is set, all of them are read, so a limit set late still counts the whole task, every review
  that ended before included.
- **A program whose tokens the board cannot count** adds nothing, and `show <id>` says for it that `limit.tokens` does
  nothing (`does nothing for <program>: its tokens cannot be counted`). The three programs whose conversation the board
  reads (Claude Code, Codex, pi) can all be counted; Herdr's other programs cannot ([agents](agents.md)).

### When each is read

- `limit.time` is read when a run starts, and holds for that run. Set or changed during a run, it counts from the next
  run (the next time the agent is set going, or the next review).
- `limit.tokens` is read at the end of each turn, when the count is made.
- (The run's limit is kept on the task by the first look at the run, or by the change itself, which keeps the old value
  for every run under way before it saves the new one: also in a run's first seconds.)

## Beside the other settings

- **[Several attempts](attempts.md)**: a task done several times at once is one task to its limits. Each attempt reads
  its task's limits. `limit.time` holds for each attempt's own runs; `limit.tokens` for all the attempts and the task
  together, whichever of them a turn ends in.
- **[A plan first](plan.md)**: tokens are counted per conversation file and added up on the task, so a planner's
  conversation is one more file. A run is whatever agent is at work in the task's current stage.
- **[The fallback agent](fallback.md)**: a stop at a limit is the board's ordinary stop with a mark on it (`limitStop`).
  A task stopped at its limit is not handed over to another agent: it waits for you. A fresh session near the limit is
  the same agent again, and is a hand-over of its own kind.

These settings come from the research of task herdr-projects/154.

## Where it is

- `crates/flow/src/limits/`: `run.rs` (the light part: a run and what counts), `spent.rs` (counting), `reached.rs` (the
  stop), `tick.rs` (the pass that looks), `shown.rs` (what is shown), `fresh.rs` (a fresh session near the limit);
- `crates/flow/src/actions/limits.rs`: continue, and as it is;
- `crates/core/src/agents/read_tokens.rs`: one counter per program;
- the token limit is checked at the end of a turn in `crates/flow/src/finish/turn_ended.rs` and
  `crates/flow/src/finish/pipeline.rs`, and before anything merges by itself in `crates/flow/src/finish/auto_merge.rs`;
- tests: `tests/limits.rs`, `tests/limits/fresh.rs`, `tests/limits_more.rs`, `tests/limits_tokens.rs`.
