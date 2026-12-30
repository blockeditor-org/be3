use be_sdk_beui::StagedFiles;
use be_sdk_beui::beui::styled::Root;
use std::cell::RefCell;
use std::rc::Rc;

use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{BlockParent, ContentProjection, Creation, Editor, EditorExt, LiveExt};
use be_type_deterministic_game::{
    DeterministicGame, DeterministicGameContent, GameModuleContent, GameModuleFile,
};
use tabletop_api::GameAction;
use tabletop_host::{Game, Session};
use uuid::Uuid;

pub(crate) mod ui;

use ui::{Ending, Game as GameView, GameModel, GameSnapshot, Seat, Table, Turn};

const GUEST: u64 = 0x6775_6573_7473;

/// What is said of a module that no game can be loaded from, whose reason is for whoever builds it.
pub(crate) const NOT_PLAYABLE: &str = "This file can't be played as a game.";

struct Loaded {
    module: Uuid,
    revision: u64,
    game: Option<Game>,
    live: Option<Session>,
    past: Option<Session>,
}

struct BlockGame {
    editor: Editor,
    block: ContentProjection<DeterministicGameContent>,
    account: Uuid,
    player: Signal<Uuid>,
    shown: Signal<Option<usize>>,
    seats: RefCell<Vec<Uuid>>,
    module: RefCell<Option<(Uuid, ContentProjection<GameModuleContent>)>>,
    loaded: RefCell<Option<Loaded>>,
}

impl BlockGame {
    fn new(editor: Editor) -> Self {
        let account = editor.account_id();
        let block = editor.content_signal::<DeterministicGameContent>(editor.block_id());
        let player = create_signal(account);
        let shown = create_signal(None);
        Self {
            editor,
            block,
            account,
            player,
            shown,
            seats: RefCell::new(Vec::new()),
            module: RefCell::new(None),
            loaded: RefCell::new(None),
        }
    }

    fn follow(&self, module: Uuid) {
        if self
            .module
            .borrow()
            .as_ref()
            .is_some_and(|(followed, _)| *followed == module)
        {
            return;
        }
        let projection = self.editor.content_signal::<GameModuleContent>(module);
        *self.module.borrow_mut() = Some((module, projection));
        *self.loaded.borrow_mut() = None;
    }

    fn snapshot(&self) -> GameSnapshot {
        let read = self.block.read(|game| {
            let game = game.root();
            let actions: Vec<GameAction> = game
                .moves
                .iter()
                .map(|played| GameAction {
                    actor: played.actor,
                    action: played.action.to_vec(),
                })
                .collect();
            (game.module.map(Uuid::from), actions)
        });
        let (module, actions) = match read {
            Ok(read) => read,
            Err(pending) => return waiting(pending),
        };
        let Some(module) = module else {
            return GameSnapshot::Error("this game has no module to play".to_owned());
        };

        self.follow(module);
        let (_, projection) = self.module.borrow().expect("the module was followed");
        let revision = match projection.revision() {
            Ok(revision) => revision,
            Err(pending) => return waiting(pending),
        };
        let stale = self
            .loaded
            .borrow()
            .as_ref()
            .is_none_or(|loaded| loaded.module != module || loaded.revision != revision);
        if stale {
            let game = match projection.payload().get() {
                Ok(data) => Game::load(&data).ok(),
                Err(pending) => return waiting(pending),
            };
            *self.loaded.borrow_mut() = Some(Loaded {
                module,
                revision,
                game,
                live: None,
                past: None,
            });
        }

        let mut loaded = self.loaded.borrow_mut();
        let Loaded {
            game, live, past, ..
        } = loaded.as_mut().expect("the module was just loaded");
        let game = match game {
            Some(game) => &*game,
            None => return GameSnapshot::Error(NOT_PLAYABLE.to_owned()),
        };
        let seats = seats(self.account, &actions);
        let player = Some(self.player.get())
            .filter(|player| seats.contains(player))
            .unwrap_or(self.account);
        let newcomer = seats.last().copied();
        let seat = Seat {
            names: seats
                .iter()
                .map(|seated| match Some(*seated) == newcomer {
                    true => "New player".to_owned(),
                    false => self.name(*seated, &actions),
                })
                .collect(),
            playing: seats
                .iter()
                .position(|seated| *seated == player)
                .expect("the player is seated"),
        };
        *self.seats.borrow_mut() = seats;
        let live = match follow(game, live, &actions).and_then(|session| session.show(player)) {
            Ok(screen) => screen,
            Err(error) => return GameSnapshot::Error(error),
        };
        let history: Vec<Turn> = live
            .history
            .iter()
            .map(|turn| Turn {
                description: turn.description.clone(),
                player: self.name(turn.actor, &actions),
                column: turn.column,
            })
            .collect();
        let table = Table {
            columns: live.columns.to_vec(),
            history,
            ending: live.ending.as_ref().map(|ending| Ending {
                score: ending.score.clone(),
                description: live.description.clone(),
            }),
        };
        let shown = self
            .shown
            .get()
            .filter(|shown| *shown < table.history.len());
        let editable = self.editor.editable().get();
        let Some(shown) = shown else {
            return GameSnapshot::screen(live, seat, editable, table, None);
        };
        let until = match shown {
            0 => 0,
            shown => live.history[shown - 1].entry as usize + 1,
        };
        match follow(game, past, &actions[..until]).and_then(|session| session.show(player)) {
            Ok(mut past) => {
                past.actions.clear();
                GameSnapshot::screen(past, seat, false, table, Some(shown))
            }
            Err(error) => GameSnapshot::Error(error),
        }
    }

