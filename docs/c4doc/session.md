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
    n_user->>n_app: End early
    n_app->>n_state: Close intervals and save history
```

## Reading notes

Run poppo report --date YYYY-MM-DD for the local day the session ended. Look for Rex launch when an agent process started, or Working detected when an agent entered Working in an existing pane. Repeated progress for that turn does not start another timer. If the entry has no saved origin, the report cannot tell you what started it.

This sequence follows a successful launch and an early finish. Rex streams events after Poppo subscribes. Under the file lock, Poppo settles expired timers before checking the tracked session and auto-start setting. A timer still running or paused stays in place. A timestamped Working report cannot start another round if it was issued at or before the last session ended. The command poppo stop saves elapsed time without marking the round complete.

With Wait for activity after breaks on, Focus starts at the first observation of tracked Working activity after the break. Poppo keeps unresolved requests and completions in state.json. Use poppo handoff to review them.  The app also scans panes periodically. A late scan can add a previously unseen agent without replacing newer status information.

## Elements

| Name | Kind | Technology | Responsibility | Evidence |
| --- | --- | --- | --- | --- |
| Mac user | Person | — | Controls focus sessions and checks activity. | Observed: [src/main.rs:282–346](../../src/main.rs#L282-L346); [src/timer/history.rs:123–217](../../src/timer/history.rs#L123-L217); [src/timer/workload.rs:26–100](../../src/timer/workload.rs#L26-L100); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Poppo.app | Container | Rust | Runs as a menu bar app or a CLI command. | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/app.rs:280–294](../../src/app.rs#L280-L294); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:340–358](../../src/app.rs#L340-L358); [src/app.rs:467–493](../../src/app.rs#L467-L493); [src/updates.rs:68–81](../../src/updates.rs#L68-L81); [src/updates.rs:162–173](../../src/updates.rs#L162-L173) |
| state.json | Container | JSON | Keeps settings, the timer, past sessions, pending requests and unreviewed work. | Observed: [src/timer.rs:577–592](../../src/timer.rs#L577-L592); [src/timer/saved\_config.rs:1–50](../../src/timer/saved_config.rs#L1-L50); [src/timer/attention.rs:6–48](../../src/timer/attention.rs#L6-L48); [src/store.rs:25–53](../../src/store.rs#L25-L53); [src/store.rs:199–241](../../src/store.rs#L199-L241) |
| Rex | Software system | — | Reports agent activity in local and remote panes. | Observed: [src/rex/stream.rs:247–275](../../src/rex/stream.rs#L247-L275); [src/rex/stream.rs:311–343](../../src/rex/stream.rs#L311-L343); [src/rex/stream.rs:352–386](../../src/rex/stream.rs#L352-L386) |

## Scenario

Step order and scenario wording are authored by the agent and require review. Evidence below supports the referenced static interaction; it does not prove execution order.

| Step | From → To | Interaction | Relationship evidence |
| --- | --- | --- | --- |
| 1 | Poppo.app → Rex | Subscribe to pane events | Observed: [src/controls.rs:87–95](../../src/controls.rs#L87-L95); [src/controls.rs:145–154](../../src/controls.rs#L145-L154); [src/rex/stream.rs:247–275](../../src/rex/stream.rs#L247-L275); [src/rex/stream.rs:311–343](../../src/rex/stream.rs#L311-L343); [src/rex/stream.rs:352–386](../../src/rex/stream.rs#L352-L386) |
| 2 | Rex → Poppo.app | Report an agent launch | Observed: [src/rex/stream.rs:106–172](../../src/rex/stream.rs#L106-L172); [src/rex/stream.rs:354–389](../../src/rex/stream.rs#L354-L389); [src/rex/stream.rs:514–535](../../src/rex/stream.rs#L514-L535); [src/rex/stream.rs:66–104](../../src/rex/stream.rs#L66-L104); [src/rex/stream.rs:432–461](../../src/rex/stream.rs#L432-L461) |
| 3 | Poppo.app → state.json | If enabled and idle, save Focus and its origin | Observed: [src/store.rs:148–169](../../src/store.rs#L148-L169); [src/timer/attention.rs:273–323](../../src/timer/attention.rs#L273-L323); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:199–241](../../src/store.rs#L199-L241); [src/store.rs:117–143](../../src/store.rs#L117-L143); [src/timer.rs:643–661](../../src/timer.rs#L643-L661); [src/timer.rs:1043–1067](../../src/timer.rs#L1043-L1067); [src/timer/ongoing.rs:188–270](../../src/timer/ongoing.rs#L188-L270); [src/timer.rs:999–1041](../../src/timer.rs#L999-L1041); [src/timer.rs:233–276](../../src/timer.rs#L233-L276) |
| | | **Loop** During Focus | |
| 4 | Rex → Poppo.app | Report a status change | Observed: [src/rex/stream.rs:106–172](../../src/rex/stream.rs#L106-L172); [src/rex/stream.rs:354–389](../../src/rex/stream.rs#L354-L389); [src/rex/stream.rs:514–535](../../src/rex/stream.rs#L514-L535); [src/rex/stream.rs:66–104](../../src/rex/stream.rs#L66-L104); [src/rex/stream.rs:432–461](../../src/rex/stream.rs#L432-L461) |
| 5 | Poppo.app → state.json | Update working intervals | Observed: [src/store.rs:148–169](../../src/store.rs#L148-L169); [src/timer/attention.rs:273–323](../../src/timer/attention.rs#L273-L323); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:199–241](../../src/store.rs#L199-L241); [src/store.rs:117–143](../../src/store.rs#L117-L143); [src/timer.rs:643–661](../../src/timer.rs#L643-L661); [src/timer.rs:1043–1067](../../src/timer.rs#L1043-L1067); [src/timer/ongoing.rs:188–270](../../src/timer/ongoing.rs#L188-L270); [src/timer.rs:999–1041](../../src/timer.rs#L999-L1041); [src/timer.rs:233–276](../../src/timer.rs#L233-L276) |
| | | **End block** | |
| 6 | Mac user → Poppo.app | End early | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:280–294](../../src/app.rs#L280-L294); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| 7 | Poppo.app → state.json | Close intervals and save history | Observed: [src/store.rs:148–169](../../src/store.rs#L148-L169); [src/timer/attention.rs:273–323](../../src/timer/attention.rs#L273-L323); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:199–241](../../src/store.rs#L199-L241); [src/store.rs:117–143](../../src/store.rs#L117-L143); [src/timer.rs:643–661](../../src/timer.rs#L643-L661); [src/timer.rs:1043–1067](../../src/timer.rs#L1043-L1067); [src/timer/ongoing.rs:188–270](../../src/timer/ongoing.rs#L188-L270); [src/timer.rs:999–1041](../../src/timer.rs#L999-L1041); [src/timer.rs:233–276](../../src/timer.rs#L233-L276) |

## Your task

- **Find out what started Focus** → [What do the menu bar and CLI share?](storage.md)
