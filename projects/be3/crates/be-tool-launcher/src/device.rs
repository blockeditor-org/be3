use std::path::{Path, PathBuf};

/// What the launcher asks of the device it runs on.
pub(crate) trait Device: Send + Sync {
    /// The APK `package` is installed from, if it is installed.
    fn apk(&self, package: &str) -> Option<PathBuf>;

    /// Has the device install the APK at `apk`, which must be `package` signed with `certificate`,
    /// or as the launcher is where that is empty, instead of what it was asked for before.
    /// `apps::Event::Asked` numbers the question, and the `apps::Event::Answered` of that number says
    /// what came of it.
    fn install(&self, apk: &Path, package: &str, certificate: &str) -> Result<(), String>;

    /// Has the device remove `package`, as [`Device::install`] installs.
    fn uninstall(&self, package: &str) -> Result<(), String>;

    fn open(&self, package: &str) -> Result<(), String>;

    fn open_url(&self, url: &str);
}

/// A machine that runs the launcher only for it to be looked at and driven.
#[cfg(not(target_os = "android"))]
pub(crate) struct Desktop;

#[cfg(not(target_os = "android"))]
const ONLY_ON_ANDROID: &str = "Apps are installed only on Android.";

#[cfg(not(target_os = "android"))]
impl Device for Desktop {
    fn apk(&self, _package: &str) -> Option<PathBuf> {
        None
    }

    fn install(&self, _apk: &Path, _package: &str, _certificate: &str) -> Result<(), String> {
        Err(ONLY_ON_ANDROID.to_owned())
    }

    fn uninstall(&self, _package: &str) -> Result<(), String> {
        Err(ONLY_ON_ANDROID.to_owned())
    }

    fn open(&self, _package: &str) -> Result<(), String> {
        Err(ONLY_ON_ANDROID.to_owned())
    }

    fn open_url(&self, url: &str) {
        println!("{url}");
    }
}
