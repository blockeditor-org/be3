use be_sdk_beui::FrameChrome;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use be_sdk_beui::beui::{Pos2, Vec2};

use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_deterministic_game::{
    DeterministicGame, DeterministicGameContent, GameModuleContent, GameModuleFile,
};
use tabletop_api::{GameAction, GameActionOption};
use tabletop_host::Game;
use uuid::Uuid;

use crate::root::{DeterministicGameRoot, seats};
use be_sdk_beui::beui::{Key, Modifiers};

mod a_board_is_dragged_from_beside_a_bar_the_host_draws_over_it;
mod a_carried_piece_snaps_onto_a_square_it_can_move_to;
mod a_chess_move_is_played_with_the_keys_alone;
mod a_hidden_bar_is_back_while_it_asks_which_move_is_meant;
mod a_module_that_is_not_a_game_is_reported;
mod a_new_player_can_take_the_other_side;
mod a_piece_is_dragged_from_square_to_square;
mod a_pile_is_read_once_as_its_top_card;
mod a_played_card_flies_from_the_hand_to_the_discard_pile;
mod a_player_joins_by_clicking_the_deck_even_without_the_chrome;
mod a_promotion_asks_which_piece_to_become;
mod a_reply_leaves_the_keyboard_on_the_move_it_joins;
mod a_selected_piece_is_carried_to_a_square_from_the_keyboard;
mod a_staged_game_is_made_with_its_own_copy_of_the_module;
mod clicking_a_card_then_the_discard_pile_plays_it;
mod clicking_an_open_tile_places_a_mark;
mod clicking_the_draw_pile_draws_a_card;
mod consecutive_turns_of_one_player_share_a_cell;
mod dragging_a_card_onto_the_discard_pile_plays_it;
mod dropping_an_eight_asks_which_suit_to_call;
mod holding_a_square_and_drawing_with_another_finger_draws_an_arrow;
mod instant_motion_lands_cards_and_finishes_active_flights;
mod on_a_phone_the_moves_are_gathered_beside_the_fitted_board;
mod only_you_and_the_guests_you_brought_can_be_played_as;
mod resigning_asks_before_it_resigns;
mod right_dragging_draws_an_arrow_and_right_clicking_circles_a_square;
mod the_board_is_drawn_through_the_view_the_host_gives;
mod the_focus_goes_from_the_games_bar_to_what_it_asks_and_back;
mod the_history_lists_every_move_and_steps_back_through_it;
mod the_table_ends_in_the_result_and_a_banner_that_closes;

const ACCOUNT: Uuid = Uuid::from_u128(0x6465_742d_7465_7374_2d61_6363_6f75_6e74);
const OPPONENT: Uuid = Uuid::from_u128(0x6465_742d_7465_7374_2d6f_7070_6f6e_656e);
const TIC_TAC_TOE: &[u8] = include_bytes!(env!("TIC_TAC_TOE_WASM"));
const CHESS: &[u8] = include_bytes!(env!("CHESS_WASM"));
const CRAZY_8S: &[u8] = include_bytes!(env!("CRAZY_8S_WASM"));

fn editor(module: Vec<u8>) -> BeuiTest<DeterministicGameRoot> {
    editor_after(module, Vec::new())
}

fn editor_after(module: Vec<u8>, moves: Vec<GameAction>) -> BeuiTest<DeterministicGameRoot> {
    placed(module, moves, true)
}

fn placed(
    module: Vec<u8>,
    moves: Vec<GameAction>,
    in_viewport: bool,
) -> BeuiTest<DeterministicGameRoot> {
    let module_block = Uuid::new_v4();
    let block = Uuid::new_v4();
    let host = Host::default();
    host.set_editable(true);
    host.set_account_id(ACCOUNT);
    let mut harness = BeuiTest::new(open(&host, block));
    if in_viewport {
        harness = harness.in_viewport();
    }
    harness
        .store()
        .register(be_type_deterministic_game::registrations());
    harness.hold(
        None,
        DeterministicGameContent::new(&DeterministicGame::of(module_block)),
    );
    for played in moves {
        harness.edit::<DeterministicGameContent>(
            None,
            &DeterministicGame::play(played.actor, played.action),
        );
    }
    harness.hold(
        Some(module_block),
        GameModuleFile::from_file("game.wasm", module),
    );
    harness.run();
    harness
}

