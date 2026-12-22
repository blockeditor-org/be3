use std::sync::OnceLock;

use tabletop_host::{Game, GameAction, GameScreen};
use uuid::Uuid;

use super::cell_label;

mod a_session_takes_one_move_at_a_time_and_shows_anyone;
mod draw_ends_the_game_with_no_actions;
mod first_and_second_actors_become_x_and_o;
mod invalid_action_index_is_ignored;
mod marks_are_drawn_on_the_board_and_open_tiles_are_clicked;
mod out_of_turn_action_is_ignored;
mod spectator_sees_no_actions;
mod winning_line_ends_the_game;

fn game() -> &'static Game {
    static GAME: OnceLock<Game> = OnceLock::new();
    GAME.get_or_init(|| {
        Game::load(include_bytes!(env!("GAME_WASM"))).expect("this crate builds its own module")
    })
}

fn show(actions: &[GameAction], player: Uuid) -> GameScreen {
    game()
        .show(actions, player)
        .expect("the module answers every screen it is asked for")
}

fn play(actions: &[GameAction], actor: Uuid, cell: u8) -> GameAction {
    let label = cell_label(cell as usize);
    let screen = show(actions, actor);
    let option = screen
        .actions
        .into_iter()
        .find(|option| option.label == label)
        .unwrap_or_else(|| panic!("{label} is not a legal move for {actor}"));
    GameAction {
        actor,
        action: option.effect,
    }
}

fn attempt(actor: Uuid, index: u32) -> GameAction {
    GameAction {
        actor,
        action: be_wasm_schema::encode(&index).unwrap(),
    }
}
