use super::*;
use be_sdk_beui::testing::Host;
use beui::{MainPointer, TextScale};

#[test]
fn a_text_size_is_chosen_in_points_and_automatic_says_what_it_comes_to() {
    let host = Host::default();
    let mut device = HostDevice::default();
    device.system.pointer = Some(MainPointer::Coarse);
    host.set_watched::<DeviceWatch>(&device);
    let mut settings = Harness::with_host(host);
    assert!(settings.says("Automatic"));
    assert!(!settings.says("Automatic (16 pt)"), "other devices differ");
    settings = settings.on_this_device();
    assert!(settings.says("Automatic (Dark)"));
    assert!(settings.says("Automatic (16 pt)"), "on a phone");
    device.system.system_text = Some(TextScale::new(1.5));
    settings.editor.set_watched::<DeviceWatch>(&device);
    settings.run();
    assert!(settings.says("Automatic (24 pt)"), "the system's larger");
    settings
        .editor
        .snapshot("a_text_size_is_chosen_in_points_and_automatic_says_what_it_comes_to");
    device.developer.pointer = Some(MainPointer::Fine);
    settings.editor.set_watched::<DeviceWatch>(&device);
    settings.run();
    assert!(
        settings.says("Overridden by developer tools"),
        "what it comes to is not what shows"
    );

    settings.choose(TEXT_SIZE, 2);
    let root = settings.every_device();
    assert_eq!(root.text_points, Some(13));
    let resolved = root.preferences().over(device.system).resolve();
    assert_eq!(resolved.text_scale.body(), 13);

    settings.choose(TEXT_SIZE, 0);
    assert_eq!(settings.every_device().text_points, None);
}