/// A game of chess whose next move promotes a pawn, at `game.tile.1.1`.
fn before_a_promotion() -> Vec<GameAction> {
    played(
        CHESS,
        &[
            (ACCOUNT, "a4"),
            (OPPONENT, "b5"),
            (ACCOUNT, "axb5"),
            (OPPONENT, "a6"),
            (ACCOUNT, "bxa6"),
            (OPPONENT, "Bb7"),
            (ACCOUNT, "axb7"),
            (OPPONENT, "Nc6"),
        ],
    )
}

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

/// Has the editor ask which of a move's choices is meant, by carrying what is at `from` to `to`, in
/// a wide window and a phone's. The table is where it was, and the game's bar clear of it.
fn asks_beside_the_table(
    module: &[u8],
    actions: &[GameAction],
    from: impl Fn(&BeuiTest<DeterministicGameRoot>) -> Pos2,
    to: &str,
) {
    for size in [Vec2::new(800.0, 600.0), PHONE] {
        let mut editor = editor_after(module.to_vec(), actions.to_vec()).with_size(size);
        editor.settle();
        let table = |editor: &BeuiTest<DeterministicGameRoot>| {
            ["game.board", "game.hand"]
                .into_iter()
                .filter(|part| editor.shown(part))
                .map(|part| editor.rect_of(part))
                .collect::<Vec<_>>()
        };
        let before = table(&editor);
        let (from, to) = (from(&editor), editor.rect_of(to).center());
        editor.drag(from, to);
        editor.settle();
        let whole = editor.rect_of("game.actions");
        let cancel = editor.rect_of("game.choice.cancel");
        if size != PHONE {
            assert!(
                whole.contains_rect(cancel),
                "all of it is seen: {cancel:?} in {whole:?}"
            );
        }
        assert_eq!(table(&editor), before, "the table moved in {size:?}");
        let bar = editor.rect_of("game.actions");
        assert!(
            before.iter().all(|part| !part.shrink(0.5).intersects(bar)),
            "the bar {bar:?} lies on {before:?} in {size:?}"
        );
    }
}

fn moves(harness: &BeuiTest<DeterministicGameRoot>) -> Vec<GameAction> {
    harness
        .content::<DeterministicGameContent>(None)
        .root()
        .moves
        .iter()
        .map(|played| GameAction {
            actor: played.actor,
            action: played.action.to_vec(),
        })
        .collect()
}

fn offered(module: &[u8], actions: &[GameAction], player: Uuid) -> Vec<GameActionOption> {
    Game::load(module)
        .expect("the test module is a game")
        .show(actions, player)
        .expect("the game answers")
        .actions
}

fn taken(module: &[u8], actions: &mut Vec<GameAction>, actor: Uuid, label: &str) {
    let option = offered(module, actions, actor)
        .into_iter()
        .find(|option| option.label == label)
        .unwrap_or_else(|| panic!("{label} is not offered"));
    actions.push(GameAction {
        actor,
        action: option.effect,
    });
}

fn dealt() -> Vec<GameAction> {
    dealt_against(OPPONENT)
}

fn dealt_against(opponent: Uuid) -> Vec<GameAction> {
    let mut actions = Vec::new();
    taken(CRAZY_8S, &mut actions, ACCOUNT, "Join the game");
    taken(CRAZY_8S, &mut actions, opponent, "Join the game");
    taken(CRAZY_8S, &mut actions, ACCOUNT, "Start the game");
    actions
}

fn a_plain_play(actions: &[GameAction]) -> GameActionOption {
    offered(CRAZY_8S, actions, ACCOUNT)
        .into_iter()
        .find(|option| option.label.starts_with("Play") && !option.label.contains("call"))
        .expect("the deal leaves a card that plays without calling a suit")
}

fn played(module: &[u8], moves: &[(Uuid, &str)]) -> Vec<GameAction> {
    let mut actions = Vec::new();
    for (actor, label) in moves {
        taken(module, &mut actions, *actor, label);
    }
    actions
}

fn on_the_card(harness: &BeuiTest<DeterministicGameRoot>, test_id: &str) -> Pos2 {
    harness.rect_of(test_id).min + Vec2::new(8.0, 40.0)
}
