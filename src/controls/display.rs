//! Presentation stays in macOS preferences, outside the timer and its history.
use crate::timer::{Action, State};
use anyhow::{Result, ensure};
use objc2_foundation::{NSUserDefaults, ns_string};
use serde::{Deserialize, Serialize};
use tray_icon::{Icon, TrayIcon};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TimerStyle {
    #[default]
    Ring = 0,
    Bar = 1,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum MenuStyle {
    #[default]
    Details = 0,
    Time = 1,
    BarTime = 2,
    Bar = 3,
    Icon = 4,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum MenuIcon {
    #[default]
    Bird = 0,
    Clock = 1,
    Tomato = 2,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettings {
    pub timer_style: TimerStyle,
    menu_style: MenuStyle,
    menu_icon: MenuIcon,
    animate: bool,
}

impl DisplaySettings {
    pub fn load() -> Self {
        let prefs = NSUserDefaults::standardUserDefaults();
        Self::from_values(
            prefs.integerForKey(ns_string!("PoppoTimerStyle")),
            prefs.integerForKey(ns_string!("PoppoMenuStyle")),
            prefs.integerForKey(ns_string!("PoppoMenuIcon")),
            prefs.integerForKey(ns_string!("PoppoAnimateIcon")),
        )
    }

    fn from_values(timer: isize, menu: isize, icon: isize, animate: isize) -> Self {
        Self {
            timer_style: if timer == 1 {
                TimerStyle::Bar
            } else {
                TimerStyle::Ring
            },
            menu_style: match menu {
                1 => MenuStyle::Time,
                2 => MenuStyle::BarTime,
                3 => MenuStyle::Bar,
                4 => MenuStyle::Icon,
                _ => MenuStyle::Details,
            },
            menu_icon: match icon {
                1 => MenuIcon::Clock,
                2 => MenuIcon::Tomato,
                _ => MenuIcon::Bird,
            },
            animate: animate == 1,
        }
    }

    pub fn save(self) {
        let prefs = NSUserDefaults::standardUserDefaults();
        prefs.setInteger_forKey(self.timer_style as isize, ns_string!("PoppoTimerStyle"));
        prefs.setInteger_forKey(self.menu_style as isize, ns_string!("PoppoMenuStyle"));
        prefs.setInteger_forKey(self.menu_icon as isize, ns_string!("PoppoMenuIcon"));
        prefs.setInteger_forKey(self.animate as isize, ns_string!("PoppoAnimateIcon"));
    }
}

const SIDE: usize = 40;
const FRAME_BYTES: usize = SIDE * SIDE * 4;
const BAR_WIDTH: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    Icon { icon: MenuIcon, alternate: bool },
    Bar { fill: usize, paused: bool },
    Text,
}

impl Frame {
    fn at(display: DisplaySettings, state: &State, now: i64, planned: Option<&Action>) -> Self {
        let timer = state.timer.as_ref();
        let elapsed = timer.map_or(0, |t| t.elapsed(now).max(0));
        match display.menu_style {
            MenuStyle::Time => Self::Text,
            MenuStyle::Details | MenuStyle::Icon => Self::Icon {
                icon: display.menu_icon,
                alternate: display.animate
                    && timer.is_some_and(|t| t.since_ms.is_some())
                    && elapsed / 1000 % 2 == 1,
            },
            MenuStyle::Bar | MenuStyle::BarTime => {
                let fraction = match timer {
                    None if state.attention.awaiting
                        || matches!(planned, Some(Action::Start { flow: true, .. })) =>
                    {
                        0.0
                    }
                    None => 1.0,
                    Some(t) => match t.limit_ms {
                        Some(limit) if limit > 0 => 1.0 - elapsed.min(limit) as f64 / limit as f64,
                        Some(_) => 0.0,
                        None => (elapsed % 60_000) as f64 / 60_000.0,
                    },
                };
                Self::Bar {
                    fill: (fraction * BAR_WIDTH as f64).round() as usize,
                    paused: timer.is_some_and(|t| t.since_ms.is_none()),
                }
            }
        }
    }

    fn render(self, frames: &[u8]) -> Result<Option<Icon>> {
        let image = match self {
            Self::Text => return Ok(None),
            Self::Icon { icon, alternate } => {
                let start = (icon as usize * 2 + usize::from(alternate)) * FRAME_BYTES;
                Icon::from_rgba(frames[start..start + FRAME_BYTES].to_vec(), 40, 40)?
            }
            Self::Bar { fill, paused } => {
                Icon::from_rgba(bar_pixels(fill, paused), BAR_WIDTH as u32, SIDE as u32)?
            }
        };
        Ok(Some(image))
    }
}

// AppKit tints the alpha mask. Invert two short strokes inside a paused bar.
fn bar_pixels(fill: usize, paused: bool) -> Vec<u8> {
    let mut rgba = vec![0; BAR_WIDTH * SIDE * 4];
    for y in 0..14 {
        for x in 0..BAR_WIDTH {
            let dx = x.abs_diff(x.clamp(7, BAR_WIDTH - 8)) as f32;
            let dy = (y as f32 - 6.5).abs();
            let coverage = (7.5 - dx.hypot(dy)).clamp(0.0, 1.0);
            let mark = paused && (3..11).contains(&y) && matches!(x, 35..=37 | 42..=44);
            let alpha = match (x < fill, mark) {
                (true, true) => 0.0,
                (false, false) => 68.0,
                _ => 255.0,
            };
            rgba[((13 + y) * BAR_WIDTH + x) * 4 + 3] = (coverage * alpha) as u8;
        }
    }
    rgba
}

impl MenuStyle {
    fn width(self) -> f64 {
        match self {
            Self::Details => 134.0,
            Self::Time => 76.0,
            Self::Bar => 58.0,
            Self::BarTime => 114.0,
            Self::Icon => 34.0,
        }
    }

    fn title(self, state: &State, now: i64, planned: Option<&Action>, details: &str) -> String {
        if self == Self::Details {
            return details.to_owned();
        }
        if matches!(self, Self::Icon | Self::Bar) {
            return String::new();
        }
        if state.timer.is_none() && state.attention.awaiting {
            return "–:––".into();
        }
        match &state.timer {
            None => format!("{:02}:00", super::selection(state, planned).1),
            Some(t) if self == Self::Time && t.since_ms.is_none() => format!("Ⅱ{}", t.clock(now)),
            Some(t) => t.clock(now),
        }
    }
}

#[derive(Default)]
pub(super) struct Menu {
    frames: Vec<u8>,
    frame: Option<Frame>,
    style: Option<MenuStyle>,
    title: String,
    tooltip: String,
}

impl Menu {
    pub(super) fn new() -> Result<Self> {
        let mut menu = Self::default();
        let exe = std::env::current_exe()?;
        if let Some(dir) = exe.parent().filter(|p| p.ends_with("MacOS")) {
            menu.frames = std::fs::read(dir.join("../Resources/Status.rgba"))?;
            ensure!(
                menu.frames.len() == 6 * FRAME_BYTES,
                "Invalid Poppo menu icons"
            );
        }
        Ok(menu)
    }

    pub(super) fn update(
        &mut self,
        tray: &TrayIcon,
        display: DisplaySettings,
        state: &State,
        now: i64,
        planned: Option<&Action>,
    ) {
        // The unbundled developer executable has no image resources.
        let style = if self.frames.is_empty() {
            MenuStyle::Details
        } else {
            display.menu_style
        };
        let resized = self.style != Some(style);
        if resized {
            if let Some(item) = tray.ns_status_item() {
                item.setLength(style.width());
            }
            self.style = Some(style);
        }
        let frame = Frame::at(display, state, now, planned);
        if !self.frames.is_empty() && self.frame != Some(frame) {
            match frame
                .render(&self.frames)
                .and_then(|icon| Ok(tray.set_icon_templated(icon)?))
            {
                Ok(()) => self.frame = Some(frame),
                Err(_) => crate::diagnostics::record("menu_icon_failed"),
            }
        }
        let details = super::menu_title(state, now, planned);
        let title = style.title(state, now, planned, &details);
        if resized || self.title != title {
            tray.set_title(Some(&title));
            self.title = title;
        }
        let tooltip = if style == MenuStyle::Details {
            "Poppo"
        } else {
            &details
        };
        if self.tooltip != tooltip && tray.set_tooltip(Some(tooltip)).is_ok() {
            tooltip.clone_into(&mut self.tooltip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_and_unknown_preferences_keep_the_original_display() {
        assert_eq!(
            DisplaySettings::from_values(0, 0, 0, 0),
            DisplaySettings::default()
        );
        assert_eq!(
            DisplaySettings::from_values(7, 7, -1, 7),
            DisplaySettings::default()
        );
        for menu in 0..=4 {
            for icon in 0..=2 {
                let saved = DisplaySettings::from_values(1, menu, icon, 1);
                assert_eq!(saved.menu_style as isize, menu);
                assert_eq!(saved.menu_icon as isize, icon);
                assert_eq!(saved.timer_style, TimerStyle::Bar);
                assert!(saved.animate);
                let message = serde_json::to_value(saved).unwrap();
                assert_eq!(
                    serde_json::from_value::<DisplaySettings>(message).unwrap(),
                    saved
                );
            }
        }
    }

    #[test]
    fn menu_uses_the_timer_clock_and_stops_moving_when_paused() {
        let mut state = State::default();
        let display = DisplaySettings::from_values(0, 2, 1, 1);
        let frame = |state: &State, now| Frame::at(display, state, now, None);
        assert_eq!(frame(&state, 0), frame(&state, 1000));
        state.apply(Action::Quick, 0).unwrap();
        let running = |fill| Frame::Bar {
            fill,
            paused: false,
        };
        assert_eq!(frame(&state, 0), running(80));
        assert_eq!(frame(&state, 1000), running(80));
        assert_eq!(frame(&state, 750000), running(40));
        assert_eq!(frame(&state, 1500001), running(0));
        assert_eq!(MenuStyle::BarTime.title(&state, 750000, None, ""), "12:30");
        state.apply(Action::Pause, 750000).unwrap();
        assert_eq!(frame(&state, 750000), frame(&state, 925000));
        assert_eq!(
            frame(&state, 925000),
            Frame::Bar {
                fill: 40,
                paused: true
            }
        );
        assert_ne!(bar_pixels(40, false), bar_pixels(40, true));
        assert_eq!(MenuStyle::BarTime.title(&state, 925000, None, ""), "12:30");
        assert_eq!(MenuStyle::Bar.title(&state, 925000, None, ""), "");
        assert_eq!(MenuStyle::Icon.title(&state, 925000, None, ""), "");
        state.apply(Action::Resume, 925000).unwrap();
        assert_eq!(frame(&state, 926000), running(40));
    }

    #[test]
    fn only_a_running_icon_animates_when_enabled() {
        for menu in [0, 4] {
            for icon in 0..=2 {
                let mut state = State::default();
                let display = DisplaySettings::from_values(0, menu, icon, 1);
                let frame = |state: &State, now| Frame::at(display, state, now, None);
                let idle = frame(&state, 0);
                state.apply(Action::Quick, 0).unwrap();
                assert_eq!(idle, frame(&state, 999));
                assert_ne!(idle, frame(&state, 1000));
                assert_eq!(idle, frame(&state, 2000));
                assert_eq!(
                    idle,
                    Frame::at(
                        DisplaySettings {
                            animate: false,
                            ..display
                        },
                        &state,
                        1000,
                        None
                    )
                );
                state.apply(Action::Pause, 3100).unwrap();
                assert_eq!(idle, frame(&state, 5100));
                state.apply(Action::Resume, 6100).unwrap();
                assert_ne!(idle, frame(&state, 6200));
            }
        }
    }

    #[test]
    fn flow_marks_each_minute_without_implying_a_deadline() {
        let mut state = State::default();
        let display = DisplaySettings::from_values(1, 3, 2, 1);
        state
            .apply(
                Action::Start {
                    task: None,
                    minutes: None,
                    flow: true,
                },
                0,
            )
            .unwrap();
        for (now, pixels) in [(0, 0), (30000, 40), (60000, 0), (75000, 20)] {
            assert_eq!(
                Frame::at(display, &state, now, None),
                Frame::Bar {
                    fill: pixels,
                    paused: false
                }
            );
        }
        assert_eq!(MenuStyle::BarTime.title(&state, 75000, None, ""), "01:15");
    }
}
