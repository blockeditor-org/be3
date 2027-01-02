use super::*;

/// A tall picture is as high as the page shows at once without the on-screen keyboard, which comes
/// up over it.
#[test]
fn on_a_phone_a_tall_picture_in_a_text_stays_as_high_as_the_keyboard_comes_up() {
    let path = picture_file("Tall.png", |path| {
        image::RgbImage::from_pixel(300, 1200, image::Rgb([40, 90, 200]))
            .save(path)
            .expect("the test writes the picture");
    });
    let mut host = HostTest::start(Options {
        // Its host has a keyboard of its own.
        epaper: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.become_a_phone("390x844");
    host.wait("Pane \"Text\"");
    host.pause(600);
    host.run(&["tap", "#text.surface"]);
    host.wait("#keyboard.close");
    host.type_text("above");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    host.wait("#picker.new.import");
    host.run(&["upload", &path, "#picker.new.import"]);
    host.run(&["leave"]);
    host.pause(600);
    host.wait("#text.embed.0");
    host.wait("#keyboard.close");
    host.run(&["settle"]);
    let typing = host.place("#text.embed.0");
    tap(&mut host, "#text.format.done");
    host.gone("#keyboard.close");
    host.run(&["settle"]);
    let (page, picture) = (host.place("#text.surface"), host.place("#text.embed.0"));
    assert_eq!((picture.2, picture.3), (typing.2, typing.3));
    assert!(
        (page.3 - 52.0..page.3 - 44.0).contains(&picture.3),
        "{picture:?} is seen whole in {page:?}"
    );
    host.close();
    let _ = std::fs::remove_file(&path);
}
