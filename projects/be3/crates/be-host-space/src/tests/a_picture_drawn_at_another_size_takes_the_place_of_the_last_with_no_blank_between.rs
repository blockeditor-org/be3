use super::*;

/// As a window is resized, over and over, while the root draws on its own thread: each of its
/// frames shows the picture as one of the sizes, and the host, which empties the one withdrawn
/// only as it is given it back, is given each back.
#[test]
fn a_picture_drawn_at_another_size_takes_the_place_of_the_last_with_no_blank_between() {
    let host = Host::start();
    host.press(be_space_testing::DRAWS_ON);
    host.ask(Duration::ZERO, Pace::Own(Some(Duration::ZERO)));
    host.offer(0);
    host.space.show(vec![shown(Some(0))], Vec::new());
    while !host.shows_the_last(&host.drawn()) {}

    let mut given_back = 0;
    for size in 1..60 {
        host.space.offer(size - 1, None);
        // Another part of its frame each time.
        for _ in 0..size * 500 {
            std::hint::spin_loop();
        }
        host.offer(size);
        host.space.show(vec![shown(Some(size))], Vec::new());
        while given_back < size {
            let taken = host.space.take().expect("it draws");
            for image in &host.space.take_withdrawn(taken.heard) {
                host.fill(image, wgpu::Color::TRANSPARENT);
                given_back += 1;
            }
            if let Some(drawn) = taken.drawn {
                assert!(
                    host.shows_the_last(&drawn),
                    "a frame shows no picture as size {size} takes the place of the last"
                );
            }
        }
    }
    assert_eq!(host.space.images().len(), 1, "it holds only the last");
}
