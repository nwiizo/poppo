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
    dpi::{LogicalSize, PhysicalPosition},
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    keyboard::Key as KeyboardKey,
    platform::macos::{ActivationPolicy, EventLoopExtMacOS},
    window::{Window, WindowBuilder},
};
use tray_icon::{
    MouseButton, MouseButtonState, Rect, TrayIconEvent,
    menu::{Menu, PredefinedMenuItem as Key, Submenu},
};
use wry::{WebView, WebViewBuilderExtDarwin};

use crate::{
    controls::Controls,
    page::Page,
    rex, store,
    timer::{Action, Config, Mode},
};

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

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Input {
    Ready,
    Layout {
        history: bool,
    },
    Hide,
    Settings,
    SettingsReady,
    Login {
        enabled: bool,
    },
    LoginItems,
    CloseSettings,
    Quit,
    Earlier {
        before: i64,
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

const COMPACT: LogicalSize<f64> = LogicalSize::new(340.0, 392.0);
const HISTORY: LogicalSize<f64> = LogicalSize::new(568.0, 548.0);

fn place(window: &Window, rect: Option<Rect>) {
    if let Some(rect) = rect {
        let mut x = rect.position.x + f64::from(rect.size.width) / 2.0;
        let mut y = rect.position.y + f64::from(rect.size.height);
        let width = f64::from(window.outer_size().width);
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

fn show(window: &Window, view: &WebView, rect: Option<Rect>) {
    place(window, rect);
    window.set_visible(true);
    window.set_focus();
    if view.evaluate_script("window.panelOpened?.()").is_err() {
        crate::diagnostics::record("panel_open_failed");
    }
    if view.focus().is_err() {
        crate::diagnostics::record("panel_focus_failed");
    }
}

struct Preferences {
    view: WebView,
    window: Window,
    last: Option<Config>,
}

impl Preferences {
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
    controls: &mut Controls,
    preferences: &mut Preferences,
    action: Option<Action>,
) -> Result<Value> {
    let store::Snapshot {
        state,
        now,
        expired,
    } = store::update(action)?;
    preferences.sync(&state.config);
    let mut title = match &state.timer {
        Some(t) => format!(
            "{} {}",
            if t.since_ms.is_none() {
                state.config.language.pick("中断", "Pause")
            } else {
                match t.mode {
                    Mode::Review => state.config.language.pick("確認", "Review"),
                    other => other.label(state.config.language),
                }
            },
            t.clock(now)
        ),
        None => controls.idle_title(&state),
    };
    if state.scope() != "off"
        && let Some(t) = &state.timer
        && t.tracking_since(now).is_some()
    {
        match t.active(now) {
            Some(n) if !t.agents.unavailable_hosts.is_empty() => title.push_str(&format!(" ×{n}+")),
            Some(n) => title.push_str(&format!(" ×{n}")),
            None => title.push_str(" ×–"),
        }
    }
    controls.tray.set_title(Some(title));
    let day = state.today(now)?;
    controls.sync(&state, now, expired);
    let timer = state.timer.as_ref().map(|t| {
        json!({
            "mode": t.mode, "task":t.task, "clock":t.clock(now),"started_ms":t.started_ms,"timeline":t.timeline,
            "active":t.active(now),"remote_active":t.remote_active(now),"long":t.long_break,
            "paused":t.since_ms.is_none(),"elapsed":t.elapsed(now),"limit":t.limit_ms,"agents":t.agents
        })
    });
    Ok(
        json!({"timer":timer,"today":day,"date":crate::timer::local_date(now)?.to_string(),"now":now,"note":state.note,"more":state.history.len()>day.entries.len(),
            "selected":state.selection(),"minutes":state.focus_minutes(),
            "volume":state.sound_level(),"scope":state.scope(),"language":state.config.language,
            "config":state.config,"ongoing":state.ongoing}),
    )
}

fn earlier(before: i64) -> Result<Value> {
    let state = store::update(None)?.state;
    let entries: Vec<_> = state
        .history
        .iter()
        .rev()
        .filter(|e| e.ended_ms < before)
        .take(21)
        .collect();
    Ok(json!({"earlier":&entries[..entries.len().min(20)],"more":entries.len()>20}))
}

fn deliver(view: &WebView, reply: Result<Value>) {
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
    let app = NSApplication::sharedApplication(
        MainThreadMarker::new().context("Poppo requires the main thread")?,
    );
    let window = WindowBuilder::new()
        .with_title("Poppo")
        .with_decorations(false)
        .with_resizable(false)
        .with_visible(false)
        .with_always_on_top(true)
        .with_inner_size(COMPACT)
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
    let webview = |host: &Window, page: Page| {
        let ipc = event_loop.create_proxy();
        let recover = ipc.clone();
        page.builder()
            .with_on_web_content_process_terminate_handler(move || {
                let _ = recover.send_event(Message::Reload(page));
            })
            .with_ipc_handler(move |request| {
                let _ = ipc.send_event(Message::Input(request.body().clone()));
            })
            .build(host)
    };
    let view = webview(&window, Page::Panel)?;
    let settings_window = WindowBuilder::new()
        .with_title("Poppo の設定")
        .with_visible(false)
        .with_resizable(false)
        .with_inner_size(LogicalSize::new(402.0, 616.0))
        .build(&event_loop)?;
    let mut preferences = Preferences {
        view: webview(&settings_window, Page::Settings)?,
        window: settings_window,
        last: None,
    };
    let proxy = event_loop.create_proxy();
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
        match event {
            Event::LoopDestroyed => controls.shutdown(),
            Event::NewEvents(_) if Instant::now() >= next => {
                next = Instant::now() + Duration::from_secs(1);
                // An accessory app can deactivate without a window resigning key.
                if blur.is_none()
                    && !app.isActive()
                    && let Some(open) = [&window, &preferences.window]
                        .into_iter()
                        .find(|w| w.is_visible())
                {
                    blur = Some((open.id(), Instant::now() + Duration::from_millis(200)));
                }
                deliver(&view, refresh(controls, &mut preferences, None));
                if !window.is_visible() {
                    next_inbox = Instant::now() + Duration::from_secs(15);
                } else if Instant::now() >= next_inbox {
                    next_inbox = Instant::now() + Duration::from_secs(15);
                    if view.evaluate_script("window.refreshVisibleInbox?.()").is_err() {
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
                    WindowEvent::CloseRequested => target.set_visible(false),
                    WindowEvent::KeyboardInput { event, .. }
                        if event.state == ElementState::Pressed
                            && event.logical_key == KeyboardKey::Escape =>
                    {
                        target.set_visible(false)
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
                if web.load_url(page.url()).is_err() {
                    crate::diagnostics::record("webview_reload_failed");
                }
            }
            Event::Reopen { .. } => show(&window, &view, controls.tray.rect()),
            Event::UserEvent(Message::Right) => {
                let action = controls.right_click();
                let reply = refresh(controls, &mut preferences, Some(action));
                if reply.is_err() {
                    show(&window, &view, controls.tray.rect());
                }
                deliver(&view, reply);
            }
            Event::UserEvent(Message::Click(rect)) => {
                if window.is_visible() {
                    window.set_visible(false);
                } else {
                    show(&window, &view, Some(rect));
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
                    window.set_inner_size(COMPACT);
                    place(&window, controls.tray.rect());
                    deliver(&view, refresh(controls, &mut preferences, None));
                }
                Ok(Input::Layout { history }) => {
                    window.set_inner_size(if history { HISTORY } else { COMPACT });
                    place(&window, controls.tray.rect());
                }
                Ok(Input::SettingsReady) => {
                    preferences.last = None;
                    deliver(&view, refresh(controls, &mut preferences, None));
                    if preferences.window.is_visible() {
                        preferences.login(None);
                    }
                }
                Ok(Input::Login { enabled }) => preferences.login(Some(enabled)),
                Ok(Input::LoginItems) => crate::login::open_settings(),
                Ok(Input::Settings) => {
                    window.set_visible(false);
                    preferences.login(None);
                    show(&preferences.window, &preferences.view, controls.tray.rect());
                    let sender = proxy.clone();
                    thread::spawn(move || {
                        if let Ok(list) = rex::sessions() {
                            let _ = sender.send_event(Message::Sessions(list));
                        }
                    });
                }
                Ok(Input::CloseSettings) => preferences.window.set_visible(false),
                Ok(Input::Hide) => window.set_visible(false),
                Ok(Input::Earlier { before }) => deliver(&view, earlier(before)),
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
                    let result=crate::timer::parse_date(&date).map_err(anyhow::Error::msg).and_then(|date|{
                        let state=store::update(None)?.state;
                        Ok(json!({"reportDate":date.to_string(),"day":state.day(date)?}))
                    });
                    deliver(&view,result);
                }
                Ok(Input::Copy { started_ms,date }) => {
                    let result=date.as_deref().map(crate::timer::parse_date).transpose().map_err(anyhow::Error::msg)
                        .and_then(|date|crate::markdown::copy(started_ms,date));
                    deliver(&view,Ok(json!({"copied":result.is_ok()})));
                }
                Ok(Input::Prepare { action }) => controls.planned = Some(action),
                Ok(Input::Quit) => {
                    *control = ControlFlow::Exit;
                    return;
                }
                Ok(Input::Timer { action }) => {
                    let reply = refresh(controls, &mut preferences, Some(action));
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
        *control = ControlFlow::WaitUntil(blur.map_or(next, |(_, at)| at.min(next)));
    })
}
