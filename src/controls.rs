use crate::{
    chime::{self, Chime, Chimes},
    timer::{Action, Mode, State},
};
use anyhow::{Context, Result};
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSSound;
use objc2_foundation::NSData;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub struct Controls {
    pub tray: TrayIcon,
    pub planned: Option<Action>,
    last_title: Option<String>,
    ticks: [Retained<NSSound>; 2],
    cuckoo: [Retained<NSSound>; 2],
    chimes: Chimes,
    last_tick: Option<(i64, i64)>,
    scan: Option<mpsc::SyncSender<()>>,
    worker: Option<thread::JoinHandle<()>>,
    next_scan: Instant,
    rex_incomplete: Option<bool>,
    watch: Option<(String, bool, Option<i64>)>,
}

// A noisy escapement impact followed by a softer rebound. Two different
// wooden resonances alternate on successive seconds. PCM 24 kHz / 16 bit.
fn tick_pcm(tock: bool) -> Vec<u8> {
    let samples = 960_u32;
    let mut wav = chime::wave_header(samples);
    let mut seed = if tock { 9517_u32 } else { 7811_u32 };
    let mut low = 0.0;
    let mut body = 0.0;
    let mut velocity = 0.0;
    let (stiffness, delay, brightness) = if tock {
        (0.020, 142, 0.37)
    } else {
        (0.037, 104, 0.56)
    };
    for i in 0..samples {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0;
        let impulse = |sample: u32| {
            let t = f64::from(sample);
            (1.0 - (-t / 3.0).exp()) * (-t / 34.0).exp()
        };
        let hit = noise * (impulse(i) + 0.30 * impulse(i.saturating_sub(delay)));
        low += brightness * (hit - low);
        velocity = 0.923 * velocity + stiffness * (low - body);
        body += velocity;
        let value = (low * 0.40 + body * 1.25).clamp(-1.0, 1.0);
        wav.extend(((value * 21500.0) as i16).to_le_bytes());
    }
    wav
}

impl Controls {
    pub fn new() -> Result<Self> {
        let mut builder = TrayIconBuilder::new()
            .with_title("Poppo")
            .with_tooltip("Poppo")
            .with_menu_on_left_click(false)
            .with_menu_on_right_click(false);
        let exe = std::env::current_exe()?;
        if let Some(dir) = exe.parent().filter(|p| p.ends_with("MacOS")) {
            let rgba = std::fs::read(dir.join("../Resources/Status.rgba"))?;
            builder = builder.with_icon_templated(Icon::from_rgba(rgba, 40, 40)?);
        }
        let tray = builder.build()?;
        if let Some(item) = tray.ns_status_item() {
            item.setLength(134.0);
        }
        let sound = |pcm: &[u8]| {
            NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(pcm))
                .context("Poppo の音を読み込めません")
        };
        let ticks = [sound(&tick_pcm(false))?, sound(&tick_pcm(true))?];
        let cuckoo = [
            sound(&chime::cuckoo_pcm(false))?,
            sound(&chime::cuckoo_pcm(true))?,
        ];
        let (scan, requests) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let mut monitor = crate::rex::Monitor::default();
            while requests.recv().is_ok() {
                if monitor.refresh().is_err() {
                    crate::diagnostics::record("rex_refresh_failed");
                }
            }
        });
        Ok(Self {
            tray,
            planned: None,
            last_title: None,
            ticks,
            cuckoo,
            chimes: Chimes::default(),
            last_tick: None,
            scan: Some(scan),
            worker: Some(worker),
            next_scan: Instant::now(),
            rex_incomplete: None,
            watch: None,
        })
    }

    pub fn sync(&mut self, state: &State, now: i64, expired: bool) {
        let title = menu_title(state, now, self.planned.as_ref());
        if self.last_title.as_ref() != Some(&title) {
            self.tray.set_title(Some(&title));
            self.last_title = Some(title);
        }
        let incomplete = state
            .timer
            .as_ref()
            .filter(|t| state.scope() != "off" && t.tracking_since(now).is_some())
            .map(|t| {
                t.timeline
                    .gaps
                    .iter()
                    .any(|gap| gap.interval.ended_ms.is_none())
            });
        match (self.rex_incomplete, incomplete) {
            (None | Some(false), Some(true)) => crate::diagnostics::record("rex_incomplete"),
            (Some(true), Some(false)) => crate::diagnostics::record("rex_recovered"),
            _ => {}
        }
        self.rex_incomplete = incomplete;
        let chime = self.chimes.update(state, expired);
        if let Some(call) = chime {
            let sound = &self.cuckoo[usize::from(call == Chime::Twice)];
            sound.setVolume(0.65);
            if !sound.play() {
                crate::diagnostics::record("chime_failed");
            }
        }
        if state.timer.is_some() {
            self.planned = None;
        }
        let since = state.observing_since(now);
        let watch = (state.scope() != "off" && (since.is_some() || state.config.auto_start))
            .then(|| (state.scope().to_owned(), state.config.auto_start, since));
        if (watch != self.watch || watch.is_some() && Instant::now() >= self.next_scan)
            && let Some(scan) = &self.scan
        {
            self.watch = watch;
            let _ = scan.try_send(());
            self.next_scan = Instant::now() + Duration::from_secs(5);
        }
        let (beat, volume) = beat_and_volume(state, now);
        if chime.is_none()
            && self.last_tick != beat
            && let Some((_, second)) = beat
            && volume > 0
        {
            let tick = &self.ticks[(second % 2) as usize];
            tick.setVolume(f32::from(volume) / 100.0);
            if !tick.play() {
                crate::diagnostics::record("tick_failed");
            }
        }
        self.last_tick = beat;
    }

    pub fn shutdown(&mut self) {
        self.scan.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }

    pub fn right_click(&mut self) -> Action {
        self.planned.take().unwrap_or(Action::Toggle)
    }
}

