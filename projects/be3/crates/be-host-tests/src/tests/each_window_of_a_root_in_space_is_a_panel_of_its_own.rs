use be_wasm_root_testing::{SECOND_COLOR, SECOND_PRESSED};

use super::*;

/// The middle of what the window shows of `SECOND_COLOR`, which only the root's second window
/// draws, if it shows any.
fn second(host: &mut HostTest) -> Option<(usize, usize)> {
    let (width, _, rgba) = host.shot();
    let shown: Vec<(usize, usize)> = rgba
        .chunks_exact(4)
        .enumerate()
        .filter(|(_, pixel)| {
            let mut channels = pixel[..3].iter().zip(&SECOND_COLOR[..3]);
            channels.all(|(shown, second)| shown.abs_diff(*second) <= 24)
        })
        .map(|(at, _)| (at % width as usize, at / width as usize))
        .collect();
    let count = shown.len();
    (count > 0).then(|| {
        let sum = shown.iter().fold((0, 0), |(x, y), at| (x + at.0, y + at.1));
        (sum.0 / count, sum.1 / count)
    })
}

/// A window a root in space opens is a panel beside its first, which shows its own picture and
/// takes its own presses, by the root's id for it and in its points; closed, it is gone.
#[test]
fn each_window_of_a_root_in_space_is_a_panel_of_its_own() {
    let mut host = HostTest::root(
        be_wasm_root_testing::ENTRY,
        Options {
            gpu: true,
            space: Some(be_host_root::BE_SPACE),
            ..Options::default()
        },
    );
    host.run(&["settle"]);
    host.run(&["click", "550,360"]);
    assert_eq!(second(&mut host), None, "the root opened no window yet");
    host.key("F11");
    host.run(&["settle"]);
    let (x, y) = second(&mut host).expect("the second window's panel shows its picture");
    host.run(&["click", &format!("{x},{y}")]);
    host.wait(SECOND_PRESSED);
    host.key("F11");
    host.run(&["settle"]);
    assert_eq!(second(&mut host), None, "the closed window's panel is gone");
    host.close();
}
