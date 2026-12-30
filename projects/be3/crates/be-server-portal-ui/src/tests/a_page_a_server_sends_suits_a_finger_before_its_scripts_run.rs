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
    assert!(mouse.contains(" 14px Inter"), "{mouse}");
    assert!(finger.contains(" 16px Inter"), "{finger}");
    let elsewhere: String = sent
        .lines()
        .filter(|line| !line.contains("@media"))
        .collect();
    for size in [" 12px Inter", " 14px Inter"] {
        assert!(
            !elsewhere.contains(size),
            "{size} waits for a script to change"
        );
    }
}
