# Evidence

[All views](README.md)

Source digests cover the complete file. After a source changes, inspect the affected claim before replacing the citation with `cargo c4doc cite`.

| Claim | Status and references |
| --- | --- |
| Element: Poppo | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/timer.rs:233–276](../../src/timer.rs#L233-L276); [src/timer.rs:999–1041](../../src/timer.rs#L999-L1041) |
| Element: Mac user | Observed: [src/main.rs:282–346](../../src/main.rs#L282-L346); [src/timer/history.rs:123–217](../../src/timer/history.rs#L123-L217); [src/timer/workload.rs:26–100](../../src/timer/workload.rs#L26-L100); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Element: Rex | Observed: [src/rex/stream.rs:247–275](../../src/rex/stream.rs#L247-L275); [src/rex/stream.rs:311–343](../../src/rex/stream.rs#L311-L343); [src/rex/stream.rs:352–386](../../src/rex/stream.rs#L352-L386) |
| Element: macOS | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
| Element: Poppo.app | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/app.rs:280–294](../../src/app.rs#L280-L294); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:340–358](../../src/app.rs#L340-L358); [src/app.rs:467–493](../../src/app.rs#L467-L493); [src/updates.rs:68–81](../../src/updates.rs#L68-L81); [src/updates.rs:162–173](../../src/updates.rs#L162-L173) |
| Element: state.json | Observed: [src/timer.rs:577–592](../../src/timer.rs#L577-L592); [src/timer/saved\_config.rs:1–50](../../src/timer/saved_config.rs#L1-L50); [src/timer/attention.rs:6–48](../../src/timer/attention.rs#L6-L48); [src/store.rs:25–53](../../src/store.rs#L25-L53); [src/store.rs:199–241](../../src/store.rs#L199-L241) |
| Element: poppo.jsonl | Observed: [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Controls the timer | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:280–294](../../src/app.rs#L280-L294); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Relationship: Subscribes to pane events | Observed: [src/controls.rs:87–95](../../src/controls.rs#L87-L95); [src/controls.rs:145–154](../../src/controls.rs#L145-L154); [src/rex/stream.rs:247–275](../../src/rex/stream.rs#L247-L275); [src/rex/stream.rs:311–343](../../src/rex/stream.rs#L311-L343); [src/rex/stream.rs:352–386](../../src/rex/stream.rs#L352-L386) |
| Relationship: Streams agent launches and status changes | Observed: [src/rex/stream.rs:106–172](../../src/rex/stream.rs#L106-L172); [src/rex/stream.rs:354–389](../../src/rex/stream.rs#L354-L389); [src/rex/stream.rs:514–535](../../src/rex/stream.rs#L514-L535); [src/rex/stream.rs:66–104](../../src/rex/stream.rs#L66-L104); [src/rex/stream.rs:432–461](../../src/rex/stream.rs#L432-L461) |
| Relationship: Reads and saves sessions | Observed: [src/store.rs:148–169](../../src/store.rs#L148-L169); [src/timer/attention.rs:273–323](../../src/timer/attention.rs#L273-L323); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:199–241](../../src/store.rs#L199-L241); [src/store.rs:117–143](../../src/store.rs#L117-L143); [src/timer.rs:643–661](../../src/timer.rs#L643-L661); [src/timer.rs:1043–1067](../../src/timer.rs#L1043-L1067); [src/timer/ongoing.rs:188–270](../../src/timer/ongoing.rs#L188-L270); [src/timer.rs:999–1041](../../src/timer.rs#L999-L1041); [src/timer.rs:233–276](../../src/timer.rs#L233-L276) |
| Relationship: Logs startup and failures | Observed: [src/app.rs:421–436](../../src/app.rs#L421-L436); [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Manages launch at login | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
