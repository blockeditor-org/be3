use be_lib_ui_types::{DisplayConfig, PreferenceLayer, ThemeKind};
use be_wasm_host_types::DisplayChange;
use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{DeviceSettings, StartConfig};

use super::*;

/// The stack's instance holds the settings' blocks that the account's settings at the root name
/// for this device, answers what they have it do once read (`device-settings`), and writes the
/// theme the root sets and a change the host made to the displays to the block of their layer: a
/// guest started again over the same directory, with nothing on its way, reads them from it.
#[test]
fn the_stacks_instance_holds_the_devices_settings_and_writes_them_to_their_block() {
    let kept = Directory::new();
    let directory = kept.0.clone();

    let mut served = started(directory.clone());
    let first = read(&mut served, 0, |_| true);
    assert_eq!(theme(&first), None, "no one chose a theme yet");

    let refused = stack::set_theme(&mut served.connection, Some(vec![250]));
    assert!(
        served.answer(refused).is_err(),
        "a theme that does not decode is refused"
    );
    let set = stack::set_theme(
        &mut served.connection,
        Some(be_wasm_ops::encode(&ThemeKind::Light)),
    );
    assert_eq!(served.answer(set), Ok(()));
    let light = read(&mut served, first.generation, |settings| {
        theme(settings) == Some(ThemeKind::Light)
    });
    let from = displays_of(&light);
    let to = DisplayConfig {
        main: Some("HDMI-A-1".to_owned()),
        ..from.clone()
    };
    let changed = stack::change_displays(
        &mut served.connection,
        DisplayChange {
            from: from.encode(),
            to: to.encode(),
            fallen_back: Vec::new(),
        },
    );
    assert_eq!(served.answer(changed), Ok(()));
    read(&mut served, light.generation, |settings| {
        displays_of(settings) == to
    });
    // Once the block holds them, `stop` keeps it on the device.
    let stopped = stack::stop(&mut served.connection);
    served.answer(stopped);
    drop(served);

    let mut served = started(directory.clone());
    let again = read(&mut served, 0, |_| true);
    assert_eq!(
        (theme(&again), displays_of(&again)),
        (Some(ThemeKind::Light), to),
        "the block holds the writes"
    );
    drop(served);
}

/// The guest's directory, removed however the test ends.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "be-host-stack-instance-settings-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("the guest's directory is made");
        Self(directory)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A guest over `directory` with the dev workspace's stack started: a local account's, added
/// the first time, in its organization.
fn started(directory: PathBuf) -> Served {
    let mut served = Served::new(directory);
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        // A tablet's profile, unlike a computer's, holds display settings of its own, so this
        // device's layer has a block.
        device: be_wasm_stack_api::DeviceClass::Tablet,
        desktop: false,
        device_name: "Desktop".to_owned(),
        apps: Vec::new(),
        build: None,
        utc_offset: 0,
    };
    start_and_open(&mut served, config);
    served
}

/// The settings, once the display settings are read and `until` holds of them, watching from
/// `seen`.
fn read(
    served: &mut Served,
    mut seen: u64,
    until: impl Fn(&DeviceSettings) -> bool,
) -> DeviceSettings {
    loop {
        let watched = stack::device_settings(&mut served.connection, seen);
        let settings = served.answer(watched);
        if settings.display.is_some() && until(&settings) {
            return settings;
        }
        seen = settings.generation;
    }
}

/// The theme the person chose.
fn theme(settings: &DeviceSettings) -> Option<ThemeKind> {
    let session = settings.display.as_ref().expect("they are read");
    let preferences: PreferenceLayer =
        be_wasm_ops::decode(&session.preferences).expect("the preferences decode");
    preferences.theme
}

/// How the displays are set up.
fn displays_of(settings: &DeviceSettings) -> DisplayConfig {
    let session = settings.display.as_ref().expect("they are read");
    DisplayConfig::decode(&session.displays).expect("the setup decodes")
}
