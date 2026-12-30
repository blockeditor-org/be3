use std::rc::Rc;

use be_sdk_beui::Fit;
use be_sdk_beui::beui::canvas::Interactive;
use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarInset, DockBarSurface, DockBarTools};
use be_sdk_beui::beui::dock::{DockAlign, DockBarPlacement, DockEdge};
use be_sdk_beui::beui::dock::{DockBar, DockPane, DockSplit, DockTab, Docking, use_dock_bar};
use be_sdk_beui::beui::icons::{ICON_CHECK, ICON_FLAG, ICON_X};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Vec2};
use be_sdk_beui::{Editor, EditorExt, LiveExt, LoadingPane};
use tabletop_api::{Board, Choice, Control, GameActionOption, GameScreen, Gesture, Spot};

mod annotations;
mod board;
mod hand;
mod layout;
mod motion;
pub(crate) mod moves;
mod play;
mod skin;

use beui::{Align, Direction};
use board::Stage;
use layout::Layout;
use moves::MoveTable;
use play::Play;

const STAGE: &str = "stage";
const ACTIONS: &str = "actions";
const BANNER_MARGIN: Space = Space::Lg;

pub(crate) trait GameModel {
    fn choose(&self, effect: Vec<u8>);
    fn play_as(&self, seat: usize);
    fn show_turns(&self, turns: Option<usize>);
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct Action {
    index: usize,
    label: String,
    gesture: Option<Gesture>,
    choice: Option<Choice>,
    effect: Vec<u8>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Seat {
    pub(crate) names: Vec<String>,
    pub(crate) playing: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Turn {
    pub(crate) description: String,
    pub(crate) player: String,
    pub(crate) column: Option<u32>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Ending {
    pub(crate) score: Option<String>,
    pub(crate) description: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Table {
    pub(crate) columns: Vec<String>,
    pub(crate) history: Vec<Turn>,
    pub(crate) ending: Option<Ending>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Screen {
    board: Board,
    actions: Vec<Action>,
    seat: Seat,
    editable: bool,
    table: Table,
    shown: Option<usize>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum GameSnapshot {
    #[default]
    Loading,
    Error(String),
    Screen(Screen),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Shape {
    Loading,
    Error,
    Screen,
}

impl GameSnapshot {
    fn shape(&self) -> Shape {
        match self {
            Self::Loading => Shape::Loading,
            Self::Error(_) => Shape::Error,
            Self::Screen(_) => Shape::Screen,
        }
    }

    fn as_error(&self) -> String {
        match self {
            Self::Error(error) => error.clone(),
            _ => String::new(),
        }
    }

    fn as_screen(&self) -> Screen {
        match self {
            Self::Screen(screen) => screen.clone(),
            _ => Screen::default(),
        }
    }

    pub(crate) fn screen(
        screen: GameScreen,
        seat: Seat,
        editable: bool,
        table: Table,
        shown: Option<usize>,
    ) -> Self {
        Self::Screen(Screen {
            board: *screen.board,
            actions: screen
                .actions
                .into_iter()
                .enumerate()
                .map(
                    |(
                        index,
                        GameActionOption {
                            label,
                            gesture,
                            choice,
                            effect,
                        },
                    )| Action {
                        index,
                        label,
                        gesture,
                        choice,
                        effect,
                    },
                )
                .collect(),
            seat,
            editable,
            table,
            shown,
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Steps {
    game: Stored<Rc<dyn GameModel>>,
    count: Memo<usize>,
    shown: Memo<usize>,
}

impl Steps {
    pub(crate) fn show(&self, shown: usize) {
        let count = self.count.get_untracked();
        self.game
            .value()
            .show_turns((shown < count).then_some(shown));
    }

    pub(crate) fn first(&self) {
        self.show(0);
    }

    pub(crate) fn previous(&self) {
        self.show(self.shown.get_untracked().saturating_sub(1));
    }

    pub(crate) fn next(&self) {
        self.show(self.shown.get_untracked() + 1);
    }

    pub(crate) fn last(&self) {
        self.show(self.count.get_untracked());
    }
}

#[component]
pub(crate) fn Game(
    editor: Editor,
    game: Stored<Rc<dyn GameModel>>,
    snapshot: ReadSignal<GameSnapshot>,
) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Keyed
                value={snapshot}
                key={|snapshot: &GameSnapshot| snapshot.shape()}
            >|snapshot: ReadSignal<GameSnapshot>|
                <ListItem grow=1.0>
                    <GameShape editor game snapshot />
                </ListItem>
            </Keyed>
        </List>
    }
}

#[component]
fn GameShape(
    editor: Editor,
    game: Stored<Rc<dyn GameModel>>,
    snapshot: ReadSignal<GameSnapshot>,
) -> NodeId {
    view! {
        <List spacing=Space::None>
            {match snapshot.get_untracked().shape() {
                Shape::Loading => view! {
                    <ListItem grow=1.0>
                        <LoadingPane label="Loading the game" />
                    </ListItem>
                },
                Shape::Error => view! {
                    <ListItem>
                        <GameError editor snapshot={snapshot} />
                    </ListItem>
                },
                Shape::Screen => view! {
                    <ListItem grow=1.0>
                        <GamePlay editor={editor} game={game} snapshot={snapshot} />
                    </ListItem>
                },
            }}
        </List>
    }
}

/// The size of what stands for a game that cannot be played, for a card of it on a canvas.
const ERROR_SIZE: Vec2 = Vec2::new(560.0, 560.0);

#[component]
fn GameError(editor: Editor, snapshot: ReadSignal<GameSnapshot>) -> NodeId {
    editor.set_intrinsic_size(ERROR_SIZE);
    let error = create_memo(move || snapshot.get().as_error());
    view! {
        <Card>
            <List spacing=Space::Md>
                <Text style=TextStyle::HEADING>"Game unavailable"</Text>
                <Text color=TextColor::Muted @test_id={"game.error"}>{error}</Text>
            </List>
        </Card>
    }
}

#[derive(Clone, Copy)]
struct Panel {
    game: Stored<Rc<dyn GameModel>>,
    controls: Memo<Vec<Action>>,
    editable: Memo<bool>,
    seat: Memo<Seat>,
    table: Memo<Table>,
    shown: Memo<usize>,
    steps: Steps,
}

#[component]
fn GamePlay(
    editor: Editor,
    game: Stored<Rc<dyn GameModel>>,
    snapshot: ReadSignal<GameSnapshot>,
) -> NodeId {
    let screen = create_memo(move || snapshot.get().as_screen());
    let actions = create_memo(move || screen.get().actions);
    let editable = create_memo(move || screen.get().editable);
    let board = create_memo(move || screen.get().board);
    let seat = create_memo(move || screen.get().seat);
    let table = create_memo(move || screen.get().table);
    let count = create_memo(move || table.with(|table| table.history.len()));
    let shown = create_memo(move || screen.get().shown.unwrap_or(count.get()));
    let controls = create_memo(move || {
        actions
            .get()
            .into_iter()
            .filter(|action| matches!(action.gesture, None | Some(Gesture::Control(_))))
            .collect::<Vec<_>>()
    });
    let selected = create_linked_signal(move || {
        actions.track();
        None::<Spot>
    });
    let choices = create_linked_signal(move || {
        actions.track();
        Vec::<Action>::new()
    });
    // Nothing is carried until the stage, whose drop site gives this, is built.
    let over = create_signal(None).read_only();
    let play = Play {
        game,
        actions,
        editable,
        selected,
        choices,
        over,
    };
    let drawn = create_memo(move || board.with(Layout::of));
    let hand = create_memo(move || board.with(|board| board.hand.clone()));
    // Said once it is known, never a guess before: a card for the game takes the first size it hears.
    create_effect(move || {
        let size = drawn.with(|layout| layout.size);
        if size.x > 0.0 && size.y > 0.0 {
            editor.set_intrinsic_size(size);
        }
    });
    let world = editor.world().signal();
    editor.keep_fitted(|| Some(Fit::World));
    let layout = create_memo(move || drawn.with(|layout| layout.centered_in(world.get())));
    let steps = Steps { game, count, shown };
    let panel = Panel {
        game,
        controls,
        editable,
        seat,
        table,
        shown,
        steps,
    };
    let stage = NodeRef::new();
    editor.frame(&stage);
    let chrome = editor.chrome_shown().signal();
    view! {
        <List spacing=Space::None>
            <Show
                value={chrome}
                fallback={move || view! {
                    <ListItem grow=1.0>
                        <Stage content={stage} editor play drawn layout hand steps />
                    </ListItem>
                }}
            >
                <ListItem grow=1.0>
                    <GameDock editor stage play drawn layout hand panel />
                </ListItem>
            </Show>
            <Banner anchor={stage} table />
        </List>
    }
}

#[component]
fn GameDock(
    editor: Editor,
    stage: NodeRef,
    play: Play,
    drawn: Memo<Layout>,
    layout: Memo<Layout>,
    hand: Memo<Vec<tabletop_api::board::HandCard>>,
    panel: Panel,
) -> NodeId {
    let steps = panel.steps;
    let Panel { table, shown, .. } = panel;
    view! {
        <Docking>
            <DockSplit>
                <DockPane stage=true>
                    <DockTab id=STAGE>
                        <Stage content={stage} editor play drawn layout hand steps />
                    </DockTab>
                </DockPane>
                <DockPane>
                    <DockTab title="History">
                        <MoveTable @test_id={"game.history"} table shown steps />
                    </DockTab>
                </DockPane>
            </DockSplit>
            <DockBar
                id=ACTIONS
                parent=STAGE
                placement={DockBarPlacement::Beside(DockEdge::Top, DockAlign::Start)}
            >
                <ActionBar panel play />
            </DockBar>
        </Docking>
    }
}

/// The game's bar beside the table, which asks which of a move's `choices` is meant in the place of
/// what else it holds, so that nothing of the table moves or is covered. One the person has hidden
/// is back for as long as it asks.
#[component]
fn ActionBar(panel: Panel, play: Play) -> NodeId {
    let Panel {
        game,
        seat,
        controls,
        editable,
        ..
    } = panel;
    // What stands in the place of the one that held the focus takes it.
    let tools = [NodeRef::new(), NodeRef::new(), NodeRef::new()];
    let [picker, others, choices] = tools;
    let asked = create_memo(move || {
        let holds = |tools: &NodeRef| tools.try_get().is_some_and(|tools| tools.focus_is_within());
        (!play.choices.with(Vec::is_empty), tools.iter().any(holds))
    });
    let choosing = create_memo(move || asked.get().0);
    let hand_on = move |to: NodeRef| {
        if asked.get_untracked().1 {
            to.get().focus_into();
        }
    };
    let label = create_memo(move || match choosing.get() {
        true => "Choices".to_owned(),
        false => "Game".to_owned(),
    });
    let bar = use_dock_bar();
    create_effect(move || {
        let Some(bar) = bar.filter(|bar| choosing.get() && untrack(|| bar.is_hidden())) else {
            return;
        };
        bar.show();
        on_cleanup(move || bar.hide());
    });
    view! {
        <DockBarSurface label spacing=Space::Sm @test_id={"game.actions"}>||
            <Frame @test_id={"game.actions.grip"}>
                <DockBarGrip />
            </Frame>
            <Show
                value={choosing}
                fallback={move || {
                    let tools = view! {
                        <DockBarInset>
                            <SeatPicker @node_ref=&picker game seat />
                        </DockBarInset>
                        <Controls @node_ref=&others game controls editable />
                    };
                    hand_on(picker);
                    tools
                }}
            >
                {{
                    let tools = view! {
                        <ChoiceButtons @node_ref=&choices play />
                    };
                    hand_on(choices);
                    tools
                }}
            </Show>
        </DockBarSurface>
    }
}

#[component]
fn SeatPicker(game: Stored<Rc<dyn GameModel>>, seat: Memo<Seat>) -> NodeId {
    let names = create_memo(move || seat.get().names);
    let seat_keys = create_memo(move || (0..names.with(Vec::len)).collect::<Vec<_>>());
    let playing = create_memo(move || Some(seat.get().playing));
    let seated = move |seat: Option<usize>| {
        if let Some(seat) = seat {
            game.value().play_as(seat);
        }
    };
    view! {
        <List spacing=Space::None>
            <ListItem shrink=1.0>
                <Select
                    options={view! {
                        <ForEach value={seat_keys}>|seat: usize| {
                            let label = create_memo(move || {
                                names.with(|names| names.get(seat).cloned().unwrap_or_default())
                            });
                            view! {
                                <ChoiceItem value=seat label />
                            }
                        }</ForEach>
                    }}
                    selected={Binding::new(playing, seated)}
                    label="Playing as"
                    @test_id={"game.player"}
                />
            </ListItem>
        </List>
    }
}

#[component]
fn Controls(
    game: Stored<Rc<dyn GameModel>>,
    controls: Memo<Vec<Action>>,
    editable: Memo<bool>,
) -> NodeId {
    view! {
        <DockBarTools>||
            <ForEach value={controls}>|action: Action|
                <ControlButton game action editable={editable} />
            </ForEach>
        </DockBarTools>
    }
}

#[component]
fn ControlButton(game: Stored<Rc<dyn GameModel>>, action: Action, editable: Memo<bool>) -> NodeId {
    let disabled = create_memo(move || !editable.get());
    let confirming = create_signal(false);
    let glyph = match action.gesture {
        Some(Gesture::Control(Control::Resign)) => ICON_FLAG,
        _ => ICON_CHECK,
    };
    let index = action.index;
    let label = action.label.clone();
    let question = format!("{label}?");
    let choose = move || {
        confirming.set(false);
        game.value().choose(action.effect.clone());
    };
    view! {
        <List spacing=Space::None>
            <Button
                icon_only=true
                glyph
                label={label.clone()}
                disabled={disabled}
                @test_id={format!("game.control.{index}")}
                on_click={move || confirming.set(true)}
            />
            <Dialog
                open={confirming}
                kind=DialogKind::Alert
                title={question}
                id={format!("game.control.{index}")}
                actions={vec![
                    DialogAction::destructive(label, choose).disabled(disabled),
                    DialogAction::cancel("Cancel"),
                ]}
                on_dismiss={move || confirming.set(false)}
            >
                <DialogMessage text="You give up this game, which can't be taken back." />
            </Dialog>
        </List>
    }
}

#[component]
fn Banner(anchor: NodeRef, table: Memo<Table>) -> NodeId {
    let ending = create_memo(move || table.with(|table| table.ending.clone()));
    let dismissed = create_signal(false);
    create_effect(move || {
        if ending.with(Option::is_none) {
            dismissed.set(false);
        }
    });
    let text = create_memo(move || {
        ending.with(|ending| {
            ending
                .as_ref()
                .map(|ending| match &ending.score {
                    Some(score) => format!("{score}  {}", ending.description),
                    None => ending.description.clone(),
                })
                .unwrap_or_default()
        })
    });
    let color = TextColor::Default;
    view! {
        <Floating anchor open={move || ending.with(Option::is_some) && !dismissed.get()}>
            <Frame padding=BANNER_MARGIN>
                <Frame
                    fill=ColorRole::Surface
                    radius={Radius::Tab}
                    padding={Padding::symmetric(Space::Lg, Space::Md)}
                    border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                    @test_id={"game.banner"}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                        <Text size=TextSize::Lg weight=Weight::Bold color={color}>{text}</Text>
                        <Interactive capture_presses=true>
                            <Toolbar>||
                                <Button
                                    icon_only=true
                                    glyph=ICON_X
                                    label="Close"
                                    @test_id={"game.banner.close"}
                                    on_click={move || dismissed.set(true)}
                                />
                            </Toolbar>
                        </Interactive>
                    </List>
                </Frame>
            </Frame>
        </Floating>
    }
}

#[component]
fn ChoiceButtons(play: Play) -> NodeId {
    let choices = play.choices;
    let question = create_memo(move || {
        choices.with(|choices| {
            let choice = choices.first().and_then(|action| action.choice.as_ref());
            choice
                .map(|choice| choice.question.clone())
                .unwrap_or_default()
        })
    });
    let cancel = move || play.cancel();
    view! {
        <DockBarTools>||
            <DockBarInset>
                <Text @test_id={"game.question"}>{question}</Text>
            </DockBarInset>
            <ForEach value={choices}>|action: Action| {
                let index = action.index;
                let answer = action.choice.as_ref().map(|choice| choice.answer.clone());
                view! {
                    <Button
                        label={answer.unwrap_or_else(|| action.label.clone())}
                        role=ButtonRole::Primary
                        @test_id={format!("game.choice.{index}")}
                        on_click={move || play.choose(&action)}
                    />
                }
            }</ForEach>
            <Button label="Cancel" @test_id={"game.choice.cancel"} on_click={cancel} />
        </DockBarTools>
    }
}
