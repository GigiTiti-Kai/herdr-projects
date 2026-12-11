# A seat's own work on the board (`track`)

**Work the human gave straight to a seat (a Claude Code, a Codex in herdr) goes on the board only when it is about to
wait or move:** the seat waits for CI, hands it to another seat, or leaves it for a later day. A talk or a fix that
ends in its seat leaves no row. The board only records where that work stands: it starts no agent for it, sends
nothing to any seat, and never acts on the seat's pane, worktree, branch, pull request or Issue.

```
 ▾ working
   ○ APP-7 領収書の表示崩れを直す                                                          12m
          今：WindowsのCI結果を確認中 · 次：担当未定 · 60%（3/5） · 済：修正をPRに反映 ·
          条件：PR #24 の対象コミットのCIが終了
```

## What its row says

- **Its name is the work's** (`title`), never a pane or "the one before".
- **Line 2, the most needed first:** what it does now (`今`), that nobody holds it when so (`次：担当未定`,
  `次：担当を確認中（…）`, `次：引き継ぎ待ち（…）`), how far (`60%（3/5）` from the finish conditions checked, or
  `全体量未確定` and what is known: no total, a total of 0, or more checked than there are is no percent), an answer
  its seat has not had yet, what was done (`済`), its seat when all is as usual, and what it waits for (`条件`). It
  wraps whole at every width, as a red message does.
- **Whose it is next**, from the one herdr reading the board makes anyway (no seat is asked anything):
  - its seat's name and pane, where herdr shows that conversation now (in any pane: a seat back after a cut is the same seat);
  - `担当未定`: herdr answered, the conversation is in no pane, and its pane shows no agent or another conversation;
  - `担当を確認中（…）`: herdr does not answer, or its pane's agent has no conversation herdr names, or the seat is in
    another herdr session or on another machine;
  - `引き継ぎ待ち（…が提示）`: its seat offered it on and still holds it until a seat claims it.
- **None of it asks the human by itself:** a CI wait, 担当未定 and a herdr that does not answer stay under `working`
  (never 運用中). Only a question the seat asks puts it under `needs you`:
  `質問：… · 推奨 B（why） · 回答後：…`, every choice with what it leads to in its panel.
- **Its panel** (`席が追う仕事`) has all of it whole, its Issue (the link key opens it), its handoffs, and its key
  and revision. It shows none of a worker's settings and no key to change them: none apply.
- **Done**, it stays under `done`, saying what was done (`済：…`); `list --query` finds it by that too.

## The command

`herdr-projects track <open|update|offer|claim|answer|done> [--json] < input.json`: one JSON object on its input (64
KiB at most, never typed at a terminal). It answers `{"id":"app/7","revision":1}` (exit 0), or says why not on stderr,
ending `Nothing was done.` (exit 1).

| op | takes (**needed**) |
|---|---|
| `open` | **op**, **repo**, key or issue (one at least), **reason**, **title**, **completed**, **current**, **resumeWhen**, progress, question, id |
| `update` | **op**, **id**, **revision**, reason, title, completed, current, resumeWhen, progress, question (null: none now) |
| `offer` | **op**, **id**, **revision**, completed, current, resumeWhen, to |
| `claim` | **op**, **id**, **revision** |
| `answer` | **op**, **id**, **revision**, **answer** (a choice's label or words) |
| `done` | **op**, **id**, **revision**, **completed**, progress |

- `op`: the caller's own id of this one operation, kept before it is sent. Sent again as it was (its answer lost), it
  answers as the first time and changes nothing; the same op with other words is refused. Every `open` is known so for
  good; another op among a row's last 16, and an older one carries an old revision, so it is refused, never done twice.
  An op is known with its kind: the same op sent as another kind is refused.
- `repo`: by its name on the board or its folder's absolute path. Never the folder it runs in: a chat seat's `~/chat`
  is no repo of the work's unless it is named.
- `reason`: `ci_wait`, `handoff`, `resume_later`. `issue`: `https://github.com/OWNER/REPO/issues/N` only (no login in
  it, no other host, port, query, `#` or pull request), kept as `https://github.com/owner/repo/issues/N`. `key`: the
  work's own id, made once before its first wait and kept in the seat's notes. `progress`:
  `{"confirmed":3,"total":5}`, whole numbers (no total: not known yet; null: none).
- `question`: `{"ask","choices":[{"label","result"}, …],"recommend","why","after"}`, 2 to 6 choices, `recommend` one
  of their labels, `after` who acts once it is answered (else its seat).
- Every other field, and a field with another name (`resume_when`), is refused before anything is written.

## One row per piece of work

- `open` takes the repo's numbering lock: a resend is found by its op; else the open row of the same Issue, or the
  same key, is the one changed (by its seat; any other seat is told to claim it); else a new row is written whole, in
  one go. Two rows that both match: neither is changed until `id` names one. A row named by `id` takes its tracking,
  never another open row's Issue or key.
- The rest take the row's lock, then hold to the `revision` the caller read: one that moved is refused with the
  revision it has now. A row done (by `track done`) or archived changes no more: work that goes on is a new `open`.
- Different work of one seat, and two works of the same name in one repo, are rows of their own.

## Who may do what

- **The seat is herdr's, never what the caller says:** the agent herdr shows in the pane the command runs in
  (`HERDR_PANE_ID`), by herdr's name for its conversation (`agent_session`), with the command under that pane's shell.
  One seat is one machine, herdr session, agent program and conversation; its pane is only where it was last.
- `update`, `offer`, `done`: the seat that holds the row. `done` only once its finish conditions are all checked (with
  a total, all of them, and never fewer than the row had): its seat ending, CI passing or a merge alone never makes it
  done.
- `claim`: the seat that holds it (back after a cut), or any seat once it is offered, or once herdr answered and its
  seat is gone. Not while its seat is there and offered nothing, and not while that is not known. Two seats that
  claim at once at the same revision: one has it. The claim's answer has all that was kept (`tracking`), and the seat
  before changes it no more.
- `answer`: the human's, from the board's reply box on its question (held to the question shown when the words were
  begun: one asked since, or asked after words begun while it asked nothing, refuses them, the words kept; on the web
  board, to the question it asks when they are sent), `tell` (here or from another machine),
  or `track answer`. Never by the seat that asked, an agent or reviewer the board started, or an autopilot turn; and
  not while who runs it is not known (herdr does not answer, or the command does not run in the pane it names). A
  shell outside herdr is the human's: the board cannot tell it from an agent's that left herdr's variables out. The
  answer is kept on the row; its seat gets it with its next answer (`answer`), and so does a seat that claims it.
- From an agent or reviewer the board started: `{"id":"<its task>","managed":true}` and nothing written; the board
  tracks that task. In a coordinator's autopilot turn: refused.
- The board's own ways stay off it: `delegate`, `stop`, `after`, `finish` (and the yes key) refuse a tracked row; `report`
  and `start` refuse it and name `track`; a chat-only setting never makes it a chat; automations fire nothing for it;
  `archive`, `clear` and `close` touch only the row.

## In `list --json`

A tracked row has `tracking`: `revision`, `reason`, `key`, `issue`, `completed`, `current`, `resumeWhen`, `progress`,
`question`, `answer`, `offer`, `owner` (`agent`, `name`, `pane`), `openedAt`, `doneAt`, and `seat`: where its seat is
as that look saw it (`{"state":"here","pane":…}`, `{"state":"gone"}`, `{"state":"unknown","why":…}`).
