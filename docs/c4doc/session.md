# How does a Rex launch become a history entry?

[All views](README.md) · [Diagram source](session.mmd) · [Evidence](evidence.md)

With auto-start enabled, an agent launch in a tracked session can start Focus when the timer is idle.

- Kind: Dynamic
- Scope: Poppo

```mermaid
---
title: "Dynamic: Poppo — How does a Rex launch become a history entry?"
---
sequenceDiagram
    accTitle: Dynamic: Poppo — How does a Rex launch become a history entry#63;
    autonumber
    actor n_user as Mac user [Person / Observed]
    participant n_app as Poppo.app [Container / Observed]
    participant n_state as state.json [Container / Observed]
    participant n_rex as Rex [Software system / Observed]
    Note over n_user,n_rex: Legend: Solid arrows: interactions<br/>Dashed arrows: responses<br/>Observed: cited source, not semantic proof<br/>Inferred: assumption requiring review<br/>Relationship evidence does not prove execution order
    n_app->>n_rex: Listen for launches and status changes [Relationship evidence: Observed]
    n_rex-->>n_app: Report a new agent in a tracked pane [Relationship evidence: Observed]
    n_app->>n_state: Check settings and timer under lock#44; then save Focus and its origin [Relationship evidence: Observed]
    loop While work is observed during Focus
    n_rex-->>n_app: Report a pane status change [Relationship evidence: Observed]
    n_app->>n_state: Update the agent’s working intervals [Relationship evidence: Observed]
    end
    n_user->>n_app: Finish and save the session [Relationship evidence: Observed]
    n_app->>n_state: Close open intervals and append the session to history [Relationship evidence: Observed]
```

## Reading notes

This example follows a successful launch and an early finish. The same guard leaves a paused or running timer alone. The CLI command poppo stop saves elapsed time without marking the round complete.

The app also scans panes periodically. A late scan can add a previously unseen agent without replacing newer status information.

## Elements

| Name | Kind | Technology | Responsibility | Evidence |
| --- | --- | --- | --- | --- |
| Mac user | Person | — | Controls focus sessions and checks activity. | Observed: [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| Poppo.app | Container | Rust | Runs as a menu bar app or a CLI command. | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:256–274](../../src/app.rs#L256-L274) |
| state.json | Container | JSON | Keeps settings, the current timer and past sessions. | Observed: [src/timer.rs:539–552](../../src/timer.rs#L539-L552); [src/store.rs:20–44](../../src/store.rs#L20-L44); [src/store.rs:157–184](../../src/store.rs#L157-L184) |
| Rex | Software system | — | Reports agent activity in local and remote panes. | Observed: [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |

## Scenario

Step order and scenario wording are authored by the agent and require review. Evidence below supports the referenced static interaction; it does not prove execution order.

| Step | From → To | Interaction | Relationship evidence |
| --- | --- | --- | --- |
| 1 | Poppo.app → Rex | Listen for launches and status changes | Observed: [src/controls.rs:86–95](../../src/controls.rs#L86-L95); [src/controls.rs:137–146](../../src/controls.rs#L137-L146); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| 2 | Rex → Poppo.app | Report a new agent in a tracked pane | Observed: [src/controls.rs:86–95](../../src/controls.rs#L86-L95); [src/controls.rs:137–146](../../src/controls.rs#L137-L146); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| 3 | Poppo.app → state.json | Check settings and timer under lock, then save Focus and its origin | Observed: [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| | | **Loop** While work is observed during Focus | |
| 4 | Rex → Poppo.app | Report a pane status change | Observed: [src/controls.rs:86–95](../../src/controls.rs#L86-L95); [src/controls.rs:137–146](../../src/controls.rs#L137-L146); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| 5 | Poppo.app → state.json | Update the agent’s working intervals | Observed: [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| | | **End block** | |
| 6 | Mac user → Poppo.app | Finish and save the session | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| 7 | Poppo.app → state.json | Close open intervals and append the session to history | Observed: [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
