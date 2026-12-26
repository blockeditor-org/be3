use crate::Display;

#[test]
fn a_display_beside_another_shares_its_pipelines() {
    let (first, second) = (Display::pending(), Display::pending());
    assert!(
        !second.connect_beside(&first),
        "the first has no device yet"
    );
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    first.connect(device, queue);
    assert!(second.connect_beside(&first));
    first.making(|_| ());
    second.making(|_| ());
    for display in [&first, &second] {
        assert_eq!(
            display.pipelines().unwrap().made,
            2,
            "they count as one device's"
        );
    }
}
