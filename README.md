# <img src="macos/Poppo.svg" alt="" width="44" align="absmiddle"> Poppo

English · [日本語](README_ja.md)

**Your agents work in parallel. Your attention doesn't.**

Poppo is a Pomodoro timer for the macOS menu bar. It tracks your AI agents in [Rex](https://www.superlogical.com/rex) while you focus. When you’re ready to check in, see who needs your input and jump straight to that pane.

Right-click the bird to start a 25-minute session, or choose Flow to count up. If you [enable auto-start](#automate-focus), Poppo starts the timer when an agent launches or begins working in Rex. The timer also works without Rex.

<img src="docs/images/timer-en.png" width="320" alt="Light mode. The Focus timer has 20:14 left and three agents are active."> <img src="docs/images/rex-en.png" width="320" alt="Dark mode. The Rex tab shows how long Codex, Claude Code and Gemini CLI have been working in each pane.">

*Poppo with sample activity.* Three agents are working at once. Poppo records their pane names and working times automatically.

## Install

Poppo is free and open source. The universal download includes the app, the `poppo` CLI and an optional Codex skill for Apple silicon and Intel Macs running macOS 12 or later. No Rust toolchain is needed. **Apple has not notarized v0.1.5.** See [First launch](#first-launch) before opening the app.

### Set up with Claude Code or Codex

Paste this prompt into Claude Code or Codex with terminal access on your Mac. You don't need to clone the repository.

```text
Set up the Poppo menu bar app and CLI on this Mac and verify both.
Use the instructions at https://github.com/nwiizo/poppo#install.

1. Confirm this Mac runs macOS 12 or later. Reuse any existing Poppo.app.
   Preserve my timer, history and settings unless I request a change.
2. For a new install, run brew install --cask nwiizo/tap/poppo.
   If Homebrew is unavailable, download the latest universal ZIP from
   https://github.com/nwiizo/poppo/releases/latest and verify its SHA-256
   against the release checksum before installing.
   If the CLI is missing, follow the README's “Download the app” steps
   to link the bundled executable without overwriting files.
3. Open the installed Poppo.app before running the CLI. If macOS blocks
   it, pause and show me the README's “First launch” steps. Leave macOS
   security protections in place. Resume after I approve the app.
4. Confirm the app is running. Check that the path from command -v poppo
   points to this app's executable. Run poppo --version and poppo status
   without starting a timer. Report the version, app and CLI paths,
   which checks passed and any remaining steps.
```

To start a timer when a Rex agent begins work, add “Enable [Rex auto-start](#automate-focus)” to the prompt. [Open at login](#open-at-login) is a separate option.

### Install the app and CLI with Homebrew

```sh
brew install --cask nwiizo/tap/poppo
open /Applications/Poppo.app
```

Homebrew links `poppo` to the executable inside the app. If you use a custom Homebrew app directory, open Poppo there. If you already run a manual copy, quit it before opening the new one.

### First launch

**Open Poppo.app before running the CLI.** The app and CLI share one executable. This release is ad hoc signed, so macOS may block both even after Homebrew finishes installing. If the app won't open or the shell reports `killed`, check the [release and its SHA-256 checksum](https://github.com/nwiizo/poppo/releases/latest) and review [Apple’s guidance](https://support.apple.com/guide/mac-help/mh40616/mac). Only approve Poppo in **System Settings → Privacy & Security** if you trust the download.

Once the bird appears in the menu bar, check the CLI. If you have multiple copies, `command -v poppo` should point to `$(brew --prefix)/bin/poppo` for Homebrew.

```sh
poppo --version
poppo status
```

Poppo defaults to Japanese. Click the bird, then press <kbd>⌘</kbd> + <kbd>,</kbd> to open Settings. Choose **English** under **言語** or run `poppo language en`.

### Download the app

1. [Download Poppo for macOS](https://github.com/nwiizo/poppo/releases/latest/download/Poppo-macOS-universal.zip) and unzip it.
2. Move `Poppo.app` to Applications and follow [First launch](#first-launch).
3. To use the CLI from your shell, link the bundled executable and make sure `~/.local/bin` is on your PATH. Homebrew handles the link for you.

```sh
mkdir -p "$HOME/.local/bin"
ln -s /Applications/Poppo.app/Contents/MacOS/poppo "$HOME/.local/bin/poppo"
```

### Open at login

On macOS 13 or later, enable **Open Poppo at login** in Settings. This is opt-in. If approval is pending, click **Login Items** in Poppo and allow it in System Settings. On macOS 12, add Poppo manually under Users & Groups in System Preferences.

```sh
poppo login       # Check registration
poppo login on    # Open Poppo on subsequent logins
poppo login off   # Remove the login item
```

Opening the app at login and starting a timer when a Rex agent begins work are independent options.

## Use the timer

During Focus or Flow, Poppo keeps requests out of view. When you’re ready, open **Rex → View updates → Pending** to see which agents need input, are waiting for approval or ran into an error. Click a name to jump to its pane. The panel won’t pop up when a break starts. Later, [History](#see-what-your-agents-did) shows where your agents’ work overlapped.

| Action | Result |
| --- | --- |
| Right-click the menu bar icon | Start, pause or resume without resetting the clock |
| Left-click the icon | Choose Focus, Flow, Review or Break and start from the panel |
| Pause / Resume | Keep the session and exclude the pause from elapsed time |
| End early | Log the time you spent and return to idle. The session won’t count as complete. |
| Finish & take a break | Log the time you spent, count the session as complete and start a break |
| Click a pane name | Open the matching Rex pane, when available |
| History | Choose a day, inspect the activity timeline or copy a Markdown report |
| Settings button at the top right or <kbd>⌘</kbd> + <kbd>,</kbd> | Open Settings in a separate window on the current macOS desktop (Space) |
| Done, Escape, <kbd>⌘</kbd> + <kbd>W</kbd> or the close button in Settings | Return to the tab you were using without switching desktops |
| Escape in the panel or switch to another app | Dismiss Poppo and keep timing |

Focus defaults to 25 minutes followed by a five-minute break. Every fifth completed round of the day gets a 15-minute break. A cuckoo calls once for a short break, twice for a long one and once when a break ends. Focus resumes automatically after a break unless you disable that option.

The clock ticks only during Focus and Flow. Breaks, reviews and paused timers are silent between cues. Set the tick volume in Settings or run `poppo sound 0` to mute ticking. The cuckoo still calls at break boundaries.

### Appearance

In **Settings → Timer style**, choose **Dial** (default) or **Bar** for a wide, compact timer. The bar shrinks as time runs out in Focus, Review and Break. In Flow it fills once a minute while the clock keeps counting up.

**Menu bar** works independently. Choose **Bar and time** for just the horizontal bar and digits, **Bar** for progress alone or **Time** for the clock. Hover for details. Pausing freezes the bar and adds a pause mark inside it.

**Time and agents** (default) and **Icon only** show a menu bar icon. Pick **Poppo**, **Clock** or **Tomato** and turn on **Animate icon while running** to move it once a second. The icon stays still while paused or idle.

The inner dial advances one mark per second. It moves in quick steps during Focus and glides during short and long breaks. Pausing stops the motion. With Reduce Motion enabled, the marker updates without animation.

**Settings → Appearance** defaults to **Auto**, which follows macOS. Choose **Light** or **Dark** to keep Poppo in one mode. The panel and Settings change together. Poppo remembers your choice on this Mac without changing the timer or history.

## See what your agents did

<img src="docs/images/history-en.png" width="644" alt="History shows a 10:05 Focus session. Codex worked for 10:05, Claude Code for 03:55 and Gemini CLI for 01:50.">

In this session, **Peak 3** means all three agents were active together at one point. **Overlap 04:50** means that at least two agents worked at the same time for 4 minutes and 50 seconds.

In **History**, choose **Day** and pick a date, or choose **Quarter** and select a year and calendar quarter. The arrows move one day or quarter at a time. Select a date in the quarterly summary to open its activity timeline. Poppo groups finished timers by their local end date.

**Active time by Rex session** shows how long at least one agent was working in each session during finished Focus and Flow timers. If two agents in the same session worked together for five minutes, that counts as five minutes. Different sessions can overlap, so their times can add up to more than your focus time. **Unknown** means only a start was recorded. **≥** marks a partial total.

Poppo checks Rex when Focus or Flow starts, including panes already reporting Working. It listens for changes while the menu bar app is running. The badge shows the current count. A plus sign indicates an incomplete count. The remote count is part of the total.

- **At resume** compares the agents active at pause with their latest reports. Click the summary to see finished work, pending input and unconfirmed reports. A job that ended and restarted during the pause may look unchanged.
- Select **Activity timeline** to expand the chart in a pop-up. Gaps in the timer row mark pauses. Each second of overlap counts once, even when three or more agents are active.
- Click a bar or a session’s **Details** button to inspect that session in a pop-up. For the whole day, choose **Day** above the chart, then **Details**. **Close** or Esc returns to your place in History.
- **History** distinguishes agents from runs. It records what started the timer, waits for input or approval, and periods when a host was unreachable. Missing past observations stay unknown.

In Settings, choose all sessions, one session or no tracking. All sessions includes hosts registered in Rex. Poppo does not start stopped Rex servers. Jumping between sessions requires the local Rex app and Remote Control. A remote jump also needs a connected client with a unique matching label.

### Pick up where you left off

After a break, look below the clock for **1 pending · 1 new · 1 ongoing**. Click the summary, then a pane name to open it in Rex. The oldest requests come first. If nothing needs attention and nothing finished, the clock keeps its usual controls.

In **Rex → Requests & reviews**, input requests, approvals and errors are separate from completed work. **Unconfirmed** means Poppo lost track of a pane. A completion goes into **To review** when Rex reports Done for work Poppo observed. Opening the pane keeps it on the list. Choose **Mark reviewed** when you're finished. **Copy Markdown** carries unresolved items and saved names into your next session.

Choose **Start review** when idle. If Focus or Flow is running, **End this session and start a review** saves the elapsed time and starts a separate timer. Reviewing three items in ten minutes adds ten minutes of review time.

- Click the eye icon (**Hide activity**) to hide agent counts and names for the current Focus or Flow session. Recording and sounds continue.
- **Settings → Rex → Hints** lets you set an agent count and a run length in minutes. The Rex tab highlights values above either threshold. Set each to zero to turn it off.
- In **History**, expand **Time waiting by active agent count**. Two simultaneous five-minute waits count as five minutes. Pauses and breaks are excluded. **Unknown total** covers periods with incomplete data. The indented rows show how many agents you could still observe. Those intervals are already included in the unknown total.

### Automate focus

In **Settings → Rex**, enable **Start focus on agent launch or activity**. You can also control this and the break settings from the CLI.

```sh
poppo settings --auto-start true
poppo settings --stop-if-idle true
poppo settings --auto-focus true
```

- `--auto-start` starts focus when a supported agent launches or starts working in a tracked session while Poppo is idle. It leaves paused and running timers alone. A timestamped Working event at or before the last stop cannot restart the timer. Poppo processes expired timers before deciding whether to start a new round.
- `--stop-if-idle` saves a completed focus round and skips the break if no Working activity was recorded. This can happen if Rex was unreachable. Manual completion, Flow and Review are unaffected.
- `--auto-focus` starts the next focus round when a break ends.

The first two options default to off and require tracking. Pass `false` to disable an option.

With **Wait for activity after breaks** (`poppo settings --resume-on-work true`), Poppo starts once it confirms a tracked agent is working. If no work is visible and a host is unreachable, Poppo retries. You can still start manually. This setting defaults to off and takes precedence over `--auto-focus` while tracking is enabled.

## CLI and Markdown

The CLI and the app share one timer. Use `poppo pause` to pause and resume later. Use `poppo stop` to end early or `poppo complete` to finish and take a break. Both commands save the time you spent.

```sh
poppo start
poppo pause
poppo resume
poppo status --json
poppo stop
poppo start --flow
poppo inbox --current --pending
poppo stop
poppo report --markdown
poppo report --date 2026-12-16 --json
poppo report --quarter 2026-Q4
poppo report --quarter 2026-Q4 --json
poppo copy --quarter 2026-Q4
poppo copy --date 2026-12-16
poppo --help
```

`poppo status --markdown` exports the current session. `poppo report --markdown` and `poppo copy` include today's finished sessions and the active timer separately. Choose one filter for finished timers with `--date YYYY-MM-DD` or `--quarter YYYY-Q1` through `YYYY-Q4`. Use `--started-ms STARTED_MS` to select one timer for Markdown or copy.

Both daily and quarterly JSON include `sessions`, sorted by `active_ms`. Each row has a Rex `session_id`, the recorded `name`, a duration in milliseconds (or `null` if unknown) and a `partial` flag. Quarterly JSON contains daily totals in `days` and leaves `entries` empty. Use `--date` to fetch the individual entries.

To use the [Codex skill](skills/poppo/SKILL.md) with the default installation path, run the following once.

```sh
mkdir -p "$HOME/.codex/skills"
ln -s /Applications/Poppo.app/Contents/Resources/skills/poppo "$HOME/.codex/skills/poppo"
```

### Carry work forward from the CLI

```sh
poppo quiet on
poppo settings --parallel-limit 3 --long-run-minutes 45
poppo handoff --markdown
poppo handoff --json
```

Read the review ID from `reviews[].id`. Use `poppo evidence ID HTTPS_URL` to attach a test run or diff supplied by an agent or CI. Links are saved locally and included in handoffs. Avoid URLs containing tokens. A link leaves the item pending until you run `poppo reviewed ID` or mark it reviewed in the app. Daily and quarterly JSON reports include `workload.by_active` and `workload.unknown_ms`. The `partial_by_active` breakdown is part of `unknown_ms`.

## Architecture

```mermaid
flowchart TB
    Menu["Menu bar"] --> Engine["Poppo timer"]
    CLI["poppo CLI"] --> Engine
    Rex["Rex · local and remote"] -->|Pane activity| Engine
    Engine <-->|Read and save| State[("state.json<br/>Settings, timer, history")]
    Engine -->|Diagnostic events| Logs[("poppo.jsonl")]
```

Only the running menu bar app listens for Rex events continuously. With auto-start on, a supported agent can start an idle timer. The next CLI command reads that same session.

When tracking all sessions, Poppo checks the local connection about every five seconds. With a live event stream and recent activity data, it queries all local panes about every ten seconds. A disconnect or a stale count triggers a scan at the next check. Use `poppo scan` to refresh immediately.

Poppo reads pane statuses in one Rex CLI call per local or remote session using a [read-only Lua query](src/rex/session_status.lua). It falls back to individual queries for older Rex versions and incomplete replies. Poppo may also request a terminal title when it first sees an agent.

### When a remote host is missing

Run `poppo sessions` to check connectivity. If Rex reports a connection failure, `remote_issues` shows the error category, exit code and elapsed milliseconds for the affected host. A count with a **+** is a partial count. If the CLI can reach a host but the menu bar app cannot, check Poppo under **System Settings → Privacy & Security → Local Network** on macOS.

Poppo allows eight seconds for remote session discovery and event connections. While a host is unavailable, the app keeps tracking local activity and retries after one, two, then four minutes and every five minutes thereafter. Run `poppo scan` during a timer to retry immediately.

Use the [architecture guide](docs/c4doc/README.md) to [check what survives an update](docs/c4doc/storage.md) or [find out why Focus started](docs/c4doc/session.md). Both pages link to the implementation. The [source model](docs/c4.json) defines the two reading paths.

To maintain the guide, use a build of [cargo-c4doc](https://github.com/nwiizo/cargo-c4doc) with the `guide` command. Run `cargo c4doc guide --job explain_start` to trace an event or `cargo c4doc guide --source src/store.rs` to find pages that reference the store. Edit `docs/c4.json`, run `cargo c4doc render --strict`, then verify with `cargo c4doc render --strict --check`.

## Data and privacy

Settings and session history live in `~/Library/Application Support/Poppo/state.json`. Poppo records timing, agent names, pane and session identifiers, titles, and names you supply. Reports can contain sensitive titles. Review them before sharing. Poppo does not store terminal output, prompts or Rex message bodies.

`poppo logs` prints the diagnostic log path, normally `~/Library/Logs/Poppo/poppo.jsonl`. Each line contains only a timestamp, app version and event name. Events cover startup, interrupted and restored Rex observations, and app errors. Poppo rotates the log before it exceeds 1 MiB and keeps one previous file, `poppo.1.jsonl`. Rotation leaves session history intact. When `POPPO_HOME` is set, Poppo uses `state.json` and `logs/` under that directory.

## Update or remove

The top of **Settings** shows the version and build number of the running app. Run `poppo --version` to check the CLI.

In **Settings**, turn on **Update Poppo automatically** to check GitHub Releases daily while Poppo runs. This is off by default. The preference lives in macOS app preferences, separate from your timer history. Poppo verifies the signed feed and ZIP with [Sparkle](https://sparkle-project.org/documentation/) and updates the app and its linked CLI together.

After a download, Poppo waits until there is no timer and both windows have been closed for 15 seconds before restarting. A paused timer, Flow, a review or a break also keeps it waiting. Quitting the app applies an already staged update even if you have since turned off automatic checks. macOS may ask for permission.

For v0.1.1 and earlier, upgrade manually once to a release that includes the switch. Quit Poppo first. For Homebrew, run `brew upgrade --cask --greedy-auto-updates nwiizo/tap/poppo`. For a manual installation, replace the app with the new download. Reopen the app and check **History** or `poppo report --date YYYY-MM-DD --json` for a day you used it. On the same Mac and user account, the new copy reads the existing history and paused timer automatically if you keep the same data directory.

To uninstall, turn off **Open Poppo at login** and quit Poppo. Run `brew uninstall --cask poppo` or remove the manually installed app. Remove any links you created. Your settings and history stay in the application support directory.

## Build from source

Use macOS with Rust 1.92 or newer, Xcode Command Line Tools and ImageMagick 7.
The first app build downloads the pinned Sparkle distribution and verifies its SHA-256 before extraction. The CLI and tests can be built without that download.

```sh
git clone https://github.com/nwiizo/poppo.git
cd poppo
sh macos/bundle.sh
open "$PWD/target/Poppo.app"
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets
```

### Profile a Rex scan

The `profiling` Cargo profile keeps release optimizations and generates a dSYM.
With [Samply](https://github.com/mstange/samply) installed, start an isolated Flow timer
and read your running Rex sessions. Your regular timer and history stay separate.

```sh
cargo build --locked --profile profiling
(
  POPPO_HOME="$(mktemp -d)" || exit 1
  export POPPO_HOME
  target/profiling/poppo track all
  target/profiling/poppo start --flow
  /usr/bin/time -lp target/profiling/poppo scan
  samply record --save-only -o "$POPPO_HOME/scan.json.gz" target/profiling/poppo scan
  echo "$POPPO_HOME"
)
```

Add the user and system times to include Rex subprocesses. A profile of Poppo alone
can show time waiting for Rex. Keep traces and temporary history private.

### Check the timer specifications

On macOS, install Quint, Earnest and elan with the pinned [Lean version](lean-toolchain). These tools are optional for normal builds.

```sh
lean -E hasSorry lean/RexStart.lean
lean -E hasSorry lean/UpdateWindow.lean
lean -E hasSorry lean/SettingsSpace.lean
cargo test --locked --test reload -- --verify-spaces
earnest verify --no-cache quint/rex_start.qnt
earnest verify --no-cache quint/verification.qnt
cargo test --locked --bin poppo replay_quint -- --ignored --show-output
```

The [Rex model](quint/rex_start.qnt) covers manual controls, delayed reports and repeated progress for one tracked agent. [Lean](lean/RexStart.lean) checks arbitrary finite sequences of timestamped reports after deadlines have been settled. The same Lean file proves that the optional post-break policy waits through empty samples and keeps the first confirmed start time across later samples. The [update model](quint/verification.qnt) and [its proof](lean/UpdateWindow.lean) cover the 15-second idle window and interruptions. The verifier compares each step of [seven required examples](quint/required.txt) with Rust and Lean. Live Rex delivery, reports without timestamps and macOS installation are outside the proofs.

The [Settings proof](lean/SettingsSpace.lean) covers any number of opens, returns and user-initiated changes of desktop or tab. The WebKit test reads both native windows’ Space policies and the return tab for Timer, Rex and History. With `--verify-spaces`, Lean checks those observations against the proof’s assumptions. Actual desktop switching by macOS requires a [manual check](macos/UPDATES.md#check-settings-across-spaces).

To reproduce a slow History view, save a nonempty day from `poppo report --date YYYY-MM-DD --json` outside the repository. Run `POPPO_TEST_REPORT=/path/to/report.json cargo test --locked --test reload`. WebKit measures five date changes, page loads and timer refreshes. The report may contain private pane titles. Keep it local and delete it after testing.

To build the universal ZIP and checksum in `target/`, run the following.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
sh macos/bundle.sh --universal
```

Maintainers can follow the [release skill](.agents/skills/poppo-release/SKILL.md) and [macOS distribution guide](macos/UPDATES.md). Use `sh macos/sparkle.sh inspect` to check a local ZIP without signing credentials.

| Variable | Purpose |
| --- | --- |
| `POPPO_HOME` | Override the data directory for both app and CLI |
| `REX_BIN` | Override the Rex CLI path. Poppo checks the Rex app in Applications, then PATH |
| `REX_BLOCK` | Identify the current Rex pane for an unscoped inbox request |
| `CARGO_TARGET_DIR` | Override the build output directory |

See [features, user stories and test observations in Japanese](USER_STORIES.md) and the [MIT License](LICENSE).
