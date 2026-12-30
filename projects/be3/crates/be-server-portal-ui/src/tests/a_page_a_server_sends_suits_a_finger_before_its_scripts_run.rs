use super::*;

#[test]
fn a_page_a_server_sends_suits_a_finger_before_its_scripts_run() {
    let sent = render(&page(Screen::Recover));
    let rules = |media: &str| -> String {
        let of_media = sent.lines().filter(|line| line.trim().starts_with(media));
        of_media.collect()
    };
    let (mouse, finger) = (
        rules("@media not all and (pointer: coarse)"),
        rules("@media (pointer: coarse)"),
    );
    assert!(mouse.contains("font-size: 14px"), "{mouse}");
    assert!(finger.contains("font-size: 16px"), "{finger}");
    let elsewhere: String = sent
        .lines()
        .filter(|line| !line.contains("@media"))
        .collect();
    for size in ["font-size: 12px", "font-size: 14px"] {
        assert!(
            !elsewhere.contains(size),
            "{size} waits for a script to change"
        );
    }
}
