# Evidence

[All views](README.md)

Source digests cover the complete file. After a source changes, inspect the affected claim before replacing the citation with `cargo c4doc cite`.

| Claim | Status and references |
| --- | --- |
| Element: Poppo | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/timer.rs:198–240](../../src/timer.rs#L198-L240); [src/timer.rs:907–935](../../src/timer.rs#L907-L935) |
| Element: Mac user | Observed: [src/main.rs:246–296](../../src/main.rs#L246-L296); [src/timer.rs:972–1004](../../src/timer.rs#L972-L1004); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| Element: Rex | Observed: [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| Element: macOS | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
| Element: Poppo.app | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:256–274](../../src/app.rs#L256-L274) |
| Element: state.json | Observed: [src/timer.rs:539–552](../../src/timer.rs#L539-L552); [src/store.rs:20–44](../../src/store.rs#L20-L44); [src/store.rs:157–184](../../src/store.rs#L157-L184) |
| Element: poppo.jsonl | Observed: [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Controls the timer | Observed: [src/main.rs:101–111](../../src/main.rs#L101-L111); [src/main.rs:185–209](../../src/main.rs#L185-L209); [src/app.rs:180–198](../../src/app.rs#L180-L198); [src/controls.rs:61–74](../../src/controls.rs#L61-L74) |
| Relationship: Subscribes to pane events | Observed: [src/controls.rs:86–95](../../src/controls.rs#L86-L95); [src/controls.rs:137–146](../../src/controls.rs#L137-L146); [src/rex/stream.rs:219–241](../../src/rex/stream.rs#L219-L241); [src/rex/stream.rs:273–302](../../src/rex/stream.rs#L273-L302); [src/rex/stream.rs:306–329](../../src/rex/stream.rs#L306-L329) |
| Relationship: Streams agent launches and status changes | Observed: [src/rex/stream.rs:108–173](../../src/rex/stream.rs#L108-L173); [src/rex/stream.rs:300–332](../../src/rex/stream.rs#L300-L332); [src/rex/stream.rs:378–400](../../src/rex/stream.rs#L378-L400) |
| Relationship: Reads and saves sessions | Observed: [src/store.rs:120–141](../../src/store.rs#L120-L141); [src/store.rs:157–184](../../src/store.rs#L157-L184); [src/store.rs:104–118](../../src/store.rs#L104-L118); [src/timer.rs:600–618](../../src/timer.rs#L600-L618); [src/timer.rs:907–935](../../src/timer.rs#L907-L935); [src/timer.rs:198–240](../../src/timer.rs#L198-L240) |
| Relationship: Logs startup and failures | Observed: [src/app.rs:339–349](../../src/app.rs#L339-L349); [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Manages launch at login | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
