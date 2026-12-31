use super::*;

const CARD: &str = "GenericContainer #infinite-canvas.entity.";
const BOARD: &str = "#game.board";
const CANVAS_TOOLS: &str = "#infinite-canvas.dock";

#[test]
fn a_game_on_a_canvas_is_played_in_place() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.click("#infinite-canvas.dock.block");
    choose_type(&mut host, "Chess");
    host.wait("#game.tile.4.6");
    host.gone("#editor.loading");
    host.run(&["settle"]);
    let card = host.place(CARD);
    let away = format!("{:.0},{:.0}", card.0 - 60.0, card.1 + card.3 / 2.0);
    host.run(&["click", &away]);
    host.run(&["settle"]);

    assert!(
        !host.shown("#game.history") && !host.shown("#game.actions"),
        "on the canvas the game shows only its board"
    );
    assert!(host.shown(CANVAS_TOOLS));
    let card = host.place(CARD);
    let board = host.place(BOARD);
    host.snapshot("a_game_on_a_canvas_shows_only_its_board");

    let center = |(x, y, width, height): (f32, f32, f32, f32)| {
        format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0)
    };
    let from = center(host.place("#game.tile.4.6"));
    let to = center(host.place("#game.tile.4.4"));
    host.run(&["down", &from]);
    host.run(&["move", &to]);
    host.run(&["up", &to]);
    host.run(&["settle"]);
    host.snapshot("a_game_on_a_canvas_is_played_in_place");
    assert!(host.shown(CANVAS_TOOLS), "the canvas keeps its bars");
    assert_eq!(host.place(CARD), card, "the canvas does not move");
    assert_eq!(host.place(BOARD), board, "and neither does the game");
    host.close();
}
