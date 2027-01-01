use be_sdk_beui::be_block_content::metadata::{ICON, ICON_COLOR};
use be_sdk_beui::be_sdk_ui::BlockTypes;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::icons::{ALL, ICON_SEARCH, named};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Color32, NodeId, TextAlign};
use be_sdk_beui::placer::Placer;
use be_sdk_beui::{BlockInfo, BlockQuery, DialogAnswer, Editor, LiveExt};
use uuid::Uuid;

use beui::{Align, Align2, Direction};

const SPACING: Space = Space::Md;
const COLUMNS: usize = 8;
const TILE: Size = Size::Xl;
const TILE_SPACING: Space = Space::Xs;
const SWATCH_SPACING: Space = Space::Xs2;
const NEUTRAL: [u8; 3] = [135, 139, 148];
const SHEET_HEIGHT: Size = Size::Custom(560.0);

pub(crate) const COLORS: [(&str, [u8; 3]); 8] = [
    ("Blue", [65, 145, 210]),
    ("Green", [44, 158, 128]),
    ("Purple", [155, 112, 211]),
    ("Orange", [211, 126, 59]),
    ("Pink", [203, 91, 125]),
    ("Teal", [64, 155, 173]),
    ("Gold", [172, 145, 47]),
    ("Gray", NEUTRAL),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tile {
    Default,
    Icon(&'static str),
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    icon: Option<&'static str>,
    color: Option<[u8; 3]>,
    type_icon: Option<Glyph>,
    type_color: Option<[u8; 3]>,
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(crate) fn matching(search: &str) -> Vec<&'static str> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let (mut named, mut tagged) = (Vec::new(), Vec::new());
    for icon in ALL {
        if words.iter().all(|word| icon.name.contains(word.as_str())) {
            named.push(icon.name);
        } else if words
            .iter()
            .all(|word| icon.name.contains(word.as_str()) || icon.tags.contains(word.as_str()))
        {
            tagged.push(icon.name);
        }
    }
    named.extend(tagged);
    named
}

/// What the block was called and looked like as the panel opened, which leaving it without saving
/// puts back.
#[derive(Clone, Debug, PartialEq)]
struct Before {
    name: Option<String>,
    icon: Option<String>,
    color: Option<[u8; 3]>,
}

impl Before {
    fn of(info: &BlockInfo) -> Self {
        Self {
            name: info.name(),
            icon: info.metadata.get(&ICON),
            color: info.metadata.get(&ICON_COLOR),
        }
    }

    fn put_back(self, editor: Editor, block: Uuid, now: &Self) {
        if self.name != now.name
            && let Err(reason) = editor.set_name(block, self.name)
        {
            editor.report_failure(format!("The old name could not be put back. {reason}"));
        }
        if self.icon != now.icon {
            editor.define(block, ICON.definition(self.icon.as_ref()));
        }
        if self.color != now.color {
            editor.define(block, ICON_COLOR.definition(self.color.as_ref()));
        }
    }
}

/// A block's name, icon and color. It is changed as it is written here, so that what is open beside
/// it shows it, a press elsewhere leaves it so, and Escape puts back what there was.
#[component]
pub fn RenameView(editor: Editor, block: Uuid, sheet: bool) -> NodeId {
    let watched = editor.blocks(BlockQuery::Block(block));
    let info = store(move || {
        watched
            .get()
            .ok()
            .and_then(|list| list.into_iter().next())
            .or_else(|| editor.info(block).get())
    });
    let named = create_memo(move || {
        info.with(|info| info())
            .map(|info| info.label(editor.block_types().get().as_ref()).name)
    });
    let known = create_memo(move || named.with(Option::is_some));
    let before = create_signal(None::<Before>);
    create_effect(move || {
        let now = info.with(|info| info()).as_ref().map(Before::of);
        if untrack(|| before.with(Option::is_none)) {
            before.set(now);
        }
    });
    let written = std::rc::Rc::new(std::cell::RefCell::new(
        untrack(|| named.get()).unwrap_or_default(),
    ));
    let edited = std::rc::Rc::new(std::cell::Cell::new(false));
    let (synced, typed) = (std::rc::Rc::clone(&written), std::rc::Rc::clone(&edited));
    // The block's name until the user types one.
    let name = create_linked_signal(move |held: Option<&String>| {
        let known = named.get();
        let Some(held) = held else {
            return known.unwrap_or_default();
        };
        match known {
            Some(known) if !typed.get() && *synced.borrow() != known => {
                synced.replace(known.clone());
                known
            }
            _ => held.clone(),
        }
    });
    // Why the name typed is refused (`Blocks::set_name`), while it is.
    let refused = create_signal(None::<String>);
    create_effect(move || {
        let chosen = name.get();
        if *written.borrow() != chosen {
            match untrack(|| rename(editor, block, before, &chosen)) {
                Ok(()) => {
                    edited.set(true);
                    written.replace(chosen.clone());
                    refused.set(None);
                }
                Err(reason) => refused.set(Some(reason)),
            }
        }
    });
    let refused = refused.read_only();
    let dialog = Placer::of(editor);
    // A sheet answers once it has slid out, as what placed it takes it away then.
    let answered = create_signal(None::<DialogAnswer>);
    let answer = Callback::new(move |answer: DialogAnswer| match sheet {
        // The first answer stays, whatever is pressed while it slides.
        true => answered.update(|first| *first = first.or(Some(answer))),
        false => dialog.close(answer),
    });
    // A name refused stays to be mended.
    let accept = Callback::new(move |()| {
        if refused.with_untracked(Option::is_none) {
            answer.call(DialogAnswer::Accepted);
        }
    });
    let dismiss = Callback::new(move |()| {
        let now = untrack(|| info.with(|info| info()))
            .as_ref()
            .map(Before::of);
        if let (Some(before), Some(now)) = (before.update(Option::take), now) {
            before.put_back(editor, block, &now);
        }
        answer.call(DialogAnswer::Dismissed);
    });
    let look = create_memo(move || {
        let types = editor.block_types().get();
        let info = info.with(|info| info());
        let block_type = info.as_ref().map(|info| info.block_type);
        Look {
            icon: info
                .as_ref()
                .and_then(|info| info.metadata.get(&ICON))
                .and_then(|icon| ALL.iter().find(|named| named.name == icon))
                .map(|named| named.name),
            color: info
                .as_ref()
                .and_then(|info| info.metadata.get(&ICON_COLOR)),
            type_icon: block_type.and_then(|block_type| types.icon(block_type)),
            type_color: block_type.and_then(|block_type| types.color(block_type)),
        }
    });
    let body = view! {
        <RenameBody editor block look name known refused accept dismiss />
    };
    if sheet {
        editor.set_intrinsic_size(beui::vec2(0.0, SHEET_HEIGHT.px()));
    }
    match sheet {
        true => {
            let room = SheetRoom::new();
            // All of it shows at once, as the X puts back what was changed and Save keeps it.
            let height = create_memo(move || {
                Size::Custom(SHEET_HEIGHT.px().min(room.at(Detent::High.share())))
            });
            let dialog = Placer::of(editor);
            on_sheet_gone(move || {
                if let Some(answer) = answered.get_untracked() {
                    dialog.close(answer);
                }
            });
            view! {
                <ModalSheet
                    open={move || answered.get().is_none()}
                    detent=Detent::Full
                    room
                    on_dismiss={move || dismiss.call(())}
                    on_outside={Some(Callback::new(move |()| answer.call(DialogAnswer::Accepted)))}
                >
                    <Frame width=Length::FILL height>{body}</Frame>
                </ModalSheet>
            }
        }
        false => body,
    }
}

/// An empty name keeps the one the block had.
fn rename(
    editor: Editor,
    block: Uuid,
    before: Signal<Option<Before>>,
    name: &str,
) -> Result<(), String> {
    let name = match name.trim() {
        "" => before.with(|before| before.as_ref().and_then(|before| before.name.clone())),
        name => Some(name.to_owned()),
    };
    editor.set_name(block, name).map(drop)
}

#[component]
fn RenameBody(
    editor: Editor,
    block: Uuid,
    look: Memo<Look>,
    name: Signal<String>,
    known: Memo<bool>,
    refused: ReadSignal<Option<String>>,
    accept: Callback<()>,
    dismiss: Callback<()>,
) -> NodeId {
    let theme = use_theme();
    let set_icon = Callback::new(move |icon: Option<&'static str>| {
        editor.define(block, ICON.definition(icon.map(str::to_owned).as_ref()));
    });
    let set_color = Callback::new(move |color: Option<[u8; 3]>| {
        editor.define(block, ICON_COLOR.definition(color.as_ref()));
    });
    let defined = create_memo(move || {
        let look = look.get();
        rgb(look.color.or(look.type_color).unwrap_or(NEUTRAL))
    });
    // A drag through the picker shows here and defines the block's colour once, on release.
    let custom = HeldValue::new(Binding::new(defined, move |color: Color32| {
        let [r, g, b, _] = color.to_array();
        set_color.call(Some([r, g, b]));
    }));
    let shown = create_memo(move || {
        let look = look.get();
        let held = custom.value.get();
        match held != defined.get() {
            true => Some(held),
            false => look.color.or(look.type_color).map(rgb),
        }
    });
    let search = create_signal(String::new());
    let rows = create_memo(move || {
        let search = search.get();
        let mut tiles: Vec<Tile> = Vec::new();
        if search.trim().is_empty() {
            tiles.push(Tile::Default);
        }
        tiles.extend(matching(&search).into_iter().map(Tile::Icon));
        tiles
            .chunks(COLUMNS)
            .map(<[Tile]>::to_vec)
            .collect::<Vec<_>>()
    });
    let empty = create_memo(move || rows.with(Vec::is_empty));
    let row_size = TILE.px() + TILE_SPACING.px();
    let field = NodeRef::new();
    let built = view! {
        <DialogBody
            title="Rename"
            id="rename"
            scrolls=false
            actions={vec![DialogAction::primary("Save", accept)]}
            on_dismiss={move || dismiss.call(())}
        >
            <List spacing=SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Frame
                        width=TILE
                        height=TILE
                        radius=Radius::Group
                        fill=ColorRole::Shade
                        align={Align2::CENTER}
                    >
                        <Text
                            color={move || {
                                shown
                                    .get()
                                    .map_or(TextColor::Muted, |color| TextColor::Custom(theme.icon_color(color)))
                            }}
                            size=TextSize::Title
                            align=TextAlign::Center
                        >
                            <Icon
                                glyph={move || {
                                    let look = look.get();
                                    look.icon.and_then(named).or(look.type_icon)
                                }}
                            />
                        </Text>
                    </Frame>
                    <ListItem grow=1.0>
                        <TextInput
                            @node_ref={&field}
                            @test_id={"rename.name"}
                            value={name}
                            label="Name"
                            select_on_focus=true
                            on_submit={move |_: String| accept.call(())}
                        />
                    </ListItem>
                </List>
                <Show value={refused}>|reason: ReadSignal<String>|
                    <Text style=TextStyle::CAPTION color=TextColor::Danger>{reason}</Text>
                </Show>
                <List direction=Direction::Horizontal align=Align::Center spacing=SWATCH_SPACING>
                    <SwatchButton
                        @test_id={"rename.color.default"}
                        label="Block type color"
                        color={move || rgb(look.get().type_color.unwrap_or(NEUTRAL))}
                        selected={move || look.get().color.is_none()}
                        on_click={move || set_color.call(None)}
                    />
                    <ForEach value={COLORS.to_vec()}>|(name, color): (&'static str, [u8; 3])|
                        <SwatchButton
                            @test_id={format!("rename.color.{}", name.to_lowercase())}
                            label={name}
                            color={rgb(color)}
                            selected={move || look.get().color == Some(color)}
                            on_click={move || set_color.call(Some(color))}
                        />
                    </ForEach>
                </List>
                <ColorInput
                    @test_id={"rename.custom"}
                    value={custom.value}
                    label="Custom color"
                    alpha=false
                    on_drag_change={custom.on_drag}
                />
                <TextInput
                    value={search}
                    placeholder="Search icons"
                    label="Search icons"
                    glyph=ICON_SEARCH
                    clearable=true
                    @test_id={"rename.search"}
                />
            </List>
            <ListItem grow=1.0>
                <Scroll>
                    <List spacing=TILE_SPACING>
                        <Show value={empty}>
                            <EmptyState title="No icons match." />
                        </Show>
                        <VirtualList value={rows} item_size={row_size}>|row: ReadSignal<Vec<Tile>>|
                            <List direction=Direction::Horizontal spacing=TILE_SPACING>
                                <ForEach value={row}>|tile: Tile|
                                    <IconTile tile look shown set_icon />
                                </ForEach>
                            </List>
                        </VirtualList>
                    </List>
                </Scroll>
            </ListItem>
        </DialogBody>
    };
    let focused = std::cell::Cell::new(false);
    create_effect(move || {
        if known.get()
            && !focused.replace(true)
            && let Some(node) = field.try_get()
        {
            node.focus_into();
        }
    });
    built
}

#[component]
fn IconTile(
    tile: Tile,
    look: Memo<Look>,
    shown: Memo<Option<Color32>>,
    set_icon: Callback<Option<&'static str>>,
) -> NodeId {
    let theme = use_theme();
    let (id, label) = match tile {
        Tile::Default => ("default".to_owned(), "Block type icon".to_owned()),
        Tile::Icon(name) => (name.to_owned(), name.replace('-', " ")),
    };
    let glyph = create_memo(move || match tile {
        Tile::Default => look.get().type_icon,
        Tile::Icon(name) => named(name),
    });
    let chosen = create_memo(move || match tile {
        Tile::Default => look.get().icon.is_none(),
        Tile::Icon(name) => look.get().icon == Some(name),
    });
    let color = create_memo(move || {
        shown.get().map_or(TextColor::Muted, |color| {
            TextColor::Custom(theme.icon_color(color))
        })
    });
    view! {
        <TileButton
            @test_id={format!("rename.icon.{id}")}
            label
            radio=true
            selected={chosen}
            size=TILE
            on_click={move || set_icon.call(match tile {
                Tile::Default => None,
                Tile::Icon(name) => Some(name),
            })}
        >
            <Text color size=TextSize::Title align=TextAlign::Center>
                <Icon glyph />
            </Text>
        </TileButton>
    }
}
