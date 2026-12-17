---
name: poppo
description: Operate Poppo on macOS, configure focus and login behavior, review Rex agent activity, and export Markdown reports. Poppo のポモドーロ、集中・Flow、休憩、一時停止・再開、自動起動、稼働履歴、日報の出力に使う。
---

# Poppo

Answer in the user's language. The app and CLI share one timer. Start with `poppo status --json` for timer operations. If `poppo` is missing from PATH, use the executable at `/Applications/Poppo.app/Contents/MacOS/poppo` or `~/Applications/Poppo.app/Contents/MacOS/poppo`. Use `open -a Poppo` for the menu bar, sound and continuous Rex monitoring.

## Choose the timer action

A null `timer` means idle. A timer with null `since_ms` is paused. Preserve the current session unless the user asks to finish it. Check status after an action and report the mode and clock.

| Intent | Command | Effect |
| --- | --- | --- |
| Start focus | `poppo start` | Uses existing Working activity for names. No prompt is required. |
| Count up | `poppo start --flow` | Continues until the user finishes. |
| Pause, stop for now, 止めて, ストップ | `poppo pause` | Keeps elapsed time and agent history. Leave a paused timer alone. |
| Resume, 再開 | `poppo resume` | Continues the paused timer. |
| Finish and save, 終了して保存 | `poppo stop` | Saves elapsed time and returns to idle without counting a completion. |
| Mark complete, 完走にする | `poppo complete` | Counts one completion and begins a break. |
| Take a break | `poppo break` or `poppo break --long` | Starts a short or long break when idle. |
| Review results | `poppo review` | Starts a review timer. |

Right-clicking the menu bar icon toggles start, pause and resume. The panel's **Pause** button (ストップ) maps to `poppo pause`. Prefer explicit commands over toggling. A break may already have started after completion. Check before sending another command.

Use `poppo start "Design" --minutes 25` for an explicitly named session, `poppo quick` for the saved selection, or `poppo auto` while idle to restore automatic naming.

## Configure automation

Read `poppo settings` before changing preferences. Change only the requested values.

- **Open the app at login** — check `poppo login`, then use `poppo login on` or `poppo login off` on macOS 13 or later. An `approval` result requires consent in macOS Login Items. This is independent of starting a focus timer.
- **Start focus on Rex activity** — `poppo settings --auto-start true` responds to a supported agent launch or a transition into Working when idle. It requires tracking. It leaves existing timers alone.
- **Stop after an empty focus round** — `poppo settings --stop-if-idle true` saves a timed-out round and skips the break when tracking recorded no Working activity. This includes failed observations. Check `stopped_idle` and coverage before explaining the result.
- **Start focus after a break** — `poppo settings --auto-focus true`. Pass `false` to disable any of these three timer options.
- **Timing and sound** — `poppo settings --focus 25 --short 5 --long 15 --every 5`, `poppo sound 30` for focus and Flow, `poppo sound 0 --breaks` for silent break ticking. Tick volume is separate from the cuckoo cues.
- **Language** — `poppo language en` or `poppo language ja`.

## Report sessions

For diagnostics, `poppo logs` prints the JSON Lines file path. It contains app events and excludes task names. Use reports for work history. Keep local state and logs out of public repositories.

Use `poppo report --json` for today's finished entries. For a specific local end date, use `poppo report --date YYYY-MM-DD --json`. A session spanning midnight belongs to the day it ended.

- Current timer only — `poppo status --markdown`.
- Today's finished sessions and the current timer — `poppo report --markdown`.
- Finished sessions for a specific day — `poppo report --date YYYY-MM-DD --markdown`.
- One session — `poppo report --markdown --started-ms STARTED_MS`.
- Copy on request — `poppo copy`, optionally with either `--date` or `--started-ms`. Reports can include pane names and work titles.

Use `timeline.origin` for the trigger, `pauses` for interruptions, `waits` for input or approval, and `gaps` for missed observations by host. An empty host denotes this Mac. A false `resolved` means resolution was unconfirmed. The most recent `changes` compare states across a pause and may miss intermediate transitions. Keep missing historical details unknown.

## Interpret Rex activity

- `active` includes `remote_active`. A null count is unknown or outside tracking. Check `timer.agents.unavailable_hosts`, `observed`, `missed` and `timeline.gaps` before inferring inactivity.
- Count participants by distinct `(session_id, block_id, record_id, app)` in `agents.working`. Count intervals from `agents.parallel.runs`. A run ends at `ended_ms` or the latest observation `as_of_ms`. Use `peak` for maximum concurrency and `overlap_ms` for time with at least two active agents. These measurements describe agent activity, not the user's attention.
- `at_ms == started_ms` indicates work present at the start. Use `agents.sessions`, `panes`, `titles`, `names` and each record's `title` for display. A run's `span.rounds` and `span.since_ms` can include work across breaks. Exclude break time from human focus totals.
- For current reports on participants, use `poppo inbox --current`, `--last` or `--started-ms STARTED_MS`. Add `--pending` for input, approval and errors. A missing report (`unreported`) or failed query (`unavailable`) cannot establish completion. The latest `title` may differ from `recorded_name`.
- Respect the tracking scope. Use `poppo sessions` to identify sessions, `poppo inbox --session SESSION_ID` for a specific scope or `--session all` for all hosts. Avoid automatic queries when tracking is off. Use `poppo scan` to refresh on request.
- Preserve the full remote suffix in `session:…@host`. When asked to open a pane, use `poppo jump --session SESSION_ID BLOCK_ID` with its exact IDs. Never substitute a similarly named pane. Switching sessions requires Rex Remote Control.
- To name a pane in one saved session, use `poppo label --started-ms STARTED_MS --block BLOCK_ID "Work name"`. This only changes the Poppo record.
