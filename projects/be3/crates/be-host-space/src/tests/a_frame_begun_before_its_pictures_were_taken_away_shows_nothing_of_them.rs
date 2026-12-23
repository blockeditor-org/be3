use super::*;

/// As the session locks, the host empties the pictures at any point of the frames the root draws
/// on its own thread, one after another: from then on the host is given none that shows them,
/// though the root goes on drawing the picture it was given.
#[test]
fn a_frame_begun_before_its_pictures_were_taken_away_shows_nothing_of_them() {
    let host = Host::start();
    host.press(be_space_testing::DRAWS_ON);
    host.ask(Duration::ZERO, Pace::Own(Some(Duration::ZERO)));
    for round in 0..30 {
        let picture = host.show();
        while !host.red(&host.drawn()) {}
        // Another part of its frame each time.
        for _ in 0..round * 1000 {
            std::hint::spin_loop();
        }
        host.fill(&picture, wgpu::Color::TRANSPARENT);
        host.space.offer(IMAGE, None);
        host.space.conceal();
        host.space.show(vec![shown(None)], Vec::new());
        for _ in 0..3 {
            assert!(
                !host.red(&host.drawn()),
                "round {round}: a frame shows what was taken away"
            );
        }
    }
}
