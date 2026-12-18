//! Sparkle owns the schedule, preference, signature checks and installation.
//! Only Poppo knows when it is safe to restart a menu bar timer.
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use block2::{Block, RcBlock};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject, NSObject},
};
use objc2_foundation::{NSBundle, NSString};
use serde::Serialize;

type Install = dyn Fn();

define_class!(
    // SAFETY: NSObject supports subclassing. Sparkle calls its delegate on
    // the main thread and the copied block stays on this thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<Option<RcBlock<Install>>>]
    struct PoppoUpdateDelegate;

    impl PoppoUpdateDelegate {
        // SAFETY: SPUUpdaterDelegate (Sparkle 2) supplies a non-null void
        // block. Returning YES gives us ownership of the relaunch decision.
        #[unsafe(method(updater:willInstallUpdateOnQuit:immediateInstallationBlock:))]
        fn staged(&self, _updater: &AnyObject, _item: &AnyObject, install: &Block<Install>) -> bool {
            self.ivars().replace(Some(install.copy()));
            crate::diagnostics::record("update_staged");
            true
        }
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unavailable,
    Off,
    On,
    Pending,
    OnQuit,
}

impl Status {
    fn from_preferences(automatic: bool, staged: bool) -> Self {
        match (automatic, staged) {
            (false, false) => Self::Off,
            (true, false) => Self::On,
            (true, true) => Self::Pending,
            (false, true) => Self::OnQuit,
        }
    }
}

#[derive(Default)]
struct Idle {
    // Start and latest observation of the same uninterrupted idle period.
    window: Option<(Instant, Instant)>,
}

impl Idle {
    fn ready(&mut self, now: Instant, idle: bool) -> bool {
        if !idle {
            self.window = None;
            return false;
        }
        // The app polls once per second. Allow jitter but never count a
        // stalled event loop or a sleep/wake gap as confirmed idle time.
        let (first, last) = self.window.get_or_insert((now, now));
        if now.duration_since(*last) > Duration::from_secs(2) {
            *first = now;
        }
        *last = now;
        now.duration_since(*first) >= Duration::from_secs(15)
    }
}

pub struct Updates {
    // The controller owns Sparkle's user driver, but the delegate is weak.
    controller: Retained<AnyObject>,
    delegate: Retained<PoppoUpdateDelegate>,
    idle: Idle,
}

impl Updates {
    pub fn start(mtm: MainThreadMarker) -> Result<Self> {
        // Do not search the environment or load code alongside the naked CLI.
        let bundle = NSBundle::mainBundle();
        ensure!(
            bundle.bundlePath().to_string().ends_with(".app"),
            "Not a macOS app"
        );
        let root = bundle
            .privateFrameworksPath()
            .context("No app frameworks")?;
        let path = NSString::from_str(&format!("{root}/Sparkle.framework"));
        let framework = NSBundle::bundleWithPath(&path).context("No bundled Sparkle")?;
        // SAFETY: The bundled framework is pinned by digest in macos/sparkle.sh.
        // These selectors match SPUStandardUpdaterController.h / SPUUpdater.h.
        // All accesses are on the AppKit thread. Never unload the framework.
        unsafe {
            ensure!(framework.load(), "Could not load Sparkle");
            let class = AnyClass::get(c"SPUStandardUpdaterController").context("No updater")?;
            let this = PoppoUpdateDelegate::alloc(mtm).set_ivars(RefCell::default());
            let delegate: Retained<PoppoUpdateDelegate> = msg_send![super(this), init];
            let alloc: Allocated<AnyObject> = msg_send![class, alloc];
            let controller: Retained<AnyObject> = msg_send![alloc,
                initWithStartingUpdater: false,
                updaterDelegate: &*delegate,
                userDriverDelegate: std::ptr::null::<AnyObject>()
            ];
            let instance = Self {
                controller,
                delegate,
                idle: Idle::default(),
            };
            let ok: bool = msg_send![&*instance.updater(), startUpdater: std::ptr::null_mut::<*mut AnyObject>()];
            ensure!(ok, "Sparkle failed to start");
            Ok(instance)
        }
    }

    fn updater(&self) -> Retained<AnyObject> {
        // SAFETY: self retains an initialized SPUStandardUpdaterController.
        unsafe { msg_send![&*self.controller, updater] }
    }

    pub fn interrupt(&mut self) {
        self.idle = Idle::default();
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.interrupt();
        let updater = self.updater();
        // SAFETY: SPUUpdater persists these BOOL properties in app defaults.
        // Only change them in response to an explicit settings gesture.
        unsafe {
            let _: () = msg_send![&*updater, setAutomaticallyChecksForUpdates: enabled];
            if enabled {
                let _: () = msg_send![&*updater, setAutomaticallyDownloadsUpdates: true];
            }
        }
    }

    pub fn status(&self) -> Status {
        let updater = self.updater();
        // SAFETY: Both SPUUpdater properties are BOOL, read on the main thread.
        let checks: bool = unsafe { msg_send![&*updater, automaticallyChecksForUpdates] };
        let downloads: bool = unsafe { msg_send![&*updater, automaticallyDownloadsUpdates] };
        Status::from_preferences(
            checks && downloads,
            self.delegate.ivars().borrow().is_some(),
        )
    }

    pub fn tick(&mut self, idle: bool) {
        let pending = self.delegate.ivars().borrow().is_some();
        let allowed = idle && pending && self.status() == Status::Pending;
        if self.idle.ready(Instant::now(), allowed)
            && let Some(install) = self.delegate.ivars().take()
        {
            self.interrupt();
            crate::diagnostics::record("update_relaunch");
            install.call(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the Quint CLI and Rust evaluator"]
    fn replay_quint_idle_observations() {
        let temp = tempfile::tempdir().unwrap();
        let result = std::process::Command::new("quint")
            .args(["test", "--backend=rust", "--out-itf={test}.json"])
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/quint/verification.qnt"
            ))
            .current_dir(temp.path())
            .status()
            .unwrap();
        assert!(result.success());
        for case in ["boundaryTest", "briefPanelTest", "stalledTest"] {
            let data = std::fs::read(temp.path().join(format!("{case}.json"))).unwrap();
            let trace: serde_json::Value = serde_json::from_slice(&data).unwrap();
            let steps = trace["states"].as_array().unwrap();
            assert!(steps.len() > 1);
            let mut wait = Idle::default();
            let mut now = Instant::now();
            for step in &steps[1..] {
                let seconds = |field: &str| {
                    step[field]["#bigint"]
                        .as_str()
                        .unwrap()
                        .parse::<u64>()
                        .unwrap()
                };
                now += Duration::from_secs(seconds("gap"));
                let ready = wait.ready(now, step["idle"].as_bool().unwrap());
                assert_eq!(ready, seconds("remaining") == 0, "{case}: {step}");
                let elapsed = wait
                    .window
                    .map_or(0, |(start, _)| now.duration_since(start).as_secs());
                assert_eq!(elapsed, seconds("credit"), "{case}: {step}");
            }
        }
    }

    #[test]
    fn a_staged_update_cannot_request_a_restart_after_opt_out() {
        for (automatic, staged, expected) in [
            (false, false, "off"),
            (false, true, "onquit"),
            (true, false, "on"),
            (true, true, "pending"),
        ] {
            let status = Status::from_preferences(automatic, staged);
            assert_eq!(serde_json::to_value(status).unwrap(), expected);
            assert_eq!(status == Status::Pending, automatic && staged);
        }
    }

    #[test]
    fn an_unobserved_gap_cannot_authorize_a_restart() {
        let mut wait = Idle::default();
        let start = Instant::now();
        assert!(!wait.ready(start, true));
        // No timer or panel observations while the event loop was stalled.
        assert!(!wait.ready(start + Duration::from_secs(15), true));
        for second in 16..30 {
            assert!(!wait.ready(start + Duration::from_secs(second), true));
        }
        assert!(wait.ready(start + Duration::from_secs(30), true));
    }

    #[test]
    fn a_session_or_open_window_resets_the_whole_grace_period() {
        let mut wait = Idle::default();
        let start = Instant::now();
        let mut tick = |seconds, idle| wait.ready(start + Duration::from_secs(seconds), idle);
        assert!(!tick(0, true));
        assert!(!tick(14, true));
        assert!(!tick(15, false));
        assert!(!tick(900, false));
        assert!(!tick(901, true));
        for second in 902..916 {
            assert!(!tick(second, true));
        }
        assert!(tick(916, true));
    }
}