    fn name(&self, actor: Uuid, actions: &[GameAction]) -> String {
        if actor == self.account {
            return "You".to_owned();
        }
        if let Some(guest) = guest_number(self.account, actor) {
            return format!("Guest {guest}");
        }
        let mut others: Vec<Uuid> = Vec::new();
        for action in actions {
            if action.actor != self.account
                && guest_number(self.account, action.actor).is_none()
                && !others.contains(&action.actor)
            {
                others.push(action.actor);
            }
        }
        let position = others
            .iter()
            .position(|other| *other == actor)
            .unwrap_or(others.len());
        format!("Player {}", position + 2)
    }
}

impl GameModel for BlockGame {
    fn choose(&self, effect: Vec<u8>) {
        let player = self.player.get_untracked();
        let player = if self.seats.borrow().contains(&player) {
            player
        } else {
            self.account
        };
        self.block.operate(DeterministicGame::play(player, effect));
    }

    fn play_as(&self, seat: usize) {
        let player = self.seats.borrow().get(seat).copied();
        if let Some(player) = player {
            self.player.set(player);
        }
    }

    fn show_turns(&self, turns: Option<usize>) {
        self.shown.set(turns);
    }
}

fn waiting(pending: Pending) -> GameSnapshot {
    match pending {
        Pending::Loading => GameSnapshot::Loading,
        Pending::Failed(error) => GameSnapshot::Error(error),
    }
}

pub struct DeterministicGameRoot;

#[component]
impl be_sdk_beui::BeuiRoot for DeterministicGameRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let game = store(BlockGame::new(editor));
        let snapshot = create_signal(GameSnapshot::Loading);
        create_effect(move || snapshot.set(game.value().snapshot()));
        let model: Rc<dyn GameModel> = game.value();
        let model = store(model);
        view! {
            <Root>
                <GameView editor game={model} snapshot={snapshot.read_only()} />
            </Root>
        }
    }

    /// A game the app was staged with (`games/<template>.wasm`), which goes with its own copy of
    /// that module.
    async fn create_block(creation: Creation) -> Result<Uuid, String> {
        let editor = creation.editor();
        let file = format!("{}.wasm", creation.template());
        let read = StagedFiles::of(editor).read_data(format!("games/{file}"));
        let data = read.await.ok_or("the app stopped")?;
        let module = GameModuleFile::from_file(file, data.map_err(|error| error.to_string())?);
        let module = editor.create(&module, BlockParent::Detached);
        let game = creation.create(&DeterministicGameContent::new(&DeterministicGame::of(
            module,
        )));
        editor.set_parent(module, BlockParent::Block(game));
        Ok(game)
    }
}

fn follow<'a>(
    game: &Game,
    slot: &'a mut Option<Session>,
    actions: &[GameAction],
) -> Result<&'a mut Session, String> {
    if slot
        .as_ref()
        .is_none_or(|session| !actions.starts_with(session.played()))
    {
        *slot = Some(game.start()?);
    }
    let session = slot.as_mut().expect("a session was just started");
    let played = session.played().len();
    for action in &actions[played..] {
        session.play(action)?;
    }
    Ok(session)
}

pub(crate) fn seats(account: Uuid, actions: &[GameAction]) -> Vec<Uuid> {
    let mut guests: Vec<u64> = actions
        .iter()
        .filter_map(|action| guest_number(account, action.actor))
        .collect();
    guests.sort_unstable();
    guests.dedup();
    let newcomer = (1..)
        .find(|guest| !guests.contains(guest))
        .expect("there is always another guest");
    let mut seats = vec![account];
    seats.extend(guests.into_iter().map(|guest| guest_of(account, guest)));
    seats.push(guest_of(account, newcomer));
    seats
}

fn guest_of(account: Uuid, guest: u64) -> Uuid {
    let (high, low) = account.as_u64_pair();
    Uuid::from_u64_pair(high ^ GUEST, low ^ guest)
}

fn guest_number(account: Uuid, actor: Uuid) -> Option<u64> {
    let (high, low) = account.as_u64_pair();
    let (actor_high, actor_low) = actor.as_u64_pair();
    (actor_high == high ^ GUEST && actor_low != low).then_some(actor_low ^ low)
}
