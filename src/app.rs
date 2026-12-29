use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use serde::Deserialize;
use serde_json::{Value, json};
use tao::{
    dpi::PhysicalPosition,
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    keyboard::Key as KeyboardKey,
    platform::macos::{ActivationPolicy, EventLoopExtMacOS},
    window::{Window, WindowBuilder},
};
use tray_icon::{
    MouseButton, MouseButtonState, Rect, TrayIconEvent,
    menu::{Menu, PredefinedMenuItem as Key, Submenu},
};
use wry::{WebView, WebViewBuilderExtDarwin};

mod appearance;
use crate::{
    controls::{Controls, DisplaySettings},
    page::{Page, PanelLayout},
    rex, store,
    timer::{Action, Config, Period},
    updates::{Status as UpdateStatus, Updates},
};
use appearance::Appearance;

enum Message {
    Click(Rect),
    Right,
    Input(String),
    Rex(Result<Value>),
    Jumped(Result<Value>),
    Round(Value),
    Sessions(rex::Sessions),
    Reload(Page),
}

fn report_period(value: &str) -> Result<Period> {
    if value.contains("-Q") {
        Period::quarter(value)
    } else {
        Period::date(value)
    }
    .map_err(anyhow::Error::msg)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Input {
    Ready,
    Layout {
        value: PanelLayout,
    },
    Display {
        value: DisplaySettings,
    },
    Hide,
    Settings,
    SettingsReady,
    Appearance {
        value: Appearance,
    },
    Login {
        enabled: bool,
    },
    LoginItems,
    Updates {
        enabled: bool,
    },
    CloseSettings,
    CopyHandoff,
    OpenEvidence {
        id: u64,
    },
    Quit,
    Earlier {
        before: i64,
        request: u64,
    },
    Round {
        started_ms: i64,
    },
    Copy {
        started_ms: Option<i64>,
        date: Option<String>,
    },
    Day {
        date: String,
    },
    Prepare {
        action: Action,
    },
    Timer {
        action: Action,
    },
    Rex {
        request: RexRequest,
    },
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum RexRequest {
    Sessions,
    Inbox { session: String },
    Focus { session: String, block: String },
}

impl RexRequest {
    fn execute(self) -> Result<Value> {
        Ok(match self {
            Self::Sessions => json!({"rex":rex::sessions()?}),
            Self::Inbox { session } => json!({"rex":rex::inbox(&session)?, "session":session}),
            Self::Focus { session, block } => {
                rex::show_pane(&session, &block)?;
                anyhow::ensure!(
                    Command::new("/usr/bin/open")
                        .args(["-a", "Rex"])
                        .status()?
                        .success(),
                    "Rex を表示できません"
                );
                json!({"focused":true})
            }
        })
    }
}

fn place(window: &Window, rect: Option<Rect>, width: f64) {
    if let Some(rect) = rect {
        let mut x = rect.position.x + f64::from(rect.size.width) / 2.0;
        let mut y = rect.position.y + f64::from(rect.size.height);
        for screen in window.available_monitors() {
            let origin = screen.position();
            let left = f64::from(origin.x);
            let right = left + f64::from(screen.size().width);
            let top = f64::from(origin.y);
            if (left..right).contains(&x)
                && (top..top + f64::from(screen.size().height)).contains(&y)
            {
                x = (x - width / 2.0).clamp(left + 8.0, (right - width - 8.0).max(left + 8.0));
                y += 4.0 * screen.scale_factor();
                break;
            }
        }
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
}

enum PanelOpen {
    Reopen,
    FromSettings,
}

// Menu-only use (including right-click start/pause) doesn't need WebKit.
// The page asks for its initial snapshot once its IPC handler is ready.
struct PageView {
    page: Page,
    web: Option<WebView>,
    proxy: EventLoopProxy<Message>,
    mtm: MainThreadMarker,
}

impl PageView {
    fn open(&mut self, window: &Window) -> Result<&WebView> {
        if self.web.is_none() {
            let page = self.page;
            let ipc = self.proxy.clone();
            let recover = ipc.clone();
            let web = page
                .builder()
                .with_on_web_content_process_terminate_handler(move || {
                    let _ = recover.send_event(Message::Reload(page));
                })
                .with_ipc_handler(move |request| {
                    let _ = ipc.send_event(Message::Input(request.body().clone()));
                })
                .build(window)?;
            page.style(&web, self.mtm);
            self.web = Some(web);
        }
        self.web.as_ref().context("WebKit unavailable")
    }
}

fn show(window: &Window, view: &WebView, rect: Option<Rect>) {
    place(window, rect, f64::from(window.outer_size().width));
    window.set_visible(true);
    window.set_focus();
    if view.focus().is_err() {
        crate::diagnostics::record("panel_focus_failed");
    }
}

fn show_panel(window: &Window, panel: &mut PageView, rect: Option<Rect>, reason: PanelOpen) {
    let Ok(view) = panel.open(window) else {
        crate::diagnostics::record("panel_open_failed");
        return;
    };
    let script = match reason {
        PanelOpen::Reopen => "window.panelOpened?.()",
        PanelOpen::FromSettings => "window.panelOpened?.('settings')",
    };
    if view.evaluate_script(script).is_err() {
        crate::diagnostics::record("panel_open_failed");
    }
    show(window, view, rect);
}

struct Preferences {
    view: PageView,
    window: Window,
    last: Option<Config>,
    updates: Option<Updates>,
    last_update: Option<UpdateStatus>,
}

impl Preferences {
    fn refresh_sessions(&self) {
        let sender = self.view.proxy.clone();
        thread::spawn(move || {
            if let Ok(list) = rex::sessions() {
                let _ = sender.send_event(Message::Sessions(list));
            }
        });
    }

    fn show_updates(&mut self) {
        let status = self
            .updates
            .as_ref()
            .map_or(UpdateStatus::Unavailable, Updates::status);
        if self.last_update != Some(status) {
            deliver(
                &self.view,
                Ok(json!({
                    "updates": status,
                    "version": env!("CARGO_PKG_VERSION"),
                    "build": option_env!("POPPO_BUILD_NUMBER"),
                })),
            );
            self.last_update = Some(status);
        }
    }

    fn login(&self, change: Option<bool>) {
        use crate::login::{self, Action};
        let result = match change {
            Some(true) => login::apply(Action::On),
            Some(false) => login::apply(Action::Off),
            None => Ok(login::status()),
        };
        let message = match result {
            Ok(status) => json!({"login":status}),
            Err(error) => json!({"login":login::status(),"loginError":error.to_string()}),
        };
        deliver(&self.view, Ok(message));
    }

    fn sync(&mut self, config: &Config) {
        if self.last.as_ref() != Some(config) {
            self.window
                .set_title(config.language.pick("Poppo の設定", "Poppo Settings"));
            deliver(&self.view, Ok(json!(config)));
            self.last = Some(config.clone());
        }
    }
}

fn refresh(
    reader: &mut store::MenuReader,
    controls: &mut Controls,
    preferences: &mut Preferences,
    action: Option<Action>,
) -> Result<Value> {
    let snapshot = reader.update(action)?.snapshot;
    sync_menu(controls, preferences, snapshot);
    panel_data(snapshot)
}

fn sync_menu(controls: &mut Controls, preferences: &mut Preferences, snapshot: &store::Snapshot) {
    preferences.sync(&snapshot.state.config);
    controls.sync(&snapshot.state, snapshot.now, snapshot.expired);
}

fn panel_data(snapshot: &store::Snapshot) -> Result<Value> {
    let state = &snapshot.state;
    let now = snapshot.now;
    let day = state.today(now)?;
    let timer = state.timer.as_ref().map(|t| {
        json!({
            "mode": t.mode, "task":t.task, "clock":t.clock(now),"started_ms":t.started_ms,"timeline":t.timeline,
            "quiet":t.quiet,"active":t.active(now),"remote_active":t.remote_active(now),"long":t.long_break,
            "paused":t.since_ms.is_none(),"elapsed":t.elapsed(now),"limit":t.limit_ms,"agents":t.agents
        })
    });
    Ok(
        json!({"timer":timer,"today":day,"date":crate::timer::local_date(now)?.to_string(),"now":now,"note":state.note,"more":state.history.len()>day.entries.len(),
            "selected":state.selection(),"minutes":state.focus_minutes(),
            "volume":state.sound_level(),"scope":state.scope(),"language":state.config.language,
            "config":state.config,"ongoing":state.ongoing,"attention":state.attention.handoff()}),
    )
}

fn earlier(reader: &store::MenuReader, before: i64, request: u64) -> Result<Value> {
    let state = reader.displayed()?;
    let entries: Vec<_> = state
        .history
        .iter()
        .rev()
        .filter(|e| e.ended_ms < before)
        .take(21)
        .collect();
    Ok(
        json!({"request":request,"earlier":&entries[..entries.len().min(20)],"more":entries.len()>20}),
    )
}

fn deliver(page: &PageView, reply: Result<Value>) {
    let Some(view) = &page.web else { return };
    let data = reply.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
    if view
        .evaluate_script(&format!("window.receive?.({data})"))
        .is_err()
    {
        crate::diagnostics::record("webview_update_failed");
    }
}

pub fn launch() -> Result<()> {
    // A CLI symlink points at the bundle executable. Ask Launch Services to
    // reuse the existing menu bar application when invoked through it.
    let executable = std::env::current_exe()?.canonicalize()?;
    if executable.ends_with("Contents/MacOS/poppo")
        && std::env::args_os()
            .next()
            .is_some_and(|p| !std::path::Path::new(&p).ends_with("Contents/MacOS/poppo"))
        && let Some(bundle) = executable.ancestors().nth(3)
    {
        anyhow::ensure!(
            Command::new("/usr/bin/open")
                .arg(bundle)
                .status()?
                .success(),
            "Cannot open Poppo"
        );
        return Ok(());
    }
    let mut event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let mtm = MainThreadMarker::new().context("Poppo requires the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    Appearance::load().apply(&app);
    let window = WindowBuilder::new()
        .with_title("Poppo")
        .with_decorations(false)
        .with_resizable(false)
        .with_visible(false)
        .with_always_on_top(true)
        .with_inner_size(Page::Panel.size())
        .build(&event_loop)?;
    let menu = Menu::with_items(&[&Submenu::with_items("Poppo", true, &[&Key::quit(None)])?])?;
    menu.init_for_nsapp();
    let mut status_item = None;
    let clicks = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            rect,
            button,
            button_state: MouseButtonState::Down,
            ..
        } = event
        {
            let message = match button {
                MouseButton::Left => Message::Click(rect),
                MouseButton::Right => Message::Right,
                _ => return,
            };
            let _ = clicks.send_event(message);
        }
    }));
    let webview = |page| PageView {
        page,
        web: None,
        proxy: event_loop.create_proxy(),
        mtm,
    };
    let mut view = webview(Page::Panel);
    let settings_window = WindowBuilder::new()
        .with_title("Poppo の設定")
        .with_visible(false)
        .with_resizable(false)
        .with_inner_size(Page::Settings.size())
        .build(&event_loop)?;
    let mut preferences = Preferences {
        view: webview(Page::Settings),
        window: settings_window,
        last: None,
        updates: Updates::start(mtm)
            .inspect_err(|_| crate::diagnostics::record("updates_unavailable"))
            .ok(),
        last_update: None,
    };
    let proxy = event_loop.create_proxy();
    let mut reader = store::MenuReader::new()?;
    let mut next = Instant::now();
    let mut next_inbox = next + Duration::from_secs(15);
    let mut busy = false;
    let mut checking_round = false;
    let mut blur = None;
    event_loop.run(move |event, _, control| {
        let _menu = &menu;
        // AppKit requires an active run loop and the event handlers must already be installed.
        if status_item.is_none() {
            match Controls::new() {
                Ok(item) => {
                    crate::diagnostics::record("app_started");
                    status_item = Some(item);
                }
                Err(_) => {
                    crate::diagnostics::record("menu_bar_failed");
                    *control = ControlFlow::Exit;
                    return;
                }
            }
        }
        let Some(ref mut item) = status_item else {
            return;
        };
        let controls = item;
        // AppKit can briefly resign key status while a menu opens. Only
        // dismiss a window if it stays unfocused past the handoff.
        let window_for = |id| {
            if id == window.id() {
                &window
            } else {
                &preferences.window
            }
        };
        if let Some((id, deadline)) = blur
            && Instant::now() >= deadline
        {
            if !window_for(id).is_focused() || !app.isActive() {
                window_for(id).set_visible(false);
            }
            blur = None;
        }
        // A quick open/close or timer operation can occur between two polls.
        if matches!(&event, Event::Reopen { .. } | Event::UserEvent(
            Message::Click(_) | Message::Right | Message::Input(_)
        )) && let Some(updates) = &mut preferences.updates {
            updates.interrupt();
        }
        let mut dismiss = None;
        match event {
            Event::LoopDestroyed => controls.shutdown(),
            Event::NewEvents(_) if Instant::now() >= next => {
                next = Instant::now() + Duration::from_secs(1);
                let visible = window.is_visible();
                let settings_visible = preferences.window.is_visible();
                // An accessory app can deactivate without a window resigning key.
                if blur.is_none() && (visible || settings_visible) && !app.isActive() {
                    let open = if visible { &window } else { &preferences.window };
                    blur = Some((open.id(), Instant::now() + Duration::from_millis(200)));
                }
                let idle = match reader.poll() {
                    Ok(update) => {
                        sync_menu(controls, &mut preferences, update.snapshot);
                        if view.web.is_some() && update.needs_panel(visible) {
                            deliver(&view, panel_data(update.snapshot));
                        }
                        !visible && !settings_visible && update.snapshot.state.timer.is_none()
                    }
                    Err(error) => {
                        if visible {
                            deliver(&view, Err(error));
                        }
                        false
                    }
                };
                if let Some(updates) = &mut preferences.updates {
                    updates.tick(idle);
                }
                if settings_visible {
                    preferences.show_updates();
                }
                if !visible {
                    next_inbox = Instant::now() + Duration::from_secs(15);
                } else if Instant::now() >= next_inbox {
                    next_inbox = Instant::now() + Duration::from_secs(15);
                    if let Some(web) = &view.web
                        && web.evaluate_script("window.refreshVisibleInbox?.()").is_err() {
                        crate::diagnostics::record("inbox_refresh_failed");
                    }
                }
            }
            Event::WindowEvent {
                window_id, event, ..
            } => {
                let target = window_for(window_id);
                match event {
                    WindowEvent::Focused(false) if target.is_visible() => {
                        blur = Some((window_id, Instant::now() + Duration::from_millis(150)));
                    }
                    WindowEvent::Focused(true) if blur.is_some_and(|(id, _)| id == window_id) => {
                        blur = None
                    }
                    WindowEvent::CloseRequested => dismiss = Some(window_id),
                    // The panel handles Escape in WebKit so its history
                    // dialog can close without also dismissing the panel.
                    WindowEvent::KeyboardInput { event, .. }
                        if window_id == preferences.window.id()
                            && event.state == ElementState::Pressed
                            && event.logical_key == KeyboardKey::Escape =>
                    {
                        dismiss = Some(window_id)
                    }
                    _ => {}
                }
            }
            Event::UserEvent(Message::Sessions(list)) => {
                deliver(&preferences.view, Ok(json!(list)));
            }
            Event::UserEvent(Message::Reload(page)) => {
                let web = match page {
                    Page::Panel => &view,
                    Page::Settings => &preferences.view,
                };
                if let Some(web) = &web.web && web.load_url(page.url()).is_err() {
                    crate::diagnostics::record("webview_reload_failed");
                }
            }
            Event::Reopen { .. } => {
                deliver(&view, refresh(&mut reader, controls, &mut preferences, None));
                show_panel(&window, &mut view, controls.tray.rect(), PanelOpen::Reopen);
            }
            Event::UserEvent(Message::Right) => {
                let action = controls.right_click();
                let reply = refresh(&mut reader, controls, &mut preferences, Some(action));
                if reply.is_err() {
                    show_panel(&window, &mut view, controls.tray.rect(), PanelOpen::Reopen);
                }
                deliver(&view, reply);
            }
            Event::UserEvent(Message::Click(rect)) => {
                if window.is_visible() {
                    window.set_visible(false);
                } else {
                    deliver(&view, refresh(&mut reader, controls, &mut preferences, None));
                    show_panel(&window, &mut view, Some(rect), PanelOpen::Reopen);
                }
            }
            Event::UserEvent(Message::Rex(reply)) => {
                busy = false;
                deliver(
                    &view,
                    Ok(reply.unwrap_or_else(|e| json!({"rexError":format!("{e:#}")}))),
                );
            }
            Event::UserEvent(Message::Round(report)) => {
                checking_round = false;
                deliver(&view, Ok(json!({"round":report})));
            }
            Event::UserEvent(Message::Jumped(reply)) => {
                deliver(&view, Ok(reply.unwrap_or_else(|e| {
                    json!({"focusError":format!("{e:#}"),"focusErrorEn":
                        if e.chain().any(|cause|cause.to_string().to_lowercase().contains("remote control")){
                            e.root_cause().to_string()
                        }else{
                            "Cannot open this pane. Check that the session and pane still exist in Rex.".to_owned()
                        }})
                })));
            }
            Event::UserEvent(Message::Input(raw)) => match serde_json::from_str::<Input>(&raw) {
                Ok(Input::Ready) => {
                    deliver(&view, Ok(json!({"timerStyle":controls.display.timer_style})));
                    deliver(&view, refresh(&mut reader, controls, &mut preferences, None));
                }
                Ok(Input::Layout { value }) => {
                    // AppKit may still report the old frame until the next event.
                    let size = value.size();
                    window.set_inner_size(size);
                    place(&window, controls.tray.rect(), size.width * window.scale_factor());
                }
                Ok(Input::SettingsReady) => {
                    deliver(&preferences.view, Ok(json!({"appearance":Appearance::load(),"display":controls.display})));
                    preferences.last = None;
                    deliver(&view, refresh(&mut reader, controls, &mut preferences, None));
                    preferences.last_update = None;
                    preferences.show_updates();
                    if preferences.window.is_visible() {
                        preferences.login(None);
                        preferences.refresh_sessions();
                    }
                }
                Ok(Input::Appearance { value }) => value.save(&app),
                Ok(Input::Display { value }) => {
                    value.save();
                    if value.timer_style != controls.display.timer_style {
                        deliver(&view, Ok(json!({"timerStyle":value.timer_style})));
                    }
                    controls.display = value;
                    if let Ok(state) = reader.displayed() {
                        controls.update_menu(state, jiff::Timestamp::now().as_millisecond());
                    }
                }
                Ok(Input::Login { enabled }) => preferences.login(Some(enabled)),
                Ok(Input::LoginItems) => crate::login::open_settings(),
                Ok(Input::Updates { enabled }) => {
                    if let Some(updates) = &mut preferences.updates {
                        updates.set_enabled(enabled);
                    }
                    preferences.last_update = None;
                    preferences.show_updates();
                }
                Ok(Input::Settings) => {
                    let loaded = preferences.view.web.is_some();
                    match preferences.view.open(&preferences.window) {
                        Ok(web) => {
                            window.set_visible(false);
                            show(&preferences.window, web, controls.tray.rect());
                            if loaded {
                                preferences.login(None);
                                preferences.show_updates();
                                preferences.refresh_sessions();
                            }
                        }
                        Err(error) => deliver(&view, Err(error)),
                    }
                }
                Ok(Input::CloseSettings) => dismiss = Some(preferences.window.id()),
                Ok(Input::Hide) => dismiss = Some(window.id()),
                Ok(Input::Earlier { before, request }) => {
                    let reply = earlier(&reader, before, request)
                        .unwrap_or_else(|error| json!({"request":request,"error":error.to_string()}));
                    deliver(&view, Ok(reply));
                }
                Ok(Input::Round { started_ms }) => {
                    if checking_round {
                        deliver(&view, Ok(json!({"round":{"started_ms":started_ms,"error":true}})));
                    } else {
                        checking_round = true;
                        let sender = proxy.clone();
                        thread::spawn(move || {
                            let reply = match rex::round_inbox(rex::Round::Started(started_ms)) {
                                Ok(report) => json!(report),
                                Err(_) => json!({"started_ms":started_ms,"error":true}),
                            };
                            let _ = sender.send_event(Message::Round(reply));
                        });
                    }
                }
                Ok(Input::Day{date})=>{
                    let result=report_period(&date).and_then(|period|{
                        let state=reader.displayed()?;
                        Ok(json!({"reportDate":date,"day":state.report(period)?}))
                    });
                    deliver(&view,Ok(result.unwrap_or_else(|error|json!({"reportDate":date,"error":error.to_string()}))));
                }
                Ok(Input::Copy { started_ms,date }) => {
                    let result=date.as_deref().map(report_period).transpose()
                        .and_then(|date|crate::markdown::copy(started_ms,date));
                    deliver(&view,Ok(json!({"copied":result.is_ok()})));
                }
                Ok(Input::CopyHandoff) => {
                    let result=reader.displayed().and_then(crate::markdown::copy_handoff);
                    deliver(&view,Ok(json!({"copied":result.is_ok()})));
                }
                Ok(Input::OpenEvidence { id }) => {
                    let result=reader.displayed().and_then(|state|{
                        let url=state.attention.reviews.iter().find(|r|r.id==id)
                            .and_then(|r|r.evidence.as_deref())
                            .filter(|url|crate::timer::valid_link(url))
                            .context("Link unavailable")?;
                        Command::new("/usr/bin/open").arg(url).spawn()?;
                        Ok(())
                    });
                    if let Err(error)=result {deliver(&view,Err(error));}
                }
                Ok(Input::Prepare { action }) => controls.planned = Some(action),
                Ok(Input::Quit) => {
                    *control = ControlFlow::Exit;
                    return;
                }
                Ok(Input::Timer { action }) => {
                    let reply = refresh(&mut reader, controls, &mut preferences, Some(action));
                    if preferences.window.is_visible()
                        && let Err(e) = &reply
                    {
                        deliver(&preferences.view, Ok(json!({"error":e.to_string()})));
                    }
                    deliver(&view, reply);
                }
                // A user click must not wait behind an automatic inbox refresh.
                Ok(Input::Rex { request:request @ RexRequest::Focus { .. } }) => {
                    let sender = proxy.clone();
                    thread::spawn(move || {
                        let _ = sender.send_event(Message::Jumped(request.execute()));
                    });
                }
                Ok(Input::Rex { request }) if !busy => {
                    busy = true;
                    let sender = proxy.clone();
                    thread::spawn(move || {
                        let _ = sender.send_event(Message::Rex(request.execute()));
                    });
                }
                Ok(Input::Rex { .. }) => {}
                Err(e) => deliver(&view, Err(e.into())),
            },
            _ => {}
        }
        // Escape may arrive through both WebKit and the native window. A
        // focus loss above dismisses silently so other apps keep focus.
        if let Some(id) = dismiss {
            if id == preferences.window.id() && preferences.window.is_visible() {
                preferences.window.set_visible(false);
                blur = None;
                deliver(&view, refresh(&mut reader, controls, &mut preferences, None));
                show_panel(&window, &mut view, None, PanelOpen::FromSettings);
            } else if id == window.id() {
                window.set_visible(false);
            }
        }
        *control = ControlFlow::WaitUntil(blur.map_or(next, |(_, at)| at.min(next)));
    })
}
