# <img src="macos/Poppo.svg" alt="" width="44" align="absmiddle"> Poppo

English · [日本語](README_ja.md)

**A macOS menu bar timer that tracks your focus time and shows which AI agents worked alongside you.**

Right-click the bird to start a 25-minute session. Pick Flow to count up without a deadline. With [Rex](https://www.superlogical.com/rex), Poppo records working panes automatically, shows how many agents are running in parallel, and tells you which ones need input when you return. The timer also works on its own.

<img src="docs/images/timer.png" width="320" alt="A Flow timer with one active agent and a summary of changes during a pause"> <img src="docs/images/rex.png" width="320" alt="The Rex tab shows a finished review, a pending approval and an active draft">

## Install

The same package includes the app, the `poppo` CLI and an optional Codex skill. It runs on Apple silicon and Intel Macs targeting macOS 12 or later. No Rust toolchain is needed.

### Homebrew

```sh
brew install --cask nwiizo/tap/poppo
open -a Poppo
poppo --version
```

Look for the bird in your menu bar. Poppo starts in Japanese. Click the bird, open the gear menu and choose **English** under **言語**. You can also run `poppo language en`.

### Download the app

1. [Download Poppo for macOS](https://github.com/nwiizo/poppo/releases/latest/download/Poppo-macOS-universal.zip) and unzip it.
2. Move `Poppo.app` to Applications and open it.
3. To use the CLI from your shell, link the bundled executable and make sure `~/.local/bin` is on your PATH. Homebrew handles the link for you.

```sh
mkdir -p "$HOME/.local/bin"
ln -s /Applications/Poppo.app/Contents/MacOS/poppo "$HOME/.local/bin/poppo"
```

The app is ad hoc signed and has no Apple notarization. Check the download source and [Apple’s guidance](https://support.apple.com/guide/mac-help/mh40616/mac) if macOS asks you to verify the developer. Each [release](https://github.com/nwiizo/poppo/releases/latest) includes a SHA-256 checksum.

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
| Escape or switch windows | Dismiss the panel and keep timing |

Focus defaults to 25 minutes followed by a five-minute break. Every fifth completed round of the day gets a 15-minute break. A cuckoo calls once for a short break, twice for a long one and once when a break ends. Focus resumes automatically after a break unless you disable that option. Break ticking is off by default.

## See what your agents did

![Roadmap with three parallel agent tracks and a gap while the timer was paused](docs/images/history.png)

Poppo checks Rex when Focus or Flow starts, including panes already reporting Working. It listens for changes while the menu bar app is running. The badge shows the current count. A plus sign indicates an incomplete count. The remote count is part of the total.

- **At resume** compares the agents active at pause with their latest reports. Click the summary to see finished work, pending input and unconfirmed reports. A job that ended and restarted during the pause may look unchanged.
- **Roadmap** separates your elapsed time from each agent’s working intervals. Gaps in the timer row mark pauses. Overlap counts each second with two or more active agents once. Three agents working together for a minute produce one minute of overlap.
- **History** distinguishes agents from runs. It records what started the timer, waits for input or approval, and periods when a host was unreachable. Missing past observations stay unknown.

In Settings, choose all sessions, one session or no tracking. All sessions includes hosts registered in Rex. Poppo does not start stopped Rex servers. Jumping between sessions requires the local Rex app and Remote Control. A remote jump also needs a connected client with a unique matching label.

### Automate focus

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

## Data and privacy

Settings and session history live in `~/Library/Application Support/Poppo/state.json`. Poppo records timing, agent names, pane and session identifiers, titles, and names you supply. Reports can contain sensitive titles. Review them before sharing. Poppo does not store terminal output, prompts or Rex message bodies.

`poppo logs` prints the diagnostic log path, normally `~/Library/Logs/Poppo/poppo.jsonl`. Each line contains only a timestamp, app version and event name. Events cover startup, interrupted and restored Rex observations, and app errors. Poppo rotates the log before it exceeds 1 MiB and keeps one previous file, `poppo.1.jsonl`. Rotation leaves session history intact. When `POPPO_HOME` is set, Poppo uses `state.json` and `logs/` under that directory.

## Update or remove

Quit Poppo before replacing it. For Homebrew, run `brew upgrade --cask nwiizo/tap/poppo`. For a manual installation, replace the app with the new download.

To uninstall, turn off **Open Poppo at login** and quit Poppo. Run `brew uninstall --cask poppo` or remove the manually installed app. Remove any links you created. Your settings and history stay in the application support directory.

## Build from source

Use macOS with Rust 1.92 or newer, Xcode Command Line Tools and ImageMagick 7.

```sh
git clone https://github.com/nwiizo/poppo.git
cd poppo
sh macos/bundle.sh
open "$PWD/target/Poppo.app"
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-targets
```

To build the universal ZIP and checksum in `target/`, run the following.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
sh macos/bundle.sh --universal
```

| Variable | Purpose |
| --- | --- |
| `POPPO_HOME` | Override the data directory for both app and CLI |
| `REX_BIN` | Override the Rex CLI path. Poppo checks the Rex app in Applications, then PATH |
| `REX_BLOCK` | Identify the current Rex pane for an unscoped inbox request |
| `CARGO_TARGET_DIR` | Override the build output directory |

See [user stories and test observations in Japanese](USER_STORIES.md) and the [Friend License](LICENSE).
