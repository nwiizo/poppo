# What do the menu bar and CLI share?

[All views](README.md) · [Diagram source](storage.mmd) · [Evidence](evidence.md)

Both read state.json outside the app bundle. Replacing Poppo.app preserves a paused timer and history when both versions use the same data directory.

- Kind: Container
- Scope: Poppo

```mermaid
---
title: "Container: Poppo — What do the menu bar and CLI share?"
---
flowchart TB
    accTitle: Container: Poppo — What do the menu bar and CLI share#63;
    n_user["Mac user #91;Person#93; — Controls focus sessions and checks activity."]:::observed
    n_rex["Rex #91;Software system#93; — Reports agent activity in local and remote panes."]:::observed
    n_mac["macOS #91;Software system#93; — Manages login items and their approval."]:::observed
    subgraph b_poppo["Poppo [Software system]"]
    n_app["Poppo.app #91;Container#93; / Rust — Runs as a menu bar app or a CLI command."]:::observed
    n_state["state.json #91;Container#93; / JSON — Keeps settings#44; the current timer and past sessions."]:::observed
    n_log["poppo.jsonl #91;Container#93; / JSON Lines — Stores rotating diagnostic events."]:::observed
    end
    n_user -->|"Controls the timer #91;Menu bar or CLI#93;"| n_app
    n_app -->|"Reads and saves sessions #91;File lock and atomic replacement#93;"| n_state
    n_app -->|"Subscribes to pane events #91;rex events --json#93;"| n_rex
    n_app -->|"Logs startup and failures #91;Append and rotate#93;"| n_log
    n_app -->|"Manages launch at login #91;SMAppService#93;"| n_mac
    classDef observed fill:#e8f1fa,stroke:#28577c,color:#132f46
    c4doc_legend["Legend<br/>Frame: system<br/>Blue solid boxes: Observed<br/>Solid arrows: Observed<br/>Observed: cited source, not semantic proof"]
    style c4doc_legend fill:#fff,stroke:#666,color:#222
```

## Reading notes

Before updating, check poppo status and note a day with a saved session. Quit Poppo, replace the app and reopen it. Compare the timer and run poppo report --date YYYY-MM-DD for that day. If history looks empty, check the macOS account and POPPO\_HOME before starting another session.

The CLI link points to the executable inside Poppo.app. A timer command and the menu bar both lock poppo.lock before changing state and replace state.json after writing it. The default directory is ~/Library/Application Support/Poppo. A nonempty POPPO\_HOME selects another directory.

When you browse earlier sessions, the panel uses its in-memory copy of the history. The menu bar checks for changes every second. After a file change or a timer deadline, it reads the latest state under the same lock as the CLI.

With automatic updates enabled, Poppo waits to restart until it has observed 15 seconds without a timer or open window. Pausing a timer keeps it in place. A gap longer than two seconds between observations restarts the wait.

Only the running app subscribes to Rex events. A CLI command can request a scan. macOS manages the separate option to open Poppo at login on macOS 13 or later.

The diagnostic log in ~/Library/Logs/Poppo contains timestamps, versions and event names. Rotation keeps one previous log. Session history stays in state.json.

## Elements

| Name | Kind | Technology | Responsibility | Evidence |
| --- | --- | --- | --- | --- |
| Mac user | Person | — | Controls focus sessions and checks activity. | Observed: [src/main.rs:248–298](../../src/main.rs#L248-L298); [src/timer.rs:971–1004](../../src/timer.rs#L971-L1004); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Poppo.app | Container | Rust | Runs as a menu bar app or a CLI command. | Observed: [src/main.rs:103–113](../../src/main.rs#L103-L113); [src/app.rs:203–217](../../src/app.rs#L203-L217); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/app.rs:262–280](../../src/app.rs#L262-L280); [src/app.rs:395–421](../../src/app.rs#L395-L421); [src/updates.rs:68–81](../../src/updates.rs#L68-L81); [src/updates.rs:162–173](../../src/updates.rs#L162-L173) |
| state.json | Container | JSON | Keeps settings, the current timer and past sessions. | Observed: [src/timer.rs:539–552](../../src/timer.rs#L539-L552); [src/store.rs:25–53](../../src/store.rs#L25-L53); [src/store.rs:177–210](../../src/store.rs#L177-L210) |
| poppo.jsonl | Container | JSON Lines | Stores rotating diagnostic events. | Observed: [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Rex | Software system | — | Reports agent activity in local and remote panes. | Observed: [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| macOS | Software system | — | Manages login items and their approval. | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |

## Relationships

| From → To | Interaction | Technology | Evidence |
| --- | --- | --- | --- |
| Mac user → Poppo.app | Controls the timer | Menu bar or CLI | Observed: [src/main.rs:103–113](../../src/main.rs#L103-L113); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/app.rs:203–217](../../src/app.rs#L203-L217); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Poppo.app → state.json | Reads and saves sessions | File lock and atomic replacement | Observed: [src/store.rs:129–150](../../src/store.rs#L129-L150); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:177–210](../../src/store.rs#L177-L210); [src/store.rs:113–127](../../src/store.rs#L113-L127); [src/timer.rs:601–618](../../src/timer.rs#L601-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| Poppo.app → Rex | Subscribes to pane events | rex events --json | Observed: [src/controls.rs:87–95](../../src/controls.rs#L87-L95); [src/controls.rs:145–154](../../src/controls.rs#L145-L154); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| Poppo.app → poppo.jsonl | Logs startup and failures | Append and rotate | Observed: [src/app.rs:350–364](../../src/app.rs#L350-L364); [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Poppo.app → macOS | Manages launch at login | SMAppService | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |

## Your task

- **Keep my timer and history across an update** · Done when you can match the paused timer in poppo status or a known day's sessions in poppo report after reopening the app.

- **Find out what started Focus** · Done when you can tell a launch from a new Working interval and identify the check that protects a paused timer.

Next in the full guide: [Why did Focus start in a Rex pane?](session.md).
