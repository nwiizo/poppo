use anyhow::{Result, anyhow, bail};
use objc2::available;
use objc2_service_management::{SMAppService, SMAppServiceStatus as Status};

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Action {
    Status,
    On,
    Off,
}

pub fn status() -> &'static str {
    apply(Action::Status).unwrap_or("unavailable")
}

// macOS owns this preference. Always read it back, including after changes
// made outside Poppo in System Settings.
pub fn apply(action: Action) -> Result<&'static str> {
    // On macOS current_exe can return Homebrew's symlink instead of the app binary.
    let executable = std::env::current_exe()?.canonicalize()?;
    if !executable.ends_with("Contents/MacOS/poppo") {
        if matches!(action, Action::Status) {
            return Ok("unavailable");
        }
        bail!("Use the poppo executable inside Poppo.app");
    }
    if !available!(macos = 13.0) {
        if matches!(action, Action::Status) {
            return Ok("unsupported");
        }
        bail!("Use Login Items in System Preferences on macOS 12");
    }

    // SAFETY: The availability check covers every ServiceManagement call.
    // Only the main application of this running bundle can be registered.
    let service = unsafe { SMAppService::mainAppService() };
    let read = || unsafe { service.status() };
    let current = read();
    let change = match (action, current) {
        // A freshly installed bundle may have no service record yet.
        (Action::On, Status::NotRegistered | Status::NotFound) => unsafe {
            service.registerAndReturnError()
        },
        (Action::Off, Status::Enabled | Status::RequiresApproval) => unsafe {
            service.unregisterAndReturnError()
        },
        _ => return describe(current, action),
    };
    let after = read();
    if !matches!((action, after), (Action::On, Status::RequiresApproval)) {
        change.map_err(|err| anyhow!("Poppo.app · {err}"))?;
    }
    describe(after, action)
}

fn describe(status: Status, action: Action) -> Result<&'static str> {
    match status {
        Status::Enabled => Ok("enabled"),
        Status::NotRegistered | Status::NotFound if !matches!(action, Action::On) => Ok("disabled"),
        Status::RequiresApproval => Ok("approval"),
        _ if matches!(action, Action::Status) => Ok("unavailable"),
        _ => bail!("Cannot find Poppo.app in Login Items"),
    }
}

pub fn open_settings() {
    if available!(macos = 13.0) {
        // SAFETY: The caller handles a button press on the AppKit main thread.
        unsafe { SMAppService::openSystemSettingsLoginItems() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_bundle_without_a_login_item_can_request_registration() {
        assert_eq!(
            describe(Status::NotFound, Action::Status).unwrap(),
            "disabled"
        );
        assert_eq!(
            describe(Status::RequiresApproval, Action::Status).unwrap(),
            "approval"
        );
        assert_eq!(
            describe(Status::Enabled, Action::Status).unwrap(),
            "enabled"
        );
    }
}