fn menu_title(state: &State, now: i64, planned: Option<&Action>) -> String {
    let lang = state.config.language;
    let Some(timer) = &state.timer else {
        let focus = state.focus_minutes();
        let (label, minutes) = match planned {
            Some(Action::Start { flow: true, .. }) => ("Flow", 0),
            Some(Action::Start { minutes, .. }) => {
                (lang.pick("待機", "Ready"), minutes.unwrap_or(focus))
            }
            Some(Action::Break { minutes, .. }) => {
                (lang.pick("休憩", "Break"), minutes.unwrap_or(5))
            }
            Some(Action::Review { minutes, .. }) => {
                (lang.pick("確認", "Review"), minutes.unwrap_or(25))
            }
            _ => (lang.pick("待機", "Ready"), focus),
        };
        if state.attention.awaiting {
            return if state.attention.incomplete {
                lang.pick("Rex 未確認", "Rex unknown")
            } else {
                lang.pick("稼働待ち", "Waiting for work")
            }
            .into();
        }
        return format!("{label} {minutes:02}:00");
    };
    let label = match (timer.since_ms, timer.mode) {
        (None, _) => lang.pick("中断", "Pause"),
        (_, Mode::Review) => lang.pick("確認", "Review"),
        (_, mode) => mode.label(lang),
    };
    let mut title = format!("{label} {}", timer.clock(now));
    if !timer.quiet && state.scope() != "off" && timer.tracking_since(now).is_some() {
        match timer.active(now) {
            Some(n) if !timer.agents.unavailable_hosts.is_empty() => {
                title.push_str(&format!(" ×{n}+"))
            }
            Some(n) => title.push_str(&format!(" ×{n}")),
            None => title.push_str(" ×–"),
        }
    }
    title
}

fn beat_and_volume(state: &State, now: i64) -> (Option<(i64, i64)>, u8) {
    let Some(timer) = &state.timer else {
        return (None, 0);
    };
    let volume = match timer.mode {
        Mode::Focus | Mode::Flow => state.sound_level(),
        Mode::Break => state.config.break_volume,
        Mode::Review => return (None, 0),
    };
    (
        timer
            .since_ms
            .map(|since| (since, timer.elapsed(now) / 1000)),
        volume,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_tracks_selection_countdown_pause_and_language() {
        let mut state = State::default();
        state.config.scope = "off".into();
        let planned = Action::Break {
            minutes: Some(7),
            long: false,
        };
        assert_eq!(menu_title(&state, 0, Some(&planned)), "休憩 07:00");
        assert_eq!(menu_title(&state, 0, None), "待機 25:00");
        state.apply(Action::Quick, 100).unwrap();
        assert_eq!(menu_title(&state, 1100, None), "集中 24:59");
        state.apply(Action::Pause, 2100).unwrap();
        assert_eq!(menu_title(&state, 8100, None), "中断 24:58");
        state.config.language = crate::timer::Lang::En;
        assert_eq!(menu_title(&state, 9100, None), "Pause 24:58");
    }

    #[test]
    fn hiding_activity_preserves_clock_and_audio() {
        let mut state = State::default();
        state.apply(Action::Quick, 100).unwrap();
        let beat = beat_and_volume(&state, 1100);
        assert!(menu_title(&state, 1100, None).contains('×'));
        state
            .apply(
                Action::Quiet {
                    mode: crate::timer::QuietMode::On,
                },
                1100,
            )
            .unwrap();
        assert_eq!(menu_title(&state, 1100, None), "集中 24:59");
        assert_eq!(beat_and_volume(&state, 1100), beat);
    }

    #[test]
    fn both_break_lengths_tick_until_paused_without_tracking_rex() {
        for long in [false, true] {
            let mut state = State::default();
            state
                .apply(
                    Action::Break {
                        long,
                        minutes: None,
                    },
                    100,
                )
                .unwrap();
            assert_eq!(beat_and_volume(&state, 1100), (Some((100, 1)), 0));
            assert!(state.timer.as_ref().unwrap().tracking_since(1100).is_none());
            state.apply(Action::Toggle, 1200).unwrap();
            assert_eq!(beat_and_volume(&state, 2100).0, None);
            state.config.break_volume = 25;
            state.apply(Action::Toggle, 3100).unwrap();
            assert_eq!(beat_and_volume(&state, 4100), (Some((3100, 2)), 25));
        }
    }
    #[test]
    fn both_cuckoo_chimes_play_in_appkit() {
        for twice in [false, true] {
            let wav = chime::cuckoo_pcm(twice);
            let sound = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(&wav)).unwrap();
            sound.setVolume(0.0);
            assert!(sound.play());
        }
    }
    #[test]
    fn tick_sound_is_playable_pcm() {
        let data = tick_pcm(false);
        assert_ne!(data, tick_pcm(true));
        assert_eq!(&data[..4], b"RIFF");
        assert_eq!(data.len(), 1964);
        assert!(data[44..].iter().any(|b| *b != 0));
        let sound = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(&data)).unwrap();
        sound.setVolume(0.0);
        assert!(sound.play());
    }
}
