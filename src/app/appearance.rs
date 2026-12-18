use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication};
use objc2_foundation::{NSString, NSUserDefaults, ns_string};
use serde::{Deserialize, Serialize};

fn key() -> &'static NSString {
    ns_string!("PoppoAppearance")
}

// Keep the display preference separate from state.json so older CLI versions
// can still read and update the same timer.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Appearance {
    Auto = 0,
    Light = 1,
    Dark = 2,
}

impl Appearance {
    pub(super) fn load() -> Self {
        match NSUserDefaults::standardUserDefaults().integerForKey(key()) {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::Auto,
        }
    }

    pub(super) fn save(self, app: &NSApplication) {
        NSUserDefaults::standardUserDefaults().setInteger_forKey(self as isize, key());
        self.apply(app);
    }

    pub(super) fn apply(self, app: &NSApplication) {
        // SAFETY: AppKit provides these immutable appearance names on macOS 10.14+.
        let appearance = match self {
            Self::Auto => None,
            Self::Light => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }),
            Self::Dark => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }),
        };
        app.setAppearance(appearance.as_deref());
    }
}
