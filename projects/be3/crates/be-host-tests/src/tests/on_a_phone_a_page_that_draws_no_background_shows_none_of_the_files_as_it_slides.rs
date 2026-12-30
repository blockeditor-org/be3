use super::*;

/// The triangle's app says that it draws no background of its own.
#[test]
fn on_a_phone_a_page_that_draws_no_background_shows_none_of_the_files_as_it_slides() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    open_triangle(&mut host, "Triangle");
    host.become_a_phone("390x844");
    host.wait("Pane \"Triangle\"");
    host.pause(600);
    host.run(&["settle"]);
    // At rest the page is drawn on the theme's background, clear of the triangle and what is over it.
    let rest = host.shot();
    let pixel = |(width, _, rgba): &(u32, u32, Vec<u8>), x: u32, y: u32| {
        let at = ((y * width + x) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    };
    let background = pixel(&rest, 385, 150);
    host.run(&["back", "left"]);
    host.run(&["back", "0.3"]);
    host.run(&["pause", "100"]);
    let sliding = host.shot();
    host.run(&["back", "cancel"]);
    // Beside the triangle, where the rows of the files beneath the page are.
    let page = (300..360).flat_map(|x| (150..370).map(move |y| (x, y)));
    let shown: Vec<_> = page
        .map(|(x, y)| (x, y, pixel(&sliding, x, y)))
        .filter(|(.., shown)| *shown != background)
        .collect();
    assert!(
        shown.is_empty(),
        "the files show through at {:?}",
        shown.first()
    );
    host.close();
}
