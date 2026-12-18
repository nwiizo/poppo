# <img src="macos/Poppo.svg" alt="" width="44" align="absmiddle"> Poppo

English · [日本語](README_ja.md)

**A Pomodoro timer for the macOS menu bar that shows when your AI agents were working.**

Right-click the bird to start a 25-minute session, or choose Flow to count up. If you use [Rex](https://www.superlogical.com/rex), [turn on auto-start](#automate-focus) to start the timer when an agent launches or begins work. Poppo records the pane names and working times for you. The timer also works without Rex.

<img src="docs/images/timer-en.png" width="320" alt="Light mode. The Focus timer has 20:14 left and three agents are active."> <img src="docs/images/rex-en.png" width="320" alt="Dark mode. The Rex tab shows how long Codex, Claude Code and Gemini CLI have been working in each pane.">

*Poppo v0.1.2 with sample activity.* Open **Rex** to see what each agent is doing. Click a name to jump to its pane, or open [History](#see-what-your-agents-did) to see when their work overlapped.

## Install

Poppo is free and open source. The universal download includes the app, the `poppo` CLI and an optional Codex skill for Apple silicon and Intel Macs running macOS 12 or later. No Rust toolchain is needed. **Apple has not notarized v0.1.2.** See [First launch](#first-launch) before opening the app.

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

| Action | Result |
| --- | --- |
| Right-click the menu bar icon | Start, pause or resume without resetting the clock |
| Left-click the icon | Choose Focus, Flow, Review or Break and start from the panel |
| Pause / Resume | Keep the session and exclude the pause from elapsed time |
| Finish & save | Save elapsed time and return to idle |
| Mark complete | Count a completed round and start a break |
| Click a pane name | Open the matching Rex pane, when available |
| History | Choose a day, inspect the roadmap or copy a Markdown report |
| Settings button at the top right or <kbd>⌘</kbd> + <kbd>,</kbd> | Open Settings in a separate window |
| Escape or switch windows | Dismiss the panel and keep timing |

Focus defaults to 25 minutes followed by a five-minute break. Every fifth completed round of the day gets a 15-minute break. A cuckoo calls once for a short break, twice for a long one and once when a break ends. Focus resumes automatically after a break unless you disable that option. Break ticking is off by default.

### Appearance

In v0.1.2, **Settings → Appearance** defaults to **Auto**, which follows macOS. Choose **Light** or **Dark** to keep Poppo in one mode. The panel and Settings change together. Poppo remembers your choice on this Mac without changing the timer or history.

## See what your agents did

<img src="docs/images/history-en.png" width="644" alt="History shows a 10:05 Focus session. Codex worked for 10:05, Claude Code for 03:55 and Gemini CLI for 01:50.">

In this session, **Peak 3** means all three agents were active together at one point. **Overlap 04:50** means that at least two agents worked at the same time for 4 minutes and 50 seconds.

Poppo checks Rex when Focus or Flow starts, including panes already reporting Working. It listens for changes while the menu bar app is running. The badge shows the current count. A plus sign indicates an incomplete count. The remote count is part of the total.

- **At resume** compares the agents active at pause with their latest reports. Click the summary to see finished work, pending input and unconfirmed reports. A job that ended and restarted during the pause may look unchanged.
- **Roadmap** separates your elapsed time from each agent’s working intervals. Gaps in the timer row mark pauses. Each second of overlap counts once, even when three or more agents are active.
- **History** distinguishes agents from runs. It records what started the timer, waits for input or approval, and periods when a host was unreachable. Missing past observations stay unknown.

In Settings, choose all sessions, one session or no tracking. All sessions includes hosts registered in Rex. Poppo does not start stopped Rex servers. Jumping between sessions requires the local Rex app and Remote Control. A remote jump also needs a connected client with a unique matching label.

### Automate focus

In **Settings → Rex**, enable **Start focus on agent launch or activity**. You can also control this and the break settings from the CLI.

```sh
poppo settings --auto-start true
poppo settings --stop-if-idle true
poppo settings --auto-focus true
```

- `--auto-start` starts focus when a supported agent launches or starts working in a tracked session while Poppo is idle. It leaves paused and running timers alone.
- `--stop-if-idle` saves a completed focus round and skips the break if no Working activity was recorded. This can happen if Rex was unreachable. Manual completion, Flow and Review are unaffected.
- `--auto-focus` starts the next focus round when a break ends.

The first two options default to off and require tracking. Pass `false` to disable any of the three.

## CLI and Markdown

The CLI and the app share one timer. Use `pause` to keep the remaining time. Use `stop` to end and save the session.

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
poppo copy --date 2026-12-16
poppo --help
```

`poppo status --markdown` exports the current session. `poppo report --markdown` and `poppo copy` include today's finished sessions and the active timer separately. With `--date YYYY-MM-DD`, only sessions that ended on that local date are included. Use `--started-ms STARTED_MS` instead to select one session for Markdown or copy.

To use the [Codex skill](skills/poppo/SKILL.md) with the default installation path, run the following once.

```sh
mkdir -p "$HOME/.codex/skills"
ln -s /Applications/Poppo.app/Contents/Resources/skills/poppo "$HOME/.codex/skills/poppo"
```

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

Use the [architecture guide](docs/c4doc/README.md) to [check what survives an update](docs/c4doc/storage.md) or [find out why Focus started](docs/c4doc/session.md). Both pages link to the implementation. The [source model](docs/c4.json) defines the two reading paths.

To maintain the guide, use a build of [cargo-c4doc](https://github.com/nwiizo/cargo-c4doc) with the `guide` command. Run `cargo c4doc guide --job explain_start` to trace an event or `cargo c4doc guide --source src/store.rs` to find pages that reference the store. Edit `docs/c4.json`, run `cargo c4doc render --strict`, then verify with `cargo c4doc render --strict --check`.

## Data and privacy

Settings and session history live in `~/Library/Application Support/Poppo/state.json`. Poppo records timing, agent names, pane and session identifiers, titles, and names you supply. Reports can contain sensitive titles. Review them before sharing. Poppo does not store terminal output, prompts or Rex message bodies.

`poppo logs` prints the diagnostic log path, normally `~/Library/Logs/Poppo/poppo.jsonl`. Each line contains only a timestamp, app version and event name. Events cover startup, interrupted and restored Rex observations, and app errors. Poppo rotates the log before it exceeds 1 MiB and keeps one previous file, `poppo.1.jsonl`. Rotation leaves session history intact. When `POPPO_HOME` is set, Poppo uses `state.json` and `logs/` under that directory.

## Update or remove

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

With Quint and Earnest installed, you can check the [automatic restart model](quint/verification.qnt). The Rust test replays the same three examples covering the 15-second boundary, a brief panel visit and missed observations. These tools are optional for normal builds.

```sh
quint typecheck quint/verification.qnt
earnest verify --no-cache quint/verification.qnt
cargo test --locked --bin poppo replay_quint -- --ignored
```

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

See [user stories and test observations in Japanese](USER_STORIES.md) and the [MIT License](LICENSE).
