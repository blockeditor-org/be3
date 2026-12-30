use super::Game;

#[test]
fn load_rejects_bytes_that_are_not_webassembly() {
    let Err(error) = Game::load(&[0, 1, 2, 3]) else {
        panic!("four arbitrary bytes loaded as a game");
    };

    assert_eq!(error, "This file is not a game module, or is damaged.");
}
