use be_block::{DisplaySettings, DisplaySettingsContent, ThemeKind};
use be_block_content::BlockContent;
use be_block_content::be_block_model::Document;
use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{
    HeldLayers, SettingsBlocks, SettingsKind, SettingsLayer, SettingsWrite, StartConfig,
};

use super::*;

/// The stack's instance holds the blocks the host names for a kind of its settings
/// (`hold-settings`), answers each layer's content once read (`held-settings`), and writes what
/// the host writes (`write-settings`) to the layer's block: a guest started again over the same
/// directory, with nothing on its way, reads it from the block. A call with a write that does
/// not decode is refused whole.
#[test]
fn the_stacks_instance_holds_the_hosts_settings_and_writes_them_to_their_block() {
    let kept = Directory::new();
    let directory = kept.0.clone();
    let block = uuid::Uuid::new_v4();
    let blocks = SettingsBlocks {
        every_device: None,
        this_device: Some(*block.as_bytes()),
    };

    let mut served = started(directory.clone());
    let held = stack::hold_settings(&mut served.connection, SettingsKind::Display, blocks);
    served.answer(held);
    let first = read(&mut served, 0, |_| true);
    assert_eq!(
        theme(&first),
        ThemeKind::Dark,
        "a new block holds the default"
    );
    assert!(
        first.read.as_ref().unwrap().every_device.is_none(),
        "a layer with no block has no content"
    );

    let base = DisplaySettings::default();
    let mut wanted = Document::new(&base);
    wanted.apply(&DisplaySettings::set_theme(Some(ThemeKind::Light)));
    let write = SettingsWrite {
        layer: SettingsLayer::ThisDevice,
        base: Document::new(&base).encode(),
        wanted: wanted.encode(),
    };
    let refused = stack::write_settings(
        &mut served.connection,
        SettingsKind::Display,
        vec![
            write.clone(),
            SettingsWrite {
                layer: SettingsLayer::ThisDevice,
                base: vec![1, 2, 3],
                wanted: vec![4, 5, 6],
            },
        ],
    );
    assert!(
        served.answer(refused).is_err(),
        "a write that does not decode refuses the call"
    );
    let written = stack::write_settings(&mut served.connection, SettingsKind::Display, vec![write]);
    assert_eq!(served.answer(written), Ok(()));
    // Only the write accepted makes the change: the refused call wrote nothing.
    let light = read(&mut served, first.generation, |held| {
        theme(held) == ThemeKind::Light
    });
    // Once the block holds it, `stop` keeps it on the device.
    let stopped = stack::stop(&mut served.connection);
    served.answer(stopped);
    drop(served);

    let mut served = started(directory.clone());
    let held = stack::hold_settings(&mut served.connection, SettingsKind::Display, blocks);
    served.answer(held);
    let again = read(&mut served, 0, |_| true);
    assert_eq!(
        theme(&again),
        ThemeKind::Light,
        "the block holds the write, read at generation {}",
        light.generation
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
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        apps: Vec::new(),
        build: None,
        utc_offset: 0,
    };
    start_and_open(&mut served, config);
    served
}

/// The display settings held, once read and `until` holds of them, watching from `seen`.
fn read(served: &mut Served, mut seen: u64, until: impl Fn(&HeldLayers) -> bool) -> HeldLayers {
    loop {
        let watched = stack::held_settings(&mut served.connection, SettingsKind::Display, seen);
        let held = served.answer(watched);
        if held.read.is_some() && until(&held) {
            return held;
        }
        seen = held.generation;
    }
}

/// The theme this device's layer holds.
fn theme(held: &HeldLayers) -> ThemeKind {
    let read = held.read.as_ref().expect("the layers are read");
    let content = read
        .this_device
        .as_ref()
        .expect("this device's layer has a block");
    DisplaySettingsContent::decode(content)
        .expect("it is a document of display settings")
        .root()
        .theme()
}
