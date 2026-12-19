# Evidence

[All views](README.md)

Source digests cover the complete file. After a source changes, inspect the affected claim before replacing the citation with `cargo c4doc cite`.

| Claim | Status and references |
| --- | --- |
| Element: Poppo | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/timer.rs:233–276](../../src/timer.rs#L233-L276); [src/timer.rs:992–1034](../../src/timer.rs#L992-L1034) |
| Element: Mac user | Observed: [src/main.rs:282–346](../../src/main.rs#L282-L346); [src/timer/history.rs:123–217](../../src/timer/history.rs#L123-L217); [src/timer/workload.rs:26–100](../../src/timer/workload.rs#L26-L100); [src/timer/timeline.rs:28–55](../../src/timer/timeline.rs#L28-L55); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Element: Rex | Observed: [src/rex/stream.rs:217–238](../../src/rex/stream.rs#L217-L238); [src/rex/stream.rs:271–300](../../src/rex/stream.rs#L271-L300); [src/rex/stream.rs:304–322](../../src/rex/stream.rs#L304-L322) |
| Element: macOS | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
| Element: Poppo.app | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/app.rs:229–244](../../src/app.rs#L229-L244); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:288–306](../../src/app.rs#L288-L306); [src/app.rs:422–448](../../src/app.rs#L422-L448); [src/updates.rs:68–81](../../src/updates.rs#L68-L81); [src/updates.rs:162–173](../../src/updates.rs#L162-L173) |
| Element: state.json | Observed: [src/timer.rs:577–592](../../src/timer.rs#L577-L592); [src/timer/saved\_config.rs:1–50](../../src/timer/saved_config.rs#L1-L50); [src/timer/attention.rs:6–48](../../src/timer/attention.rs#L6-L48); [src/store.rs:25–53](../../src/store.rs#L25-L53); [src/store.rs:192–225](../../src/store.rs#L192-L225) |
| Element: poppo.jsonl | Observed: [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Controls the timer | Observed: [src/main.rs:124–134](../../src/main.rs#L124-L134); [src/main.rs:221–244](../../src/main.rs#L221-L244); [src/app.rs:229–244](../../src/app.rs#L229-L244); [src/controls.rs:62–74](../../src/controls.rs#L62-L74) |
| Relationship: Subscribes to pane events | Observed: [src/controls.rs:87–95](../../src/controls.rs#L87-L95); [src/controls.rs:145–154](../../src/controls.rs#L145-L154); [src/rex/stream.rs:217–238](../../src/rex/stream.rs#L217-L238); [src/rex/stream.rs:271–300](../../src/rex/stream.rs#L271-L300); [src/rex/stream.rs:304–322](../../src/rex/stream.rs#L304-L322) |
| Relationship: Streams agent launches and status changes | Observed: [src/rex/stream.rs:106–172](../../src/rex/stream.rs#L106-L172); [src/rex/stream.rs:298–325](../../src/rex/stream.rs#L298-L325); [src/rex/stream.rs:444–465](../../src/rex/stream.rs#L444-L465); [src/rex/stream.rs:66–104](../../src/rex/stream.rs#L66-L104); [src/rex/stream.rs:368–392](../../src/rex/stream.rs#L368-L392) |
| Relationship: Reads and saves sessions | Observed: [src/store.rs:144–165](../../src/store.rs#L144-L165); [src/timer/attention.rs:260–310](../../src/timer/attention.rs#L260-L310); [src/store/menu.rs:40–81](../../src/store/menu.rs#L40-L81); [src/store.rs:192–225](../../src/store.rs#L192-L225); [src/store.rs:113–139](../../src/store.rs#L113-L139); [src/timer.rs:643–661](../../src/timer.rs#L643-L661); [src/timer.rs:1036–1060](../../src/timer.rs#L1036-L1060); [src/timer/ongoing.rs:181–257](../../src/timer/ongoing.rs#L181-L257); [src/timer.rs:992–1034](../../src/timer.rs#L992-L1034); [src/timer.rs:233–276](../../src/timer.rs#L233-L276) |
| Relationship: Logs startup and failures | Observed: [src/app.rs:376–390](../../src/app.rs#L376-L390); [src/diagnostics.rs:15–55](../../src/diagnostics.rs#L15-L55) |
| Relationship: Manages launch at login | Observed: [src/login.rs:16–54](../../src/login.rs#L16-L54) |
