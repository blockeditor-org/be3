use super::*;

#[test]
fn images_and_links_of_strangers_are_held_to_github_and_to_limits() {
    for (url, loaded) in [
        ("https://github.com/user-attachments/assets/1", true),
        (
            "https://github.com/blockeditor-org/be3/raw/main/a.png",
            true,
        ),
        ("https://user-images.githubusercontent.com/1/a.png", true),
        ("http://user-images.githubusercontent.com/1/a.png", false),
        ("https://github.com/login?return_to=/elsewhere", false),
        ("https://images.example/a.png", false),
        ("https://githubusercontent.com.images.example/a.png", false),
        ("https://images.example#.githubusercontent.com", false),
        ("https://me@images.example\\.githubusercontent.com", false),
        ("https://images.example:443@a.githubusercontent.com/", false),
        ("https://github.com/blockeditor-org/be3/../../login", false),
        (
            "https://github.com/blockeditor-org/be3/%2e%2E/%2e./login",
            false,
        ),
        ("https://github.com/user-attachments/../login", false),
        ("--output", false),
    ] {
        assert_eq!(githubs(url).is_some(), loaded, "{url}");
    }

    let climbs = "https://github.com/blockeditor-org/be3/raw/main/docs/%2e%2e/a.png";
    let reached = "https://github.com/blockeditor-org/be3/raw/main/a.png";
    assert_eq!(githubs(climbs).as_deref(), Some(reached));

    let assets = "https://github.com/user-attachments/assets";
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        network.answer(&format!("{assets}/heavy"), 200, vec![0; 10_000_001]);
    });
    let elsewhere = "https://images.example/a.png";
    let failed = |phone: &Phone, url: &str| {
        matches!(phone.model.image(url).get_untracked(), Loaded::Failed(_))
    };
    assert!(failed(&phone, elsewhere));
    assert_eq!(phone.network.asked(elsewhere), 0);

    let heavy = format!("{assets}/heavy");
    phone.until(|model| matches!(model.image(&heavy).get(), Loaded::Failed(_)));
    for picture in 0..100 {
        phone.model.image(&format!("{assets}/{picture}"));
    }
    assert!(
        failed(&phone, &format!("{assets}/99")),
        "there are too many"
    );

    for url in ["http://images.example", "intent://example", elsewhere] {
        phone.model.open(url);
    }
    assert_eq!(*phone.android.opened.lock().unwrap(), [elsewhere]);

    // A picture that says it has 10,000 by 10,000 pixels is not decoded.
    let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR");
    png.extend([0, 0, 0x27, 0x10, 0, 0, 0x27, 0x10, 8, 6, 0, 0, 0]);
    png.extend([0; 4]);
    assert!(decode(png).is_err());
}
