use std::path::{Path, PathBuf};

/// What the launcher asks of the device it runs on.
pub(crate) trait Device: Send + Sync {
    /// The APK `package` is installed from, if it is installed.
    fn apk(&self, package: &str) -> Option<PathBuf>;

    /// Has the device install the APK at `apk`. It asks the person first, and what came of it is an
    /// `apps::Event::Answered`.
    fn install(&self, apk: &Path) -> Result<(), String>;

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

    fn install(&self, _apk: &Path) -> Result<(), String> {
        Err(ONLY_ON_ANDROID.to_owned())
    }

    fn open(&self, _package: &str) -> Result<(), String> {
        Err(ONLY_ON_ANDROID.to_owned())
    }

    fn open_url(&self, url: &str) {
        println!("{url}");
    }
}
