# Evidence

[All views](README.md)

Source digests cover the complete file. After a source changes, inspect the affected claim before replacing the citation with `cargo c4doc cite`.

| Claim | Status and references |
| --- | --- |
| Element: Poppo | Observed: [src/main.rs:103–113](../../src/main.rs#L103-L113); [src/timer.rs:198–240](../../src/timer.rs#L198-L240); [src/timer.rs:907–935](../../src/timer.rs#L907-L935) |
| Element: Mac user | Observed: [src/main.rs:248–298](../../src/main.rs#L248-L298); [src/timer.rs:971–1004](../../src/timer.rs#L971-L1004); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Element: Rex | Observed: [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| Element: macOS | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
| Element: Poppo.app | Observed: [src/main.rs:103–113](../../src/main.rs#L103-L113); [src/app.rs:203–217](../../src/app.rs#L203-L217); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/app.rs:262–280](../../src/app.rs#L262-L280); [src/app.rs:395–421](../../src/app.rs#L395-L421); [src/updates.rs:68–81](../../src/updates.rs#L68-L81); [src/updates.rs:162–173](../../src/updates.rs#L162-L173) |
| Element: state.json | Observed: [src/timer.rs:539–552](../../src/timer.rs#L539-L552); [src/store.rs:25–53](../../src/store.rs#L25-L53); [src/store.rs:177–210](../../src/store.rs#L177-L210) |
| Element: poppo.jsonl | Observed: [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Controls the timer | Observed: [src/main.rs:103–113](../../src/main.rs#L103-L113); [src/main.rs:189–211](../../src/main.rs#L189-L211); [src/app.rs:203–217](../../src/app.rs#L203-L217); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Relationship: Subscribes to pane events | Observed: [src/controls.rs:87–95](../../src/controls.rs#L87-L95); [src/controls.rs:145–154](../../src/controls.rs#L145-L154); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| Relationship: Streams agent launches and status changes | Observed: [src/rex/stream.rs:108–173](../../src/rex/stream.rs#L108-L173); [src/rex/stream.rs:300–332](../../src/rex/stream.rs#L300-L332); [src/rex/stream.rs:378–400](../../src/rex/stream.rs#L378-L400) |
| Relationship: Reads and saves sessions | Observed: [src/store.rs:129–150](../../src/store.rs#L129-L150); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:177–210](../../src/store.rs#L177-L210); [src/store.rs:113–127](../../src/store.rs#L113-L127); [src/timer.rs:601–618](../../src/timer.rs#L601-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| Relationship: Logs startup and failures | Observed: [src/app.rs:350–364](../../src/app.rs#L350-L364); [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Manages launch at login | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
