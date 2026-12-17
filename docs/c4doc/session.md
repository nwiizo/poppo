# Why did Focus start in a Rex pane?

[All views](README.md) · [Diagram source](session.mmd) · [Evidence](evidence.md)

With auto-start enabled, a supported agent launch or a new Working interval in a tracked session can start an idle timer. Poppo saves the trigger with the session.

- Kind: Dynamic
- Scope: Poppo

```mermaid
---
title: "Dynamic: Poppo — Why did Focus start in a Rex pane?"
---
sequenceDiagram
    accTitle: Dynamic: Poppo — Why did Focus start in a Rex pane#63;
    autonumber
    actor n_user as Mac user [Person / Observed]
    participant n_app as Poppo.app [Container / Observed]
    participant n_state as state.json [Container / Observed]
    participant n_rex as Rex [Software system / Observed]
    Note over n_user,n_rex: Legend<br/>Solid arrows: interactions<br/>Relationship evidence: Observed<br/>Observed: cited source, not semantic proof<br/>Relationship evidence does not prove execution order
    n_app->>n_rex: Subscribe to pane events
    n_rex->>n_app: Report an agent launch
    n_app->>n_state: If enabled and idle#44; save Focus and its origin
    loop During Focus
    n_rex->>n_app: Report a status change
    n_app->>n_state: Update working intervals
    end
    n_user->>n_app: Finish and save the session
    n_app->>n_state: Close intervals and save history
```

## Reading notes

Run poppo report --date YYYY-MM-DD for the local day the session ended. Look for Rex launch when an agent process started, or Working detected when an agent entered Working in an existing pane. Repeated progress for that turn does not start another timer. If the entry has no saved origin, the report cannot tell you what started it.

This sequence follows a successful launch and an early finish. Rex streams events after Poppo subscribes. Under the file lock, start\_for\_agent checks the tracked session, auto-start setting and existing timer. A running or paused timer stays in place. An event timestamp at or before the end of the last session is ignored. The command poppo stop saves elapsed time without marking the round complete.

The app also scans panes periodically. A late scan can add a previously unseen agent without replacing newer status information.

## Elements

| Name | Kind | Technology | Responsibility | Evidence |
| --- | --- | --- | --- | --- |
| Mac user | Person | — | Controls focus sessions and checks activity. | Observed: [src/main.rs:246–296](../../src/main.rs#L246-L296); [src/timer.rs:972–1004](../../src/timer.rs#L972-L1004); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| Poppo.app | Container | Rust | Runs as a menu bar app or a CLI command. | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:256–274](../../src/app.rs#L256-L274) |
| state.json | Container | JSON | Keeps settings, the current timer and past sessions. | Observed: [src/timer.rs:539–552](../../src/timer.rs#L539-L552); [src/store.rs:20–44](../../src/store.rs#L20-L44); [src/store.rs:157–184](../../src/store.rs#L157-L184) |
| Rex | Software system | — | Reports agent activity in local and remote panes. | Observed: [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |

## Scenario

Step order and scenario wording are authored by the agent and require review. Evidence below supports the referenced static interaction; it does not prove execution order.

| Step | From → To | Interaction | Relationship evidence |
| --- | --- | --- | --- |
| 1 | Poppo.app → Rex | Subscribe to pane events | Observed: [src/controls.rs:86–95](../../src/controls.rs#L86-L95); [src/controls.rs:137–146](../../src/controls.rs#L137-L146); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| 2 | Rex → Poppo.app | Report an agent launch | Observed: [src/rex/stream.rs:108–173](../../src/rex/stream.rs#L108-L173); [src/rex/stream.rs:300–332](../../src/rex/stream.rs#L300-L332); [src/rex/stream.rs:378–400](../../src/rex/stream.rs#L378-L400) |
| 3 | Poppo.app → state.json | If enabled and idle, save Focus and its origin | Observed: [src/store.rs:120–141](../../src/store.rs#L120-L141); [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| | | **Loop** During Focus | |
| 4 | Rex → Poppo.app | Report a status change | Observed: [src/rex/stream.rs:108–173](../../src/rex/stream.rs#L108-L173); [src/rex/stream.rs:300–332](../../src/rex/stream.rs#L300-L332); [src/rex/stream.rs:378–400](../../src/rex/stream.rs#L378-L400) |
| 5 | Poppo.app → state.json | Update working intervals | Observed: [src/store.rs:120–141](../../src/store.rs#L120-L141); [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| | | **End block** | |
| 6 | Mac user → Poppo.app | Finish and save the session | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| 7 | Poppo.app → state.json | Close intervals and save history | Observed: [src/store.rs:120–141](../../src/store.rs#L120-L141); [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |

## Your task

- **Find out what started Focus** → [What do the menu bar and CLI share?](storage.md)
