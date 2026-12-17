# <img src="macos/Poppo.svg" alt="" width="44" align="absmiddle"> Poppo

English · [日本語](README_ja.md)

**A macOS menu bar timer that tracks your focus time and shows which AI agents worked alongside you.**

Right-click the bird to start a 25-minute session. Pick Flow to count up without a deadline. With [Rex](https://www.superlogical.com/rex), Poppo records working panes automatically, shows how many agents are running in parallel, and tells you which ones need input when you return. The timer also works on its own.

<img src="docs/images/timer-en.png" width="320" alt="A Flow timer with one active agent and a summary of changes during a pause"> <img src="docs/images/rex-en.png" width="320" alt="Claude Code finished a review, Gemini CLI needs approval and Codex is indexing search">

## Install

The same package includes the app, the `poppo` CLI and an optional Codex skill. It runs on Apple silicon and Intel Macs targeting macOS 12 or later. No Rust toolchain is needed.

### Install the app and CLI with Homebrew

```sh
brew install --cask nwiizo/tap/poppo
open /Applications/Poppo.app
```

Homebrew links `poppo` to the executable inside the app. If you use a custom Homebrew app directory, open Poppo there. If you already run a manual copy, quit it before opening the new one.

### First launch

**The app and CLI share one executable.** This release is ad hoc signed and has no Apple notarization. macOS may block both even after Homebrew reports a successful install. If the app won't open or the shell reports `killed`, verify the [release and its SHA-256 checksum](https://github.com/nwiizo/poppo/releases/latest) and review [Apple’s guidance](https://support.apple.com/guide/mac-help/mh40616/mac). Only approve Poppo in **System Settings → Privacy & Security** if you trust the download.

Once the bird appears in the menu bar, check the CLI. If you have multiple copies, `command -v poppo` should point to `$(brew --prefix)/bin/poppo` for Homebrew.

```sh
poppo --version
poppo status
```

Poppo defaults to Japanese. Click the bird, open the gear menu and choose **English** under **言語**. You can also run `poppo language en`.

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
| Escape or switch windows | Dismiss the panel and keep timing |

Focus defaults to 25 minutes followed by a five-minute break. Every fifth completed round of the day gets a 15-minute break. A cuckoo calls once for a short break, twice for a long one and once when a break ends. Focus resumes automatically after a break unless you disable that option. Break ticking is off by default.

## See what your agents did

![The History roadmap shows three agents working in parallel, with 4 minutes and 50 seconds of overlap.](docs/images/history-en.png)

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

Quit Poppo before replacing it. For Homebrew, run `brew upgrade --cask nwiizo/tap/poppo`. For a manual installation, replace the app with the new download. Reopen the app and check **History** or `poppo report --date YYYY-MM-DD --json` for a day you used it. On the same Mac and user account, the new copy reads the existing history and paused timer automatically if you keep the same data directory.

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

See [user stories and test observations in Japanese](USER_STORIES.md) and the [MIT License](LICENSE).
