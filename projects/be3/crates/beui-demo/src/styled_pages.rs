use super::*;
use be_lib_motion::SpringMotion;
use be_lib_window_system::clip::Clip;
use beui::KeyAt;
use beui::ScrollPosition;
use beui::TextAlign;
use beui::canvas::{Camera, Canvas, CanvasItem, Interactive, PanZoom};
use beui::icons::Glyph;
use beui::icons::{
    ICON_A_LARGE_SMALL, ICON_BELL, ICON_BOOK_OPEN, ICON_CHEVRON_DOWN, ICON_CHEVRON_UP, ICON_CIRCLE,
    ICON_CIRCLE_CHECK, ICON_CLOCK, ICON_COPY_PLUS, ICON_FILE, ICON_FILE_UP, ICON_FOLDER,
    ICON_IMAGE, ICON_INFO, ICON_PAPERCLIP, ICON_PLUS, ICON_QUOTE, ICON_REDO_2, ICON_SAVE,
    ICON_SQUARE, ICON_STAR, ICON_TABLE, ICON_TEXT_ALIGN_START, ICON_TRIANGLE, ICON_TRIANGLE_ALERT,
    ICON_UNDO_2, ICON_WIFI, ICON_ZOOM_IN, ICON_ZOOM_OUT,
};
use beui::keyboard::styled::SoftwareKeyboard;
use beui::text::Phrase;
use beui::{Align, Extent};
use beui_components_styled::state_shade::StateShade;

const RECIPES_HEIGHT: Size = Size::Custom(160.0);
const COLUMN_SPACING: Space = Space::Xl2;
const COLUMNS_BREAKPOINT: f32 = 460.0;
const NARROW_CHOICE_WIDTH: Size = Size::Custom(180.0);
const ICON_BUTTON_WIDTH: f32 = 44.0;
const TOOLBAR_RULE_LENGTH: Size = Size::Sm;
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 3.0;
const ZOOM_MIDPOINT: f32 = 1.0;
const TREE_HEIGHT: f32 = 256.0;
const DEFAULT_VOLUME: f32 = 0.6;
const NESTED_SCROLL_HEIGHT: f32 = 160.0;
const NESTED_SCROLL_ROWS: usize = 30;
const SWATCH_HEIGHT: Size = Size::Custom(28.0);
const PROGRESS_WIDTH: Size = Size::Custom(120.0);
const LAUNCHER_ICON_PIXELS: u32 = 64;
const LAUNCHER_ICON_BORDER: u32 = 6;
const ROW_COUNT: usize = 10_000;
const ROWS_HEIGHT: f32 = 360.0;
const ROW_HEIGHT: f32 = 34.0;
const COMPACT_ROW_HEIGHT: f32 = 25.0;
const ROW_PADDING_HORIZONTAL: Space = Space::Lg;
const ROW_PADDING_VERTICAL: Space = Space::Md;
const COMPACT_ROW_PADDING_VERTICAL: Space = Space::Xs;
const STRIP_COUNT: usize = 200;
const STRIP_HEIGHT: f32 = 52.0;
const STRIP_ITEM_WIDTH: f32 = 120.0;
const FITTED_SCROLL_HEIGHT: Size = Size::Custom(200.0);
const FITTED_SCROLL_ROWS: usize = 3;
const JUMP_HEIGHT: Size = Size::Custom(240.0);
const JUMP_SECTIONS: usize = 24;
/// How much of what the scroll shows a step further goes.
const JUMP_FURTHER: f32 = 0.6;
const LOG_HEIGHT: Size = Size::Custom(200.0);
const LOG_LINE_ESTIMATE: f32 = 20.0;
const LOG_FIRST_LINES: usize = 12;
const LOG_INTERVAL: std::time::Duration = std::time::Duration::from_millis(400);
const LOG_WORDS: [&str; 8] = [
    "fetched",
    "the index",
    "and compiled",
    "four crates,",
    "then linked",
    "the binary",
    "in",
    "a moment.",
];
const SERVER_LINES: usize = 5_000;
const SERVER_LOG_HEIGHT: Size = Size::Custom(200.0);
const SERVER_LINE_HEIGHT: f32 = 20.0;
const SERVER_MESSAGES: [&str; 6] = [
    "listening on 127.0.0.1:8080",
    "GET /index.html 200",
    "GET /style.css 304",
    "cache miss for /api/rows?page=3",
    "POST /api/rows 201",
    "worker 2 idle",
];
const EDITOR_HEIGHT: f32 = 320.0;
const NOTE_HEIGHT: f32 = 150.0;
const NOTE_TEXT: &str = "This note can be selected and copied, but not changed.\nIt has no line numbers or find bar, and draws in the accent colour at a larger size.\n";
const STAGE_HEIGHT: f32 = 360.0;
const STAGE_WORLD: Rect = Rect::from_min_max(beui::Pos2::ZERO, beui::pos2(440.0, 290.0));
const STAGE_CARDS: [(f32, f32, f32, f32, &str); 4] = [
    (0.0, 0.0, 170.0, 90.0, "Inbox"),
    (230.0, 30.0, 150.0, 80.0, "Notes"),
    (50.0, 150.0, 210.0, 110.0, "Canvas"),
    (320.0, 190.0, 130.0, 70.0, "Archive"),
];
const STAGE_LABEL_SIZE: f32 = 15.0;
const STAGE_PADDING: Space = Space::Md;
const EDITOR_TEXT: &str = "# Notes\n\nA **multiline** editor with a gutter, wrapping and `markdown`\nstyling.\n\n- [x] click a checkbox\n- [ ] press Ctrl+F to find\n- [ ] type :smile to pick an emoji\n- [ ] drag a box or a bullet to move an item\n  - what is under it goes along\n";
const TREE_NODES: [(&str, usize); 9] = [
    ("Project", 0),
    ("src", 1),
    ("main.rs", 2),
    ("demo.rs", 2),
    ("assets", 1),
    ("logo.png", 2),
    ("theme.toml", 2),
    ("README.md", 1),
    ("Cargo.toml", 1),
];
const TOAST_AREA_HEIGHT: Size = Size::Custom(380.0);
const FRUITS: [&str; 6] = ["Apple", "Banana", "Cherry", "Date", "Grape", "Mango"];

#[sample]
#[component]
pub(crate) fn LabelledSwitch(label: &'static str, on: Binding<bool>) -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <Switch label on />
            <Text>{label}</Text>
        </List>
    }
}

#[component]
pub(crate) fn DockingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="The dock around this page" code={vec![DemoShell::SOURCE]}>
                <List spacing=SECTION_SPACING>
                    <Text color=TextColor::Muted>
                        "Drag a tab by its label. Drop it over a tab bar to land between the tabs \
                         there, or over a page to put it beside or in it. With a finger, pull the tab down out of its bar first: sliding \
                         along the bar scrolls it. The arrow keys walk a tab bar, and Ctrl+Tab \
                         walks the tabs from the one you were in last: hold Ctrl to go further back. Ctrl+PageDown \
                         and Ctrl+PageUp walk the tabs inside a group."
                    </Text>
                    <Text color=TextColor::Muted>
                        "Drag the bar between two panes to resize them, or focus it with Tab \
                         and use the arrow keys. Drag the grip at the start of a pane's bar to move \
                         the whole pane, or right-click it to move the tabs into a sidebar and back, \
                         or to show only their icons. Dragging a sidebar's edge on past its \
                         narrowest shows only icons too, and any drag back the other way shows \
                         the titles again."
                    </Text>
                    <Text color=TextColor::Muted>
                        "Hold Alt while dragging a tab, or right-click one and pop it out, to \
                         float it in a window. A window moves by the grip at the left of its bar and \
                         resizes from any edge."
                    </Text>
                    <Text color=TextColor::Muted>
                        "Drop a tab over the middle of a pane, or on another tab, to put it in the same tab: \
                         a second row then holds the pages inside. A little in from the edge of the page it \
                         goes beside the page in that tab, and at the very edge beside all the tabs. \
                         A tab ungroups from its own right-click menu."
                    </Text>
                    <Text color=TextColor::Muted>
                        "A page picked in Components takes the place of the page shown, in \
                         the same tab. Hold Ctrl (Cmd on a Mac) while picking one to open it in a \
                         tab of its own instead. The Components pane is locked: its tab stays \
                         in it and other tabs stay out until Locked is unticked in its grip's \
                         right-click menu."
                    </Text>
                    <Text style=TextStyle::CAPTION>
                        "A dock narrower than a phone's width stacks its panes: one tab fills it, and the bar goes back or switches tabs."
                    </Text>
                </List>
            </Sample>
            <Sample title="Switching tabs" code={vec![switch_tabs_with_alt_q::SOURCE]}>
                <Text color=TextColor::Muted>
                    "Hold Alt and press Q to switch between the tabs you looked at last, \
                     in every pane and window: each Q moves one further back, Shift+Q one \
                     forward, letting go of Alt shows the one chosen, and Escape with Alt still \
                     held keeps the tab you were on. The dock binds no key to this itself; the demo binds Alt+Q \
                     where a desktop binds Alt+Tab."
                </Text>
            </Sample>
            <Sample title="State follows the tab" code={vec![EditCounter::SOURCE]}>
                <EditCounter />
            </Sample>
            <Sample title="Fullscreen" code={vec![FullscreenTab::SOURCE]}>
                <FullscreenTab />
            </Sample>
            <Sample title="A notice in the tab" code={vec![NoticeTab::SOURCE]}>
                <NoticeTab />
            </Sample>
            <Sample title="Moving windows by their content" code={vec![ContentDrag::SOURCE]}>
                <ContentDrag />
            </Sample>
            <Sample
                title="Dialogs attached to a tab"
                code={vec![AttachedDialogs::SOURCE, AttachedDialog::SOURCE, PointingCard::SOURCE]}
            >
                <AttachedDialogs />
            </Sample>
            <Sample title="A dialog from a shortcut" code={vec![TabSettings::SOURCE]}>
                <TabSettings />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn AttachedDialogs() -> NodeId {
    let dialogs = use_context::<DemoDialogs>();
    let tab = use_dock_tab().map(|control| control.tab());
    let pointing = NodeRef::new();
    let card = create_signal(false);
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <Button
                    @test_id="demo.dialog.open"
                    label="Open a dialog"
                    on_click={move || {
                        if let (Some(dialogs), Some(tab)) = (dialogs.as_ref(), tab) {
                            dialogs.open(tab, false);
                        }
                    }}
                />
                <Button
                    @test_id="demo.dialog.modal"
                    label="Open a modal dialog"
                    on_click={move || {
                        if let (Some(dialogs), Some(tab)) = (dialogs.as_ref(), tab) {
                            dialogs.open(tab, true);
                        }
                    }}
                />
                <Button
                    @test_id="demo.dialog.pointing"
                    @node_ref=&pointing
                    label="Open a card from here"
                    on_click={move || card.set(true)}
                />
            </List>
            <PointingCard open={card} control={pointing} />
            <Text style=TextStyle::CAPTION>
                "A dialog hangs from the tab that opened it: it floats in the middle of \
                 that tab, hides when another tab is shown in its place and comes back with it, \
                 and is never a tab of its own. A modal one takes every press and key meant \
                 for its tab until it closes, and the focus goes back to the tab when it does."
            </Text>
            <Text style=TextStyle::CAPTION>
                "A small form opened from a control is no dialog of the dock: it is the \
                 shared Dialog, a card pointing at the control, under it or above it where \
                 there is no room below, which leaves the tab undimmed and escapes its pane. \
                 Pressing elsewhere closes it. On a phone it is a sheet from the bottom of the \
                 screen."
            </Text>
        </List>
    }
}

#[sample]
#[component]
pub(crate) fn AttachedDialog(modal: bool) -> NodeId {
    let dialogs = use_context::<DemoDialogs>();
    let control = use_dock_tab();
    let tab = control.as_ref().map(DockTabControl::tab);
    let message = match modal {
        true => "This tab cannot be used until this dialog closes.",
        false => "The tab under this dialog can still be used.",
    };
    let id = tab.map_or(0, TabId::value);
    view! {
        <Frame padding=PAGE_PADDING>
            <List spacing=SECTION_SPACING>
                <Text>{message}</Text>
                <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                    <Button
                        @test_id={format!("demo.dialog.{id}.nested")}
                        label="Open a modal dialog over this one"
                        on_click={move || {
                            if let (Some(dialogs), Some(tab)) = (dialogs.as_ref(), tab) {
                                dialogs.open(tab, true);
                            }
                        }}
                    />
                    <Button
                        @test_id={format!("demo.dialog.{id}.close")}
                        label="Close"
                        role=ButtonRole::Primary
                        on_click={move || {
                            if let (Some(dialogs), Some(tab)) = (dialogs.as_ref(), tab) {
                                dialogs.close(tab);
                            }
                        }}
                    />
                </List>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn PointingCard(open: Signal<bool>, control: NodeRef) -> NodeId {
    let presses = create_signal(0_u32);
    let label = create_memo(move || match presses.get() {
        0 => "Press me".to_owned(),
        count => format!("Pressed {count} times"),
    });
    view! {
        <Dialog
            open={open}
            title="Choose something"
            anchor={DialogAnchor::Control(control)}
            on_dismiss={move || open.set(false)}
        >
            <List @test_id="demo.pointing.card" spacing=SECTION_SPACING>
                <Text>
                    "A card opened from a control points at it and dims nothing. \
                     Pressing anywhere outside it closes it."
                </Text>
                <Button
                    @test_id="demo.pointing.count"
                    label={label}
                    on_click={move || presses.update(|presses| *presses += 1)}
                />
            </List>
        </Dialog>
    }
}

#[sample]
#[component]
fn ContentDrag() -> NodeId {
    let modifier = use_context::<DragModifier>();
    let on = create_memo(move || {
        modifier
            .as_ref()
            .is_some_and(|modifier| modifier.held.with(Option::is_some))
    });
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Switch
                    @test_id="demo.drag_modifier"
                    label="Alt moves and resizes windows"
                    on={Binding::new(on, move |on: bool| {
                        if let Some(modifier) = modifier.as_ref() {
                            modifier.held.set(on.then_some(Modifiers::ALT));
                        }
                    })}
                />
                <ListItem grow=1.0>
                    <Text>"Alt moves and resizes windows"</Text>
                </ListItem>
            </List>
            <Text style=TextStyle::CAPTION>
                "A dock can be given a drag modifier, which is off unless asked for. \
                 While it is held, dragging anywhere in a window, its bar and tabs included, \
                 moves the whole window, and dragging with the right button resizes it from \
                 its nearest edge or corner, or moves the split nearest the pointer in a docked \
                 pane. Nothing in the dock or its tabs sees those presses. The desktop shell \
                 uses Super."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn EditCounter() -> NodeId {
    let count = create_signal(0u32);
    let counted = create_memo(move || format!("{} edits", count.get()));
    let moved = create_memo(move || count.get() > 0);
    let edit = Action::new("demo.edit", "Edit", move || {
        count.update(|count| *count += 1)
    })
    .glyph(ICON_PENCIL)
    .pin(Pin::Icon)
    .detached();
    let reset = Action::new("demo.reset", "Reset", move || count.set(0))
        .pin(Pin::Label)
        .enabled(moved)
        .detached();
    let pinned = edit.clone();
    dock_menu(create_memo(move || {
        vec![MenuNode::action(&pinned), MenuNode::action(&reset)]
    }));
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Button action={edit} />
                <Text style=TextStyle::CAPTION>{counted}</Text>
            </List>
            <Text style=TextStyle::CAPTION>
                "Edit is pinned to the pane's bar as an icon, and Reset with its label. \
                 A pane too narrow for the label moves Reset into the bar's menu."
            </Text>
            <Show value={moved}>
                <Text style=TextStyle::CAPTION>
                    "Drag this tab somewhere else: the count comes with it."
                </Text>
            </Show>
        </List>
    }
}

#[sample]
#[component]
fn FullscreenTab() -> NodeId {
    let control = use_dock_tab();
    let shown = create_memo(move || control.as_ref().is_some_and(|control| control.fullscreen()));
    let label = create_memo(move || match shown.get() {
        true => "Leave fullscreen".to_owned(),
        false => "Show this tab fullscreen".to_owned(),
    });
    Action::new("demo.leave-fullscreen", "Leave fullscreen", move || {
        if let Some(control) = control.as_ref() {
            control.leave_fullscreen();
        }
    })
    .shortcut(Chord::key(beui::Key::Escape))
    .enabled(shown)
    .register();
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=ROW_SPACING>
                <Button
                    @test_id="demo.fullscreen"
                    label
                    on_click={move || {
                        let Some(control) = control.as_ref() else {
                            return;
                        };
                        match shown.get_untracked() {
                            true => control.leave_fullscreen(),
                            false => control.enter_fullscreen(),
                        }
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "The tab covers the whole window, its bar and every pane around it. \
                 Escape or the same button brings it back. Full screen in the tab's \
                 right-click menu shows it the same way."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn TabSettings() -> NodeId {
    let open = create_signal(false);
    let tab = use_frame_anchor();
    Action::new("demo.tab-settings", "Tab settings", move || open.set(true))
        .shortcut(Chord::ctrl(Key::Period))
        .register();
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=ROW_SPACING>
                <Button
                    @test_id="demo.tab-settings"
                    label="Open as Ctrl+. does"
                    on_click={move || open.set(true)}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "A dialog opened from a shortcut, the palette or a menu another layer drew \
                 has no control to hang from, so it points at its tab. In a fullscreen tab, \
                 where no tab shows, it opens at the top of the page without a beak."
            </Text>
            <Dialog
                open={open}
                title="Tab settings"
                anchor={move || DialogAnchor::Rect(tab.get())}
                on_dismiss={move || open.set(false)}
            >
                <Text @test_id="demo.tab-settings.body" style=TextStyle::CAPTION>
                    "Settings about this tab."
                </Text>
            </Dialog>
        </List>
    }
}

#[sample]
#[component]
fn NoticeTab() -> NodeId {
    // The `notice` of the `DockTab` this page is in.
    let PageNotice(notice) = use_context().expect("the page is in a tab");
    let noticed = create_memo(move || notice.with(Option::is_some));
    on_cleanup(move || {
        if notice.is_alive() {
            notice.set(None);
        }
    });
    let label = create_memo(move || match noticed.get() {
        true => "Hide the notice".to_owned(),
        false => "Show a notice in this tab".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=ROW_SPACING>
                <Button
                    @test_id="demo.notice"
                    label
                    on_click={move || {
                        let shown = noticed.get_untracked();
                        notice.set((!shown).then(|| "Press Escape to come back".to_owned()));
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "While its content has something to say, such as how to come back from it, \
                 the tab shows that in place of its title."
            </Text>
        </List>
    }
}

#[component]
pub(crate) fn TextPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Text styles" code={vec![TypeScale::SOURCE]}>
                <TypeScale />
            </Sample>
            <Sample title="Sizes" code={vec![TextSizes::SOURCE]}>
                <TextSizes />
            </Sample>
            <Sample title="Colour roles and weights" code={vec![TextColors::SOURCE]}>
                <TextColors />
            </Sample>
            <Sample title="Icons in text" code={vec![InlineIcons::SOURCE]}>
                <InlineIcons />
            </Sample>
            <Sample title="Quoting a name" code={vec![QuotedNames::SOURCE]}>
                <QuotedNames />
            </Sample>
            <Sample title="Inherited style" code={vec![InheritedStyle::SOURCE]}>
                <InheritedStyle />
            </Sample>
            <Sample title="Icons and chips" code={vec![IconsAndChips::SOURCE]}>
                <IconsAndChips />
            </Sample>
            <Sample title="Icon tiles" code={vec![IconTiles::SOURCE]}>
                <IconTiles />
            </Sample>
            <Sample title="Count badges" code={vec![CountBadges::SOURCE]}>
                <CountBadges />
            </Sample>
            <Sample title="Shortcuts" code={vec![Shortcuts::SOURCE]}>
                <Shortcuts />
            </Sample>
            <Sample title="Key caps" code={vec![KeyCaps::SOURCE]}>
                <KeyCaps />
            </Sample>
            <Sample title="Links" code={vec![Links::SOURCE]}>
                <Links />
            </Sample>
            <Sample title="Selectable text" code={vec![SelectableParagraph::SOURCE]}>
                <SelectableParagraph />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn TypeScale() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::DISPLAY>"Display"</Text>
            <Text style=TextStyle::PAGE>"Page"</Text>
            <Text style=TextStyle::TITLE>"Title"</Text>
            <Text style=TextStyle::HEADING>"Heading"</Text>
            <Text style=TextStyle::SECTION>"Section"</Text>
            <Text>"Body text for labels and values."</Text>
            <Text style=TextStyle::CAPTION>"Caption text, muted, for secondary details."</Text>
            <Text color=TextColor::Muted>
                "A paragraph wraps to the width it is given, so it reads well \
                 in a narrow pane as well as a wide one."
            </Text>
            <Text style=TextStyle::CODE>"let answer = 6 * 7;"</Text>
        </List>
    }
}

#[sample]
#[component]
fn TextSizes() -> NodeId {
    let scale = use_text_scale();
    view! {
        <List spacing=SECTION_SPACING>
            <ForEach value={TextSize::ALL.to_vec()}>|size: TextSize|
                <Text size>
                    <Icon glyph=ICON_TYPE />
                    {create_memo(move || format!("{} {}", size.name(), size.at(scale.get())))}
                </Text>
            </ForEach>
        </List>
    }
}

#[sample]
#[component]
fn TextColors() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <ForEach value={TextColor::ROLES.to_vec()}>|color: TextColor|
                <Text color>{format!("The {} role", color.name())}</Text>
            </ForEach>
            <Text>
                "Regular, "
                <Span weight=Weight::Medium>"medium"</Span>
                ", "
                <Span weight=Weight::Semibold>"semibold"</Span>
                ", "
                <Span weight=Weight::Bold>"bold"</Span>
                ", "
                <Span italic=true>"italic"</Span>
                " and "
                <Span family=Family::Mono>"monospace"</Span>
                " in one line."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn InlineIcons() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text>
                <Icon glyph=ICON_SAVE />
                "Save"
            </Text>
            <Text style=TextStyle::CAPTION>
                <Icon glyph=ICON_CLOCK />
                "Edited five minutes ago"
            </Text>
            <Text size=TextSize::Name color=TextColor::Success>
                <Icon glyph=ICON_CIRCLE_CHECK />
                "Every check passed"
            </Text>
            <Text>
                "Open"
                <Icon glyph=ICON_EXTERNAL_LINK color=TextColor::Accent />
            </Text>
            <Text>
                "An icon sits in a sentence like a word: the "
                <Icon glyph=ICON_FOLDER />
                "folder and the "
                <Icon glyph=ICON_PAPERCLIP color=TextColor::Muted />
                "attachment keep their room from the text, and a selection never takes them."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn QuotedNames() -> NodeId {
    let name = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}";
    view! {
        <List spacing=SECTION_SPACING>
            <Text>
                "User "
                <Span isolate=true>{name}</Span>
                ": 3 posts"
            </Text>
            <Text>{Phrase::new().text("Leave ").quoted(name).text("?")}</Text>
            <Text style=TextStyle::CAPTION>
                "A name someone typed is isolated for bidi, so a right-to-left name cannot carry the words beside it across itself. The browser applies it today; native layout will once it has bidi."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn InheritedStyle() -> NodeId {
    view! {
        <TextStyleProvider style={TextStyle::new().size(TextSize::Detail).color(TextColor::Muted)}>
            <List spacing=SECTION_SPACING>
                <Text>"Small and muted, from the provider around it."</Text>
                <Text weight=Weight::Bold>"Still small and muted, but bold."</Text>
                <Text color=TextColor::Danger>
                    <Icon glyph=ICON_TRIANGLE_ALERT />
                    "Its own colour wins over the provider's."
                </Text>
            </List>
        </TextStyleProvider>
    }
}

#[sample]
#[component]
fn IconsAndChips() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <Text align=TextAlign::Center>
                <Icon glyph=ICON_STAR />
            </Text>
            <Text size=TextSize::Title color=TextColor::Accent align=TextAlign::Center>
                <Icon glyph=ICON_PALETTE />
            </Text>
            <Chip label="Chip" />
            <Chip label="Another chip">
                <Text size=TextSize::Small color=TextColor::Muted align=TextAlign::Center>
                    <Icon glyph=ICON_STAR />
                </Text>
            </Chip>
        </List>
    }
}

#[sample]
#[component]
fn IconTiles() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <IconTile glyph=ICON_FOLDER color={Color32::from_rgb(0xa8, 0x7f, 0xe0)} />
            <IconTile glyph=ICON_IMAGE color={Color32::from_rgb(0x3f, 0xa9, 0xb8)} />
            <IconTile glyph=ICON_FILE_UP color=None />
        </List>
    }
}

#[sample]
#[component]
fn CountBadges() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <Text>"Lunch"</Text>
            <CountBadge count=3 />
            <Text>"Standup"</Text>
            <CountBadge count=42 />
            <Text>"Everyone"</Text>
            <CountBadge count=250 />
            <Text>"Read"</Text>
            <CountBadge count=0 />
        </List>
    }
}

#[sample]
#[component]
fn Shortcuts() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Shortcut keys="Tab" description="move focus to the next control" />
            <Shortcut keys="Shift+Tab" description="move focus back" />
            <Shortcut keys="Enter" description="activate the focused control" />
            <Shortcut keys="Ctrl+Z" description="undo an edit in a text field" />
            <Shortcut keys="Ctrl+Shift+I" description="open the inspector" />
            <Shortcut keys="Ctrl+Shift+C" description="pick a node to inspect" />
        </List>
    }
}

#[sample]
#[component]
fn KeyCaps() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm wrap=true>
            <KeyCap label="F20" />
            <Text color=TextColor::Muted>"+"</Text>
            <KeyCap label="Wheel up" />
            <Text color=TextColor::Muted>"then"</Text>
            <KeyCap label="X" />
            <KeyCap label="wait 80 ms" muted=true />
            <KeyCap label="Left Ctrl" />
        </List>
    }
}

#[sample]
#[component]
fn Links() -> NodeId {
    let followed = create_signal("Nothing followed yet".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xl wrap=true>
                <Link
                    label="Open the grid"
                    glyph=ICON_LAYOUT_GRID
                    on_click={move || followed.set("Followed: Open the grid".to_owned())}
                />
                <Link
                    label="Read the guide"
                    on_click={move || followed.set("Followed: Read the guide".to_owned())}
                />
                <Link label="Unavailable" disabled=true />
            </List>
            <SelectableText @test_id="links.text">
                <Text>
                    "A link can also be part of a text: see "
                    <Span
                        on_press={move || followed.set("Followed: the chapter on tides".to_owned())}
                    >
                        "the chapter on tides"
                    </Span>
                    ", or "
                    <Span on_press={move || followed.set("Followed: the notes".to_owned())}>
                        "the notes"
                    </Span>
                    " at the end. Drag over them to select them with the words around them."
                </Text>
            </SelectableText>
            <Text style=TextStyle::CAPTION>{followed}</Text>
        </List>
    }
}

#[sample]
#[component]
fn SelectableParagraph() -> NodeId {
    view! {
        <SelectableText child_grow=1.0>
            <Text color=TextColor::Muted>
                <Icon glyph=ICON_INFO />
                "Drag across this paragraph to select it, or long-press a word with a finger. \
                 Right-click it for Copy and Select All. The icon is not part of the text, so a \
                 copy never carries it."
            </Text>
        </SelectableText>
    }
}

#[component]
pub(crate) fn ButtonsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Buttons" code={vec![ButtonRoles::SOURCE]}>
                <ButtonRoles />
            </Sample>
            <Sample title="A button in its places" code={vec![ButtonPlaces::SOURCE]}>
                <ButtonPlaces />
            </Sample>
            <Sample title="Icon buttons" code={vec![IconButtons::SOURCE]}>
                <IconButtons />
            </Sample>
            <Sample title="A button marked with a dot" code={vec![MarkedButton::SOURCE]}>
                <MarkedButton />
            </Sample>
            <Sample title="Back button" code={vec![BackToAlbums::SOURCE]}>
                <BackToAlbums />
            </Sample>
            <Sample title="Action rows" code={vec![ActionRows::SOURCE]}>
                <ActionRows />
            </Sample>
            <Sample title="Action tiles" code={vec![ActionTiles::SOURCE]}>
                <ActionTiles />
            </Sample>
            <Sample title="Toggle button" code={vec![PinToggle::SOURCE]}>
                <PinToggle />
            </Sample>
            <Sample title="Pressable content" code={vec![PressableRow::SOURCE]}>
                <PressableRow />
            </Sample>
            <Sample title="Toolbar" code={vec![ZoomControls::SOURCE, MixedTools::SOURCE]}>
                <List spacing=Space::Md>
                    <ZoomControls />
                    <MixedTools />
                </List>
            </Sample>
            <Sample title="Tooltips on hover and focus" code={vec![HoverTooltip::SOURCE]}>
                <HoverTooltip />
            </Sample>
            <Sample title="Focus ring" code={vec![FocusedTile::SOURCE]}>
                <FocusedTile />
            </Sample>
            <Sample title="Buttons on a shaded area" code={vec![ButtonsOnShade::SOURCE]}>
                <ButtonsOnShade />
            </Sample>
        </ScrollPage>
    }
}

/// The system's back does what the button does while it shows.
#[sample]
#[component]
fn BackToAlbums() -> NodeId {
    let album = create_signal(false);
    view! {
        <Show
            value={album}
            fallback={move || view! {
                <List align=Align::Start spacing=Space::None>
                    <Button
                        label="Open the album"
                        on_click={move || album.set(true)}
                        @test_id="buttons.album"
                    />
                </List>
            }}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <BackButton
                    label="Back to albums"
                    on_click={move || album.set(false)}
                    @test_id="buttons.back"
                />
                <Text style=TextStyle::HEADING>"Summer"</Text>
            </List>
        </Show>
    }
}

/// Buttons whose fill is the control's, or none, on a `Shade` fill: pointed at, each shows
/// `Hover`, which every theme keeps apart from both.
#[sample]
#[component]
fn ButtonsOnShade() -> NodeId {
    view! {
        <Frame fill=ColorRole::Shade radius=Radius::Control padding=Space::Md>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button label="Secondary" on_click={|| {}} @test_id="buttons.shade.secondary" />
                <Toolbar>||
                    <Button
                        label="In a toolbar"
                        on_click={|| {}}
                        @test_id="buttons.shade.toolbar"
                    />
                </Toolbar>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn FocusedTile() -> NodeId {
    let opened = create_signal("Tab to the tile, then press Enter".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=Space::None>
                <beui::unstyled::Button
                    label="Open the album"
                    on_click={move || opened.set("Opened the album".to_owned())}
                >|handle: beui::unstyled::ButtonHandle|
                    <FocusRing focused={handle.focused} radius=Radius::Card offset=Stroke::Focus>
                        <Card>
                            <Text>{handle.label}</Text>
                        </Card>
                    </FocusRing>
                </beui::unstyled::Button>
            </List>
            <Text style=TextStyle::CAPTION>{opened}</Text>
        </List>
    }
}

#[sample]
#[component]
fn ButtonRoles() -> NodeId {
    let clicked = create_signal("Nothing clicked yet".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button
                    label="Primary"
                    role=ButtonRole::Primary
                    on_click={move || clicked.set("Clicked Primary".to_owned())}
                />
                <Button
                    label="Secondary"
                    on_click={move || clicked.set("Clicked Secondary".to_owned())}
                />
                <Button
                    label="Danger"
                    role=ButtonRole::Destructive
                    on_click={move || clicked.set("Clicked Danger".to_owned())}
                />
                <Button
                    label="With an icon"
                    glyph=ICON_PLAY
                    on_click={move || clicked.set("Clicked With an icon".to_owned())}
                />
                <Button label="Disabled" role=ButtonRole::Primary disabled=true />
            </List>
            <Text style=TextStyle::CAPTION>{clicked}</Text>
        </List>
    }
}

/// The same button on its own, in a toolbar, in a row and in a setting.
#[sample]
#[component]
fn ButtonPlaces() -> NodeId {
    let opened = create_signal(0);
    let open = move || opened.update(|opened| *opened += 1);
    let count = create_memo(move || format!("Opened {} times", opened.get()));
    view! {
        <Frame width={Extent::at_most(360.0)}>
            <List spacing=SECTION_SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Button label="Open" glyph=ICON_PLAY on_click={open} />
                    <Toolbar>||
                        <Button label="Open" glyph=ICON_PLAY on_click={open} />
                        <Button
                            label="Open"
                            glyph=ICON_PLAY
                            role=ButtonRole::Primary
                            on_click={open}
                        />
                    </Toolbar>
                </List>
                <RowWithControls
                    controls={move || view! {
                        <Button label="Open" glyph=ICON_PLAY on_click={open} />
                    }}
                >
                    <ActionRow label="In a row" on_click={open} />
                </RowWithControls>
                <SettingsRow label="In a setting" compact=true>||
                    <Button label="Open" glyph=ICON_PLAY on_click={open} />
                </SettingsRow>
                <Text style=TextStyle::CAPTION>{count}</Text>
            </List>
        </Frame>
    }
}

/// Rows that act, and what else can be done with what one is of.
#[sample]
#[component]
fn ActionRows() -> NodeId {
    let clicked = create_signal("Nothing clicked yet".to_owned());
    let linked = create_signal(true);
    let click = move |name: &str| clicked.set(format!("Clicked {name}"));
    view! {
        <List spacing=SECTION_SPACING>
            <Frame width={Extent::at_most(360.0)}>
                <List spacing=Space::Xs2>
                    <RowWithControls
                        controls={move || view! {
                            <Show value={linked}>
                                <Button label="Disconnect" on_click={move || linked.set(false)} />
                            </Show>
                        }}
                    >
                        <ActionRow
                            @test_id="rows.wifi"
                            label="Home network"
                            detail={move || match linked.get() {
                                true => "Connected".to_owned(),
                                false => "Saved".to_owned(),
                            }}
                            glyph=ICON_WIFI
                            on_click={move || linked.set(true)}
                        />
                    </RowWithControls>
                    <ActionRow
                        label="Appearance"
                        glyph=ICON_CONTRAST
                        trailing=RowTrailing::Chevron
                        on_click={move || click("Appearance")}
                    />
                    <ActionRow
                        label="Delete"
                        glyph=ICON_TRASH
                        danger=true
                        on_click={move || click("Delete")}
                    />
                </List>
            </Frame>
            <Text style=TextStyle::CAPTION>{clicked}</Text>
        </List>
    }
}

/// Things to do beside each other: one Tab stop, which the arrows walk as they lie.
#[sample]
#[component]
fn ActionTiles() -> NodeId {
    let clicked = create_signal("Nothing clicked yet".to_owned());
    let tiles = [
        ("Copy", ICON_COPY),
        ("Share", ICON_SHARE_2),
        ("Rename", ICON_PENCIL),
        ("Appearance", ICON_CONTRAST),
    ];
    let keys = create_memo(move || tiles.map(|(name, _)| name).to_vec());
    view! {
        <List spacing=SECTION_SPACING>
            <Frame width={Extent::at_most(360.0)}>
                <ActionGrid keys label="What to do">||
                    <Grid
                        columns={vec![beui::Track::Fraction(1.0); 3]}
                        column_spacing=Space::Xs2
                        row_spacing=Space::Xs2
                    >
                        <ForEach value={tiles.to_vec()}>|(name, glyph): (&'static str, Glyph)|
                            <ActionGridRow
                                key={name}
                                label={name}
                                on_click={move || clicked.set(format!("Clicked {name}"))}
                            >
                                <List align=Align::Center spacing=Space::Sm>
                                    <IconTile glyph={glyph} color={None::<beui::Color32>} />
                                    <Text size=TextSize::Detail>{name}</Text>
                                </List>
                            </ActionGridRow>
                        </ForEach>
                    </Grid>
                </ActionGrid>
            </Frame>
            <Text style=TextStyle::CAPTION>{clicked}</Text>
        </List>
    }
}

#[sample]
#[component]
fn MarkedButton() -> NodeId {
    let unseen = create_signal(true);
    let bell = Action::new("demo.bell", "Notifications", move || unseen.set(false))
        .glyph(ICON_BELL)
        .marked(unseen)
        .detached();
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
            <Button action={bell} icon_only=true />
            <Button label="Another one" on_click={move || unseen.set(true)} />
        </List>
    }
}

#[sample]
#[component]
fn IconButtons() -> NodeId {
    let clicked = create_signal("Nothing clicked yet".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button
                    icon_only=true
                    glyph=ICON_COPY
                    label="Copy"
                    role=ButtonRole::Primary
                    on_click={move || clicked.set("Clicked Copy".to_owned())}
                />
                <Button
                    icon_only=true
                    glyph=ICON_SHARE_2
                    label="Share"
                    on_click={move || clicked.set("Clicked Share".to_owned())}
                />
                <Button
                    icon_only=true
                    glyph=ICON_TRASH
                    label="Delete"
                    on_click={move || clicked.set("Clicked Delete".to_owned())}
                />
                <Button icon_only=true glyph=ICON_PENCIL label="Edit" disabled=true />
            </List>
            <Text style=TextStyle::CAPTION>
                "Hover an icon button to see its label as a tooltip."
            </Text>
            <Text style=TextStyle::CAPTION>{clicked}</Text>
        </List>
    }
}

#[sample]
#[component]
fn PressableRow() -> NodeId {
    let open = create_signal(false);
    let chevron = move || match open.get() {
        true => ICON_CHEVRON_UP,
        false => ICON_CHEVRON_DOWN,
    };
    view! {
        <List spacing=SECTION_SPACING>
            <Pressable
                label="Shipping details"
                expanded={open}
                padding={Padding::all(Space::Md)}
                @test_id="demo.pressable"
                on_click={move || open.update(|open| *open = !*open)}
            >|handle: ButtonHandle|
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <Text
                            weight={move || match handle.hovered.get() {
                                true => Weight::Semibold,
                                false => Weight::Regular,
                            }}
                        >
                            "Shipping details"
                        </Text>
                    </ListItem>
                    <Text color=TextColor::Muted>
                        <Icon glyph={chevron} />
                    </Text>
                </List>
            </Pressable>
            <Show value={open}>
                <Text style=TextStyle::CAPTION @test_id="demo.pressable.opened">
                    "Ships in two days"
                </Text>
            </Show>
        </List>
    }
}

#[sample]
#[component]
fn PinToggle() -> NodeId {
    let pressed = create_signal(false);
    let pinned = create_memo(move || match pressed.get() {
        true => "Selection is pinned".to_owned(),
        false => "Selection is unpinned".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ToggleButton label="Pin selection" pressed />
            </List>
            <Text style=TextStyle::CAPTION>{pinned}</Text>
        </List>
    }
}

#[sample]
#[component]
fn ZoomControls() -> NodeId {
    let zoom = create_signal(100);
    let readout = create_memo(move || format!("{}%", zoom.get()));
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Toolbar @test_id="demo.toolbar-sample">||
                <Button
                    icon_only=true
                    glyph=ICON_ZOOM_OUT
                    label="Zoom out"
                    on_click={move || zoom.update(|zoom| *zoom = (*zoom - 25).max(25))}
                />
                <Button label={readout} on_click={move || zoom.set(100)} />
                <Button
                    icon_only=true
                    glyph=ICON_ZOOM_IN
                    label="Zoom in"
                    @test_id="demo.toolbar-sample.zoom-in"
                    on_click={move || zoom.update(|zoom| *zoom += 25)}
                />
            </Toolbar>
        </List>
    }
}

/// A field, a select and buttons in one bar, all as high.
#[sample]
#[component]
fn MixedTools() -> NodeId {
    let name = create_signal(String::new());
    let shown = create_signal(Some("all"));
    view! {
        <Toolbar label="Mixed tools" @test_id="demo.toolbar-mixed" spacing=Space::Sm>||
            <ListItem grow=1.0>
                <TextInput value={name} label="Name" placeholder="Name" />
            </ListItem>
            <ListItem grow=1.0>
                <Select
                    options={view! {
                        <ChoiceItem value="all" label="All" />
                        <ChoiceItem value="new" label="New" />
                    }}
                    selected={shown}
                    label="Shown"
                    width={Length::AtLeast(Size::Xl3)}
                />
            </ListItem>
            <Button label="Sort" />
            <Button role=ButtonRole::Primary label="Add" />
        </Toolbar>
    }
}

#[sample]
#[component]
fn HoverTooltip() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <Tooltip label="Tooltips wrap anything that can be hovered or focused">
                <Chip label="Hover me" @test_id="demo.tooltip.long" />
            </Tooltip>
            <Tooltip label="Short">
                <Chip label="Or me" @test_id="demo.tooltip.short" />
            </Tooltip>
            <Tooltip label="Tabbing here shows this at once">
                <Button label="Focus me" @test_id="demo.tooltip.focus" />
            </Tooltip>
        </List>
    }
}

#[component]
pub(crate) fn InputsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Text input"
                code={vec![NameInput::SOURCE, ImagePaste::SOURCE, greeting_label::SOURCE]}
            >
                <NameInput />
            </Sample>
            <Sample title="On-screen keyboard" code={vec![KeyboardInput::SOURCE]}>
                <KeyboardInput />
            </Sample>
            <Sample title="Number input" code={vec![SeatsInput::SOURCE]}>
                <SeatsInput />
            </Sample>
            <Sample title="Sign-in form" code={vec![SignInForm::SOURCE]}>
                <SignInForm />
            </Sample>
            <Sample title="One value, two bindings" code={vec![Temperatures::SOURCE]}>
                <Temperatures />
            </Sample>
            <Sample title="Sliders and progress" code={vec![LoadSliders::SOURCE]}>
                <LoadSliders />
            </Sample>
            <Sample title="Waiting for data" code={vec![SlowGreeting::SOURCE]}>
                <SlowGreeting />
            </Sample>
            <Sample
                title="Disabled controls"
                code={vec![LockedControls::SOURCE, LabelledSwitch::SOURCE]}
            >
                <LockedControls />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn NameInput() -> NodeId {
    let name = create_signal(String::new());
    let greeting = create_memo(move || name.with(|name| greeting_label(name)));
    view! {
        <List spacing=SECTION_SPACING>
            <TextInput value={name} placeholder="Type a name" />
            <Text style=TextStyle::CAPTION>{greeting}</Text>
            <Text style=TextStyle::CAPTION>
                "Click to place the caret, drag to select, and Ctrl+Z to undo."
            </Text>
            <TextInput
                value="https://blocks.example/invite/3f9c"
                label="Invite link"
                copyable=true
            />
            <ShareLink />
            <ImagePaste />
        </List>
    }
}

/// A Share button where the platform has a share sheet (`use_share_sheet`), which hands
/// the link to it (`share`).
#[sample]
#[component]
fn ShareLink() -> NodeId {
    let sheet = use_share_sheet();
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
            <Show
                value={sheet}
                fallback={|| view! {
                    <Text style=TextStyle::CAPTION>
                        "This platform has no share sheet: copy the link instead."
                    </Text>
                }}
            >||
                <Button
                    @test_id={"demo.share"}
                    label="Share link"
                    on_click={|| share(Clip::text("https://blocks.example/invite/3f9c"))}
                />
            </Show>
        </List>
    }
}

/// A field that takes a pasted image (`on_image_paste`) as well as text.
#[sample]
#[component]
fn ImagePaste() -> NodeId {
    let pasted = create_signal("Paste a picture into the field.".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <TextInput
                value=String::new()
                placeholder="Text, or a pasted picture"
                @test_id="demo.image_paste.field"
                on_image_paste={move |file: beui::PickedFile| {
                    pasted.set(format!("Pasted {} ({} bytes)", file.name, file.data.len()))
                }}
            />
            <Text style=TextStyle::CAPTION>{pasted}</Text>
        </List>
    }
}

#[sample]
#[component]
fn SignInForm() -> NodeId {
    let email = create_signal(String::new());
    let password = create_signal(String::new());
    let signed_in = create_signal(String::new());
    view! {
        <Form on_submit={move || signed_in.set(format!("Signed in as {}", email.get_untracked()))}>
            <Field label="Email">
                <TextInput
                    @test_id="demo.sign_in.email"
                    value={email}
                    label="Email"
                    kind=InputKind::Email
                    name="email"
                    autocomplete="username"
                />
            </Field>
            <Field label="Password">
                <TextInput
                    value={password}
                    label="Password"
                    kind=InputKind::Password
                    name="password"
                    autocomplete="current-password"
                />
            </Field>
            <Button label="Sign in" role=ButtonRole::Primary submit=true />
            <Text style=TextStyle::CAPTION>{signed_in}</Text>
        </Form>
    }
}

#[sample]
#[component]
fn KeyboardInput() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <TextInput
                @test_id="demo.keyboard.field"
                value=String::new()
                placeholder="Type with the keys below"
            />
            <Frame height={Size::Custom(240.0)}>
                <SoftwareKeyboard />
            </Frame>
            <Text style=TextStyle::CAPTION>
                "Tap a key, or drag toward a corner for what it shows there. Circle up, right and down for a capital."
            </Text>
            <Button label="Open the on-screen keyboard" on_click={toggle_keyboard} />
        </List>
    }
}

#[sample]
fn greeting_label(name: &str) -> String {
    match name.is_empty() {
        true => "Nobody yet".to_owned(),
        false => format!("Hello, {name}"),
    }
}

#[sample]
#[component]
fn Temperatures() -> NodeId {
    let celsius = create_signal(20.0f64);
    let fahrenheit = Binding::new(
        create_memo(move || celsius.get() * 9.0 / 5.0 + 32.0),
        move |fahrenheit: f64| celsius.set((fahrenheit - 32.0) * 5.0 / 9.0),
    );
    view! {
        <List spacing=ROW_SPACING>
            <Text style=TextStyle::CAPTION>"Celsius, a signal"</Text>
            <NumberInput value={celsius} label="Celsius" @test_id="demo.temperature.celsius" />
            <Text style=TextStyle::CAPTION>"Fahrenheit, derived from it both ways"</Text>
            <NumberInput
                value={fahrenheit}
                label="Fahrenheit"
                @test_id="demo.temperature.fahrenheit"
            />
        </List>
    }
}

#[sample]
#[component]
fn SeatsInput() -> NodeId {
    let seats = create_signal(4.0f64);
    let seats_text = create_memo(move || format!("{} seats", seats.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <NumberInput value={seats} min=1.0 max=12.0 label="Seats" />
            <Text style=TextStyle::CAPTION>{seats_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn LoadSliders() -> NodeId {
    let load = create_signal(0.4f32);
    let load_text = create_memo(move || format!("{}%", (load.get() * 100.0).round()));
    let zoom = create_signal(1.0f32);
    let zoom_text = create_memo(move || format!("{:.2}x", zoom.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Text style=TextStyle::CAPTION>"Simulated load"</Text>
                <ListItem grow=1.0>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{load_text}</Text>
                </ListItem>
            </List>
            <Slider value={load} label="Load" />
            <Progress value={load} label="Load" />
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Text style=TextStyle::CAPTION>"Zoom, with 1x in the middle"</Text>
                <ListItem grow=1.0>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{zoom_text}</Text>
                </ListItem>
            </List>
            <Slider
                value={zoom}
                min=ZOOM_MIN
                max=ZOOM_MAX
                scale={SliderScale::Midpoint(ZOOM_MIDPOINT)}
                label="Zoom"
            />
            <Text style=TextStyle::CAPTION>"Something that takes as long as it takes"</Text>
            <Progress width=PROGRESS_WIDTH label="Working" />
        </List>
    }
}

#[sample]
#[component]
fn SlowGreeting() -> NodeId {
    let server = Server::default();
    let greeting = create_async_memo({
        let server = server.clone();
        move || server.ask()
    });
    let arrive = {
        let server = server.clone();
        move || server.answer(Ok("Hello, the data is here".to_owned()))
    };
    let fail = move || server.answer(Err("The server said no".to_owned()));
    let waiting = |_: Pending| {
        view! {
            <Progress width=PROGRESS_WIDTH label="Waiting" />
        }
    };
    let failed = |(error, errored): (String, ErrorBoundary)| {
        view! {
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Text style=TextStyle::CAPTION>{error}</Text>
                <Button
                    label="Retry"
                    on_click={move || errored.reset()}
                    @test_id="demo.loading.retry"
                />
            </List>
        }
    };
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal spacing=ROW_SPACING>
                <Button
                    label="Arrive"
                    role=ButtonRole::Primary
                    on_click={arrive}
                    @test_id="demo.loading.arrive"
                />
                <Button label="Fail" on_click={fail} @test_id="demo.loading.fail" />
            </List>
            <Errored fallback={failed}>||
                <Loading fallback={waiting}>|| {
                    let shown = create_memo(move || greeting.get());
                    view! {
                        <Text @test_id="demo.loading.content">{shown}</Text>
                    }
                }</Loading>
            </Errored>
        </List>
    }
}

/// Stands in for a server for `SlowGreeting`: each question waits until a button answers it.
#[derive(Clone, Default)]
struct Server(Rc<std::cell::RefCell<Asked>>);

#[derive(Default)]
struct Asked {
    answer: Option<Result<String, String>>,
    waker: Option<std::task::Waker>,
}

impl Server {
    fn ask(&self) -> impl std::future::Future<Output = Ready<String>> + use<> {
        *self.0.borrow_mut() = Asked::default();
        let asked = Rc::clone(&self.0);
        std::future::poll_fn(move |context| {
            let mut asked = asked.borrow_mut();
            match asked.answer.take() {
                Some(answer) => std::task::Poll::Ready(answer.map_err(Pending::Failed)),
                None => {
                    asked.waker = Some(context.waker().clone());
                    std::task::Poll::Pending
                }
            }
        })
    }

    fn answer(&self, answer: Result<String, String>) {
        let mut asked = self.0.borrow_mut();
        asked.answer = Some(answer);
        if let Some(waker) = asked.waker.take() {
            waker.wake();
        }
    }
}

#[sample]
#[component]
fn LockedControls() -> NodeId {
    let locked = create_signal(true);
    view! {
        <List spacing=SECTION_SPACING>
            <LabelledSwitch label="Locked" on={locked} />
            <TextInput value="Read only while locked" disabled={locked} />
            <Select
                options={view! {
                    <ChoiceItem value="string" label="String" />
                    <ChoiceItem value="number" label="Number" />
                }}
                selected=Some("string")
                label="Field type"
                disabled={locked}
            />
            <Checkbox label="Minimum" checked=false disabled={locked} />
            <Button
                label="Save"
                role=ButtonRole::Primary
                disabled={locked}
                description={move || match locked.get() {
                    true => "Unlock to save".to_owned(),
                    false => String::new(),
                }}
                @test_id="demo.locked.save"
            />
        </List>
    }
}

#[sample]
#[component]
fn LightSwitches() -> NodeId {
    let kitchen = create_signal(true);
    let hall = create_signal(false);
    let every = create_memo(move || kitchen.get() && hall.get());
    view! {
        <List spacing=Space::Md>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Switch
                    label="Every light"
                    on={Binding::new(every, move |on: bool| {
                        kitchen.set(on);
                        hall.set(on);
                    })}
                    indeterminate={move || kitchen.get() != hall.get()}
                />
                <Text>"Every light"</Text>
            </List>
            <LabelledSwitch label="Kitchen" on={kitchen} />
            <LabelledSwitch label="Hall" on={hall} />
        </List>
    }
}

#[sample]
#[component]
fn PanelSwitches() -> NodeId {
    let muted = create_signal(false);
    let wifi = create_signal(true);
    view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Card
            padding={Padding::all(Space::Lg)}
        >
            <List spacing=Space::Md>
                <LabelledSwitch label="Mute" on={muted} />
                <LabelledSwitch label="Wi-Fi" on={wifi} />
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <Switch label="Bluetooth" on=false disabled=true />
                    <Text color=TextColor::Muted>"Bluetooth"</Text>
                </List>
            </List>
        </Frame>
    }
}

#[component]
pub(crate) fn ChoicesPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Radio group" code={vec![UpdateModes::SOURCE]}>
                <UpdateModes />
            </Sample>
            <Sample title="Select" code={vec![FruitSelect::SOURCE]}>
                <FruitSelect />
            </Sample>
            <Sample title="Switches with a mixed state" code={vec![LightSwitches::SOURCE]}>
                <LightSwitches />
            </Sample>
            <Sample
                title="Switches on a panel"
                code={vec![PanelSwitches::SOURCE, LabelledSwitch::SOURCE]}
            >
                <PanelSwitches />
            </Sample>
            <Sample title="Segmented control" code={vec![PeriodSegments::SOURCE]}>
                <PeriodSegments />
            </Sample>
            <Sample title="Segments without room" code={vec![NarrowChoices::SOURCE]}>
                <NarrowChoices />
            </Sample>
            <Sample title="Tile buttons" code={vec![ShapeTiles::SOURCE]}>
                <ShapeTiles />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn UpdateModes() -> NodeId {
    let mode = create_signal(Some("Automatic"));
    let mode_text = create_memo(move || {
        mode.get()
            .map_or_else(String::new, |mode| format!("{mode} updates"))
    });
    view! {
        <List spacing=SECTION_SPACING>
            <RadioGroup
                options={view! {
                    <ChoiceItem value="Automatic" label="Automatic" />
                    <ChoiceItem value="Manual" label="Manual" />
                    <ChoiceItem value="Scheduled" label="Scheduled" />
                }}
                selected={mode}
            />
            <Text style=TextStyle::CAPTION>{mode_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn FruitSelect() -> NodeId {
    let fruit = create_signal(Some(FRUITS[0]));
    let fruit_text = create_memo(move || {
        fruit.get().map_or_else(
            || "Nothing selected".to_owned(),
            |label| format!("{label} selected"),
        )
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Select
                options={view! {
                    <ForEach value={FRUITS.to_vec()}>|label: &'static str|
                        <ChoiceItem value=label label />
                    </ForEach>
                }}
                selected={fruit}
                label="Favorite fruit"
                @test_id="demo.fruit"
            />
            <Text style=TextStyle::CAPTION>{fruit_text}</Text>
            <Select
                options={view! {
                    <ForEach value={FRUITS.to_vec()}>|label: &'static str|
                        <ChoiceItem value=label label />
                    </ForEach>
                }}
                selected=None
                label="Add a fruit"
                placeholder="Add a fruit"
            />
        </List>
    }
}

#[sample]
#[component]
fn PeriodSegments() -> NodeId {
    let period = create_signal("week");
    let period_text = create_memo(move || format!("Showing the {} view", period.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <SegmentedControl
                label="Period"
                options={view! {
                    <ChoiceItem value="day" label="Day" />
                    <ChoiceItem value="week" label="Week" />
                    <ChoiceItem value="month" label="Month" />
                    <ChoiceItem value="year" label="Year" />
                }}
                selected={period}
            />
            <Text style=TextStyle::CAPTION>{period_text}</Text>
            <SegmentedControl
                label="Shown as"
                options={view! {
                    <ChoiceItem value="list" label="List" glyph={beui::icons::ICON_LIST} />
                    <ChoiceItem value="grid" label="Grid" glyph=ICON_LAYOUT_GRID />
                }}
                selected="grid"
            />
        </List>
    }
}

#[sample]
#[component]
fn ShapeTiles() -> NodeId {
    const SHAPES: [(&str, Glyph); 4] = [
        ("Circle", ICON_CIRCLE),
        ("Square", ICON_SQUARE),
        ("Triangle", ICON_TRIANGLE),
        ("Star", ICON_STAR),
    ];
    let chosen = create_signal(0);
    let picked = create_memo(move || format!("{} chosen", SHAPES[chosen.get()].0));
    view! {
        <List spacing=SECTION_SPACING @test_id="demo.choices.tiles">
            <List direction=Direction::Horizontal spacing=Space::Xs>
                <ForEach value={(0..SHAPES.len()).collect::<Vec<usize>>()}>|index: usize|
                    <TileButton
                        label={SHAPES[index].0.to_owned()}
                        radio=true
                        selected={create_memo(move || chosen.get() == index)}
                        on_click={move || chosen.set(index)}
                    >
                        <Text size=TextSize::Title align=TextAlign::Center>
                            <Icon glyph={SHAPES[index].1} />
                        </Text>
                    </TileButton>
                </ForEach>
            </List>
            <Text style=TextStyle::CAPTION>{picked}</Text>
        </List>
    }
}

#[sample]
#[component]
fn NarrowChoices() -> NodeId {
    view! {
        <Frame @test_id="demo.choices.narrow" width=NARROW_CHOICE_WIDTH>
            <SegmentedControl
                label="Sort"
                options={view! {
                    <ChoiceItem value="newest" label="Newest" />
                    <ChoiceItem value="oldest" label="Oldest" />
                    <ChoiceItem value="largest" label="Largest" />
                }}
                selected="largest"
            />
        </Frame>
    }
}

fn today() -> Date {
    use_context::<Today>().map_or_else(|| untrack(beui::clock::today), |Today(today)| today)
}

#[component]
pub(crate) fn PickersPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Date" code={vec![DayField::SOURCE]}>
                <DayField />
            </Sample>
            <Sample title="Time, on a 12-hour clock" code={vec![AlarmField::SOURCE]}>
                <AlarmField />
            </Sample>
            <Sample title="Date and time, which can be cleared" code={vec![MeetingField::SOURCE]}>
                <MeetingField />
            </Sample>
            <Sample title="Calendar" code={vec![BookingCalendar::SOURCE]}>
                <BookingCalendar />
            </Sample>
        </ScrollPage>
    }
}

#[component]
pub(crate) fn ColorsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Color wheel" code={vec![HueWheel::SOURCE]}>
                <HueWheel />
            </Sample>
            <Sample title="OKLCH color wheel" code={vec![PerceptualWheel::SOURCE]}>
                <PerceptualWheel />
            </Sample>
            <Sample title="Color input" code={vec![AccentInput::SOURCE]}>
                <AccentInput />
            </Sample>
            <Sample title="Color picker" code={vec![PaintPicker::SOURCE]}>
                <PaintPicker />
            </Sample>
            <Sample title="Swatch buttons" code={vec![InkSwatches::SOURCE]}>
                <InkSwatches />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn DayField() -> NodeId {
    let today = today();
    let day = create_signal(Some(DateTime::new(today, Time::MIDNIGHT)));
    let day_text = create_memo(move || match day.get() {
        Some(day) => format!("{} was chosen", day.date.label()),
        None => "No day chosen".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <DateTimePicker
                @test_id="demo.day"
                value={day}
                parts=DateTimeParts::Date
                label="Day"
                today={Some(today)}
            />
            <Text style=TextStyle::CAPTION>{day_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn AlarmField() -> NodeId {
    let today = today();
    let alarm = create_signal(Some(DateTime::new(today, Time::new(7, 30))));
    let alarm_text = create_memo(move || match alarm.get() {
        Some(alarm) => format!("The alarm rings at {}", alarm.time.format(HourCycle::H24)),
        None => "No alarm".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <DateTimePicker
                value={alarm}
                parts=DateTimeParts::Time
                label="Alarm"
                today={Some(today)}
            />
            <Text style=TextStyle::CAPTION>{alarm_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn MeetingField() -> NodeId {
    let today = today();
    let meeting = create_signal(None::<DateTime>);
    let meeting_text = create_memo(move || match meeting.get() {
        Some(meeting) => format!(
            "Meeting on {} at {}",
            meeting.date.label(),
            meeting.time.format(HourCycle::H24)
        ),
        None => "No meeting yet: type one in or pick it".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <DateTimePicker value={meeting} label="Meeting" today={Some(today)} />
            <Text style=TextStyle::CAPTION>{meeting_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn BookingCalendar() -> NodeId {
    let today = today();
    let booked = create_signal(None::<Date>);
    let booked_text = create_memo(move || match booked.get() {
        Some(booked) => format!("Booked for {}", booked.label()),
        None => "Bookings open from today".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>"From today on"</Text>
            <Calendar selected={booked} min={Some(today)} today={Some(today)} />
            <Text style=TextStyle::CAPTION>{booked_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn AccentInput() -> NodeId {
    let accent = create_signal(Color32::from_rgba_unmultiplied(0xF7, 0x6B, 0x15, 0xC0));
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>"Click the swatch to pick"</Text>
            <ColorInput value={accent} label="Accent" />
        </List>
    }
}

#[sample]
#[component]
fn PaintPicker() -> NodeId {
    let paint = create_signal(Color32::from_rgb(0x3E, 0x63, 0xDD));
    let paint_text =
        create_memo(move || format!("Painting in {}", beui::format_hex(paint.get(), false)));
    view! {
        <List spacing=SECTION_SPACING>
            <ColorPicker value={paint} alpha=false />
            <Frame height=SWATCH_HEIGHT fill={ColorRole::custom(paint)} radius=Radius::Control />
            <Text style=TextStyle::CAPTION>{paint_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn InkSwatches() -> NodeId {
    const INKS: [(&str, Color32); 5] = [
        ("Black", Color32::from_rgb(0x1E, 0x1E, 0x1E)),
        ("Red", Color32::from_rgb(0xE0, 0x31, 0x31)),
        ("Green", Color32::from_rgb(0x2F, 0x9E, 0x44)),
        ("Blue", Color32::from_rgb(0x19, 0x71, 0xC2)),
        ("Orange", Color32::from_rgb(0xF0, 0x8C, 0x00)),
    ];
    let chosen = create_signal(1);
    let picked = create_memo(move || format!("Drawing in {}", INKS[chosen.get()].0));
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                <ForEach value={(0..INKS.len()).collect::<Vec<usize>>()}>|index: usize|
                    <SwatchButton
                        color={INKS[index].1}
                        label={INKS[index].0.to_owned()}
                        selected={create_memo(move || chosen.get() == index)}
                        on_click={move || chosen.set(index)}
                        @test_id={format!("swatches.{}", INKS[index].0)}
                    />
                </ForEach>
            </List>
            <Text style=TextStyle::CAPTION>{picked}</Text>
        </List>
    }
}

#[sample]
#[component]
fn HueWheel() -> NodeId {
    let paint = create_signal(Color32::from_rgb(0x30, 0xA4, 0x6C));
    let paint_text =
        create_memo(move || format!("Painting in {}", beui::format_hex(paint.get(), false)));
    view! {
        <List spacing=SECTION_SPACING>
            <ColorWheel value={paint} />
            <Frame height=SWATCH_HEIGHT fill={ColorRole::custom(paint)} radius=Radius::Control />
            <Text style=TextStyle::CAPTION>{paint_text}</Text>
        </List>
    }
}

#[sample]
#[component]
fn PerceptualWheel() -> NodeId {
    let paint = create_signal(Color32::from_rgb(0xD6, 0x40, 0x9F));
    let paint_text = create_memo(move || {
        let color = beui::Oklch::from_color(paint.get());
        format!(
            "oklch({:.0}% {:.3} {:.0})",
            color.lightness * 100.0,
            color.chroma,
            color.hue
        )
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>"Turning the hue keeps lightness and chroma"</Text>
            <ColorWheel model=WheelModel::Oklch value={paint} />
            <Frame height=SWATCH_HEIGHT fill={ColorRole::custom(paint)} radius=Radius::Control />
            <Text style=TextStyle::CAPTION>{paint_text}</Text>
        </List>
    }
}

#[component]
pub(crate) fn MenusPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Context menu" code={vec![CardMenu::SOURCE]}>
                <CardMenu />
            </Sample>
            <Sample title="Menus built from actions" code={vec![ActionMenu::SOURCE]}>
                <ActionMenu />
            </Sample>
            <Sample title="Toolbar of actions" code={vec![EditorActions::SOURCE]}>
                <EditorActions />
            </Sample>
            <Sample title="Menu buttons" code={vec![SortMenus::SOURCE]}>
                <SortMenus />
            </Sample>
            <Sample
                title="Menu pages and trees"
                code={vec![NewBlockMenu::SOURCE, FolderRow::SOURCE, folder_shown::SOURCE]}
            >
                <NewBlockMenu />
            </Sample>
            <Sample title="Menu captions and grids" code={vec![NewSlideMenu::SOURCE]}>
                <NewSlideMenu />
            </Sample>
            <Sample title="Menu opened by a model" code={vec![HeldMenu::SOURCE]}>
                <HeldMenu />
            </Sample>
            <Sample title="A menu in place" code={vec![MenuInPlace::SOURCE]}>
                <MenuInPlace />
            </Sample>
            <Sample title="Picture menu buttons" code={vec![TrayIcons::SOURCE, badge::SOURCE]}>
                <TrayIcons />
            </Sample>
            <Sample title="Split buttons" code={vec![RunButtons::SOURCE]}>
                <RunButtons />
            </Sample>
            <Sample title="Global actions" code={vec![GlobalActions::SOURCE]}>
                <GlobalActions />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn EditorActions() -> NodeId {
    let said = create_signal("Nothing run yet".to_owned());
    let action = move |id: &str, label: &'static str, glyph: Glyph| {
        Action::new(id, label, move || said.set(format!("Ran {label}"))).glyph(glyph)
    };
    let undo = action("toolbar.undo", "Undo", ICON_UNDO_2)
        .pin(Pin::Icon)
        .detached();
    let redo = action("toolbar.redo", "Redo", ICON_REDO_2)
        .pin(Pin::Icon)
        .detached();
    let share = action("toolbar.share", "Share", ICON_SHARE_2)
        .pin(Pin::Label)
        .detached();
    let publish = Action::new("toolbar.publish", "Publish", move || {
        said.set("Ran Publish".to_owned())
    })
    .pin(Pin::Label)
    .detached();
    let rename = action("toolbar.rename", "Rename", ICON_PENCIL).detached();
    let delete = action("toolbar.delete", "Delete", ICON_TRASH).detached();
    let menu = vec![
        MenuNode::action(&undo),
        MenuNode::action(&redo),
        MenuNode::action(&share),
        MenuNode::action(&publish),
        MenuNode::Separator,
        MenuNode::action(&rename),
        MenuNode::action(&delete),
    ];
    view! {
        <List spacing=SECTION_SPACING>
            <Text color=TextColor::Muted>
                "A toolbar shows the actions pinned to it and offers the rest under More. Where \
                 there is no room for labels, the actions pinned with one move into the menu \
                 too. One down a side shows a labelled action by its icon, and one with no icon \
                 (Publish) in the menu."
            </Text>
            <Toolbar label="A document" actions={menu.clone()} test_prefix={"bar".to_owned()} />
            <Toolbar
                label="A document on a phone"
                actions={menu.clone()}
                room=ToolbarRoom::Named
                test_prefix={"bar.narrow".to_owned()}
            />
            <List direction=Direction::Horizontal spacing=Space::None>
                <Toolbar
                    label="A document down a side"
                    actions={menu}
                    direction=Direction::Vertical
                    test_prefix={"bar.icons".to_owned()}
                />
            </List>
            <Text style=TextStyle::CAPTION>{said}</Text>
        </List>
    }
}

#[sample]
#[component]
fn GlobalActions() -> NodeId {
    let locks = create_signal(0);
    let open = create_signal(false);
    let lock = Action::new("demo.lock", "Lock the screen", move || {
        locks.update(|locks| *locks += 1)
    })
    .glyph(ICON_LOCK)
    .shortcut(Chord::logo(Key::L))
    .at(KeyAt::Window)
    .capture()
    .register();
    let palette = Action::new("demo.palette", "Command palette", move || open.set(true))
        .shortcut(Chord::logo(Key::P))
        .at(KeyAt::Window)
        .register();
    let lock_keys = lock.shortcut_label().unwrap_or_default();
    let palette_keys = palette.shortcut_label().unwrap_or_default();
    let locked = create_memo(move || format!("Locked {} times", locks.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <Text color=TextColor::Muted>
                "A global action answers its chord wherever the focus is, even in a text \
                 field or under an open menu; Super chords count like Ctrl and Alt. While a \
                 program's window or an editor has the focus, its keys are its own, unless \
                 the action intercepts them."
            </Text>
            <Shortcut
                keys={lock_keys}
                description="lock the screen: intercepts, so it works over any program"
            />
            <Shortcut
                keys={palette_keys}
                description="open the palette: global, but a focused program keeps the keys"
            />
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button action={lock} role=ButtonRole::Primary />
                <Button @test_id="demo.palette.open" action={palette} />
            </List>
            <Text style=TextStyle::CAPTION>{locked}</Text>
            <CommandPalette open />
        </List>
    }
}

#[sample]
#[component]
fn ActionMenu() -> NodeId {
    let wrapped = create_signal(true);
    let size = create_signal(14u32);
    let copies = create_signal(0);
    let copy = Action::new("demo.menu.copy", "Copy", move || {
        copies.update(|copies| *copies += 1)
    })
    .glyph(ICON_COPY)
    .shortcut(Chord::ctrl(Key::C))
    .register();
    let wrap = Action::new("demo.menu.wrap", "Wrap lines", move || {
        wrapped.update(|wrapped| *wrapped = !*wrapped)
    })
    .glyph(ICON_TEXT_ALIGN_START)
    .checked(wrapped)
    .register();
    let link = Action::new(
        "demo.menu.link",
        "Copy a link to this paragraph",
        move || copies.update(|copies| *copies += 1),
    )
    .shortcut(Chord::ctrl(Key::C).alt().shift())
    .register();
    let sized = |id: &str, label: &'static str, points: u32| {
        Action::new(id, label, move || size.set(points))
            .radio(create_memo(move || size.get() == points))
            .register()
    };
    let nodes = vec![
        MenuNode::action(&copy),
        MenuNode::action(&link),
        MenuNode::Separator,
        MenuNode::action(&wrap),
        MenuNode::submenu(
            "demo.menu.size",
            "Text size",
            ICON_A_LARGE_SMALL,
            [
                sized("demo.menu.small", "Small", 12),
                sized("demo.menu.medium", "Medium", 14),
                sized("demo.menu.large", "Large", 18),
            ]
            .iter()
            .map(MenuNode::action)
            .collect(),
        ),
    ];
    let state = create_memo(move || {
        format!(
            "Copied {} times, wrapping {}, {} pt",
            copies.get(),
            if wrapped.get() { "on" } else { "off" },
            size.get()
        )
    });
    view! {
        <List spacing=SECTION_SPACING>
            <ContextMenu
                items={view! {
                    <MenuNodes nodes test_prefix="demo.actions" />
                }}
            >
                <Card @test_id="demo.actions">
                    <Text color=TextColor::Muted>
                        "One description of actions, separators and submenus fills this menu, a \
                         app's frame menu and the command palette. Each row shows its action's \
                         shortcut. A checkable action shows its tick where its icon would be, and a \
                         radio group ticks the chosen one."
                    </Text>
                </Card>
            </ContextMenu>
            <Text style=TextStyle::CAPTION>{state}</Text>
        </List>
    }
}

#[sample]
#[component]
fn CardMenu() -> NodeId {
    let menu_text = create_signal("Nothing chosen yet".to_owned());
    let copied = create_signal(false);
    view! {
        <List spacing=SECTION_SPACING>
            <ContextMenu
                items={view! {
                    <MenuItem
                        @test_id="demo.menu.copy"
                        label="Copy"
                        glyph=ICON_COPY
                        shortcut="Ctrl+C"
                        on_click={move || {
                            copied.set(true);
                            menu_text.set("Chose: Copy".to_owned());
                        }}
                    />
                    <MenuItem
                        @test_id="demo.menu.paste"
                        label="Paste"
                        glyph=ICON_CLIPBOARD
                        shortcut="Ctrl+V"
                        disabled={move || !copied.get()}
                        on_click={move || menu_text.set("Chose: Paste".to_owned())}
                    />
                    <MenuItem @test_id="demo.menu.share" label="Share" glyph=ICON_SHARE_2>
                        <MenuItem
                            @test_id="demo.menu.share.email"
                            label="Email"
                            glyph=ICON_MAIL
                            on_click={move || menu_text.set("Chose: Share > Email".to_owned())}
                        />
                        <MenuItem
                            @test_id="demo.menu.share.link"
                            label="Link"
                            glyph=ICON_LINK
                            on_click={move || menu_text.set("Chose: Share > Link".to_owned())}
                        />
                        <MenuItem
                            @test_id="demo.menu.share.message"
                            label="Message"
                            glyph=ICON_SEND
                            on_click={move || menu_text.set("Chose: Share > Message".to_owned())}
                        />
                    </MenuItem>
                    <MenuItem @test_id="demo.menu.export" label="Export" glyph=ICON_DOWNLOAD>
                        <MenuItem
                            @test_id="demo.menu.export.pdf"
                            label="PDF"
                            on_click={move || menu_text.set("Chose: Export > PDF".to_owned())}
                        />
                        <MenuItem
                            @test_id="demo.menu.export.png"
                            label="PNG"
                            on_click={move || menu_text.set("Chose: Export > PNG".to_owned())}
                        />
                    </MenuItem>
                    <MenuItem
                        @test_id="demo.menu.delete"
                        label="Delete"
                        glyph=ICON_TRASH
                        danger=true
                        separated=true
                        on_click={move || menu_text.set("Chose: Delete".to_owned())}
                    />
                }}
            >
                <Card @test_id="demo.menu.card">
                    <List spacing=Space::Xs>
                        <Text style=TextStyle::CAPTION>"Right-click or long-press this card"</Text>
                        <Text color=TextColor::Muted>
                            "A mouse opens the menu at the pointer and a finger opens \
                             it as a sheet. Paste stays disabled until Copy is chosen. Share \
                             and Export open a submenu once the pointer stays on them or on \
                             Right Arrow, and Left Arrow closes it; heading for an open submenu \
                             across Export keeps it open. Typing a label's first letters moves \
                             to it."
                        </Text>
                    </List>
                </Card>
            </ContextMenu>
            <Text style=TextStyle::CAPTION>{menu_text}</Text>
        </List>
    }
}

#[sample]
fn badge(color: Color32) -> Image {
    const SIDE: u32 = 32;
    let center = (SIDE as f32 - 1.0) / 2.0;
    let pixels = (0..SIDE * SIDE)
        .flat_map(|at| {
            let (x, y) = ((at % SIDE) as f32 - center, (at / SIDE) as f32 - center);
            match x * x + y * y <= center * center {
                true => color.to_array(),
                false => [0, 0, 0, 0],
            }
        })
        .collect();
    Image::from_rgba(SIDE, SIDE, pixels)
}

#[sample]
#[component]
fn TrayIcons() -> NodeId {
    let outcome = create_signal("Nothing done yet".to_owned());
    let sync_open = create_signal(false);
    let sync_open = Binding::new(sync_open, move |open: bool| {
        sync_open.set(open);
        if open {
            outcome.set("Opened the Sync menu".to_owned());
        }
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Toolbar spacing=Space::Md>||
                <MouseActions
                    on_middle_click={move || outcome.set("Middle-clicked Chat".to_owned())}
                    on_scroll={move |_: ScrollGesture| outcome.set("Scrolled over Chat".to_owned())}
                >
                    <Button
                        icon_only=true
                        label="Chat"
                        image={Some(badge(Color32::from_rgb(0x58, 0x65, 0xf2)))}
                        menu={view! {
                            <MenuItem
                                label="Open"
                                on_click={move || outcome.set("Chose Open".to_owned())}
                            />
                            <MenuItem
                                label="Quit"
                                separated=true
                                on_click={move || outcome.set("Chose Quit".to_owned())}
                            />
                        }}
                        on_click={move || outcome.set("Clicked Chat".to_owned())}
                    />
                </MouseActions>
                <Button
                    icon_only=true
                    label="Sync"
                    open={sync_open}
                    glyph=ICON_BLOCKS
                    menu={view! {
                        <MenuItem label="Pause syncing" />
                    }}
                    on_click={move || sync_open.update(|open| *open = !*open)}
                />
            </Toolbar>
            <Text style=TextStyle::CAPTION>
                "A picture, or a glyph without one. Chat activates on a click and shows \
                 its menu on a right click; Sync shows its menu on either."
            </Text>
            <Text style=TextStyle::CAPTION>{outcome}</Text>
        </List>
    }
}

#[sample]
#[component]
fn SortMenus() -> NodeId {
    let sort_text = create_signal("Sorted by name".to_owned());
    let done = create_signal(false);
    let status = create_memo(move || match done.get() {
        true => "Done".to_owned(),
        false => "In progress".to_owned(),
    });
    let status_fill = create_memo(move || match done.get() {
        true => ColorRole::Success,
        false => ColorRole::Warning,
    });
    let priority = create_signal(None::<&'static str>);
    let priority_label = create_memo(move || priority.get().unwrap_or("Set priority").to_owned());
    let unset = create_memo(move || priority.with(Option::is_none));
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button
                    label="Sort"
                    menu={view! {
                        <MenuItem
                            label="By name"
                            on_click={move || sort_text.set("Sorted by name".to_owned())}
                        />
                        <MenuItem
                            label="By date"
                            on_click={move || sort_text.set("Sorted by date".to_owned())}
                        />
                        <MenuItem
                            label="By size"
                            on_click={move || sort_text.set("Sorted by size".to_owned())}
                        />
                    }}
                />
                <Button
                    label="More"
                    glyph=ICON_MENU
                    icon_only=true
                    menu={view! {
                        <MenuItem
                            label="Reverse the order"
                            on_click={move || sort_text.set("Sorted in reverse".to_owned())}
                        />
                    }}
                />
                <Button
                    label={status}
                    leading={view! {
                        <Frame
                            width=Size::Track
                            height=Size::Track
                            radius=Radius::Full
                            fill={status_fill}
                        />
                    }}
                    menu={view! {
                        <MenuItem label="In progress" on_click={move || done.set(false)} />
                        <MenuItem label="Done" on_click={move || done.set(true)} />
                    }}
                />
                <Button
                    label={priority_label}
                    placeholder={unset}
                    menu={view! {
                        <MenuItem label="High" on_click={move || priority.set(Some("High"))} />
                        <MenuItem label="Low" on_click={move || priority.set(Some("Low"))} />
                        <MenuItem
                            label="Clear"
                            separated=true
                            on_click={move || priority.set(None)}
                        />
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>{sort_text}</Text>
        </List>
    }
}

const FOLDERS: [(&str, usize, Option<usize>); 10] = [
    ("Home", 0, None),
    ("Work", 1, Some(0)),
    ("Projects", 2, Some(1)),
    ("Alpha", 3, Some(2)),
    ("Beta", 3, Some(2)),
    ("Notes", 2, Some(1)),
    ("Personal", 1, Some(0)),
    ("Recipes", 2, Some(6)),
    ("Travel", 2, Some(6)),
    ("Archive", 1, Some(0)),
];
const MORE_BLOCKS: [&str; 24] = [
    "Checklist",
    "Calendar",
    "Chat",
    "Code",
    "Contacts",
    "Diagram",
    "Drawing",
    "Email",
    "Feed",
    "Form",
    "Gallery",
    "Kanban board",
    "Map",
    "Music",
    "Outline",
    "Presentation",
    "Recipe",
    "Spreadsheet",
    "Terminal",
    "Timeline",
    "Timer",
    "Video",
    "Web page",
    "Whiteboard",
];
const SLIDE_LAYOUTS: [(&str, Glyph); 6] = [
    ("Title", ICON_HEADING),
    ("Title and body", ICON_TEXT_ALIGN_START),
    ("Two columns", ICON_COLUMNS_3),
    ("Picture", ICON_IMAGE),
    ("Quote", ICON_QUOTE),
    ("Blank", ICON_SQUARE),
];

#[sample]
fn folder_shown(folder: usize, expanded: &[usize]) -> bool {
    let mut parent = FOLDERS[folder].2;
    while let Some(above) = parent {
        if !expanded.contains(&above) {
            return false;
        }
        parent = FOLDERS[above].2;
    }
    true
}

#[sample]
#[component]
fn FolderRow(folder: usize, location: Signal<usize>, expanded: Signal<Vec<usize>>) -> MenuItem {
    let (name, depth, _) = FOLDERS[folder];
    let branch = FOLDERS.iter().any(|(_, _, parent)| *parent == Some(folder));
    let open = Binding::new(
        Prop::dynamic(move || branch.then(|| expanded.get().contains(&folder))),
        move |open: Option<bool>| {
            expanded.update(|expanded| match open {
                Some(true) => expanded.push(folder),
                _ => expanded.retain(|other| *other != folder),
            })
        },
    );
    let checked = create_memo(move || Some(location.get() == folder));
    view! {
        <MenuItem
            label=name
            glyph=ICON_FOLDER
            depth={Some(depth)}
            expanded={open}
            checked
            then=MenuThen::Back
            @test_id={format!("demo.new.folder.{folder}")}
            on_click={move || location.set(folder)}
        />
    }
}

#[sample]
#[component]
fn NewBlockMenu() -> NodeId {
    let theme = use_theme();
    let text_icon_color = create_memo(move || Some(TextColor::Success.resolve(&theme)));
    let location = create_signal(1_usize);
    let expanded = create_signal(vec![0_usize, 1]);
    let added = create_signal("Nothing added yet".to_owned());
    let shown = create_memo(move || {
        let open = expanded.get();
        (0..FOLDERS.len())
            .filter(|folder| folder_shown(*folder, &open))
            .collect::<Vec<_>>()
    });
    let place = create_memo(move || FOLDERS[location.get()].0.to_owned());
    let add = move |kind: &str| added.set(format!("Added {kind} in {}", place.get()));
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id="demo.new"
                    label="Add block"
                    glyph=ICON_PLUS
                    menu={view! {
                        <MenuItem
                            lead="New in"
                            label={place}
                            glyph=ICON_FOLDER
                            page=true
                            @test_id="demo.new.location"
                        >
                            <ForEach value={shown}>|folder: usize|
                                <FolderRow folder location expanded />
                            </ForEach>
                        </MenuItem>
                        <MenuItem
                            label="Text"
                            glyph=ICON_TEXT_ALIGN_START
                            glyph_color={text_icon_color}
                            separated=true
                            on_click={move || add("a text")}
                        />
                        <MenuItem
                            label="Canvas"
                            glyph=ICON_PEN_TOOL
                            on_click={move || add("a canvas")}
                        />
                        <MenuItem
                            label="Folder"
                            glyph=ICON_FOLDER
                            on_click={move || add("a folder")}
                        />
                        <MenuItem
                            label="Database"
                            glyph=ICON_TABLE
                            on_click={move || add("a database")}
                        />
                        <MenuItem
                            label="More blocks…"
                            glyph=ICON_BLOCKS
                            separated=true
                            page=true
                            @test_id="demo.new.more"
                        >
                            <ForEach
                                value={(0..MORE_BLOCKS.len()).collect::<Vec<_>>()}
                            >|kind: usize|
                                <MenuItem
                                    label={MORE_BLOCKS[kind]}
                                    on_click={move || add(MORE_BLOCKS[kind])}
                                />
                            </ForEach>
                        </MenuItem>
                        <MenuItem
                            label="Link existing…"
                            glyph=ICON_LINK
                            on_click={move || add("a link")}
                        />
                        <MenuItem
                            label="Import a file…"
                            glyph=ICON_FILE_UP
                            on_click={move || add("an import")}
                        />
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "New in opens a page of folders in place of the menu: arrows walk the \
                 tree, Right and Left open and close a folder, and choosing one comes back \
                 with it. More blocks opens a page long enough to scroll. Left or Escape goes \
                 back a page."
            </Text>
            <Text style=TextStyle::CAPTION>{added}</Text>
        </List>
    }
}

#[sample]
#[component]
fn HeldMenu() -> NodeId {
    let open = create_signal(false);
    let chosen = create_signal("Nothing chosen yet".to_owned());
    let button = NodeRef::new();
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @node_ref=&button
                    @test_id="demo.held"
                    label="Ask for a colour"
                    on_click={move || open.set(true)}
                />
            </List>
            <MenuPopup
                anchor=button
                open
                items={view! {
                    <MenuItem
                        label="Red"
                        lead="Paint it"
                        on_click={move || chosen.set("Chose Red".to_owned())}
                    />
                    <MenuItem
                        label="Green"
                        lead="Paint it"
                        on_click={move || chosen.set("Chose Green".to_owned())}
                    />
                    <MenuItem
                        label="Blue"
                        lead="Paint it"
                        on_click={move || chosen.set("Chose Blue".to_owned())}
                    />
                }}
            />
            <Text style=TextStyle::CAPTION>
                "The menu shows while a signal says so, at whatever node or point it is anchored to, and reports Escape or a press outside so the owner can close it. A lead is a few words before the label."
            </Text>
            <Text style=TextStyle::CAPTION>{chosen}</Text>
        </List>
    }
}

#[sample]
#[component]
fn MenuInPlace() -> NodeId {
    let chosen = create_signal("Nothing chosen yet".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <Frame align={beui::Align2::START}>
                <MenuRows
                    @test_id="demo.menu-rows"
                    items={view! {
                        <MenuItem
                            label="Circle"
                            on_click={move || chosen.set("Chose Circle".to_owned())}
                        />
                        <MenuItem
                            label="Square"
                            on_click={move || chosen.set("Chose Square".to_owned())}
                        />
                        <MenuItem
                            label="Star"
                            separated=true
                            on_click={move || chosen.set("Chose Star".to_owned())}
                        />
                    }}
                />
            </Frame>
            <Text style=TextStyle::CAPTION>
                "A menu's rows drawn in place, in their panel, with no popup around them: for a menu something else places, such as a host's menu in a view another editor anchored."
            </Text>
            <Text style=TextStyle::CAPTION>{chosen}</Text>
        </List>
    }
}

#[sample]
#[component]
fn NewSlideMenu() -> NodeId {
    let added = create_signal("No slide added yet".to_owned());
    let chosen = create_signal(None::<usize>);
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id="demo.slide"
                    label="New slide"
                    glyph=ICON_PLUS
                    menu={view! {
                        <MenuCaption label="New slide" />
                        <MenuGrid>
                            <ForEach
                                value={(0..SLIDE_LAYOUTS.len()).collect::<Vec<_>>()}
                            >|layout: usize|
                                <MenuItem
                                    label={SLIDE_LAYOUTS[layout].0}
                                    glyph={SLIDE_LAYOUTS[layout].1}
                                    checked={create_memo(move || Some(chosen.get() == Some(layout)))}
                                    radio=true
                                    @test_id={format!("demo.slide.{layout}")}
                                    on_click={move || {
                                        chosen.set(Some(layout));
                                        added.set(format!("Added {}", SLIDE_LAYOUTS[layout].0));
                                    }}
                                />
                            </ForEach>
                        </MenuGrid>
                        <MenuItem
                            label="Other blocks…"
                            separated=true
                            on_click={move || added.set("Added another block".to_owned())}
                        />
                        <MenuItem
                            label="Link existing…"
                            glyph=ICON_LINK
                            on_click={move || added.set("Added a link".to_owned())}
                        />
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "A caption heads a grid of layouts; arrow keys move across and down the \
                 grid and on into the rows below it."
            </Text>
            <Text style=TextStyle::CAPTION>{added}</Text>
        </List>
    }
}

#[sample]
#[component]
fn RunButtons() -> NodeId {
    let run_text = create_signal("Not running".to_owned());
    let save_text = create_signal("Not saved".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md wrap=true>
                <Button
                    label="Run the program"
                    glyph=ICON_PLAY
                    role=ButtonRole::Primary
                    menu_label="More ways to run it"
                    menu={view! {
                        <MenuItem
                            label="Run with fresh data"
                            on_click={move || run_text.set("Running the program with fresh data".to_owned())}
                        />
                        <MenuItem
                            label="Run on the web"
                            on_click={move || run_text.set("Running the program on the web".to_owned())}
                        />
                    }}
                    on_click={move || run_text.set("Running the program".to_owned())}
                />
                <Button
                    label="Save"
                    menu_label="More ways to save"
                    menu={view! {
                        <MenuItem
                            label="Save as a copy"
                            on_click={move || save_text.set("Saved a copy".to_owned())}
                        />
                    }}
                    on_click={move || save_text.set("Saved".to_owned())}
                />
            </List>
            <Text style=TextStyle::CAPTION>{run_text}</Text>
            <Text style=TextStyle::CAPTION>{save_text}</Text>
        </List>
    }
}

#[component]
pub(crate) fn OverlaysPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Popover" code={vec![FiltersButton::SOURCE, FilterPopover::SOURCE]}>
                <FiltersButton />
            </Sample>
            <Sample title="Popover without a button" code={vec![HeldPopover::SOURCE]}>
                <HeldPopover />
            </Sample>
            <Sample title="Dialog" code={vec![DiscardDialog::SOURCE]}>
                <DiscardDialog />
            </Sample>
            <Sample title="Dialog with a field" code={vec![RenameDialog::SOURCE]}>
                <RenameDialog />
            </Sample>
            <Sample title="Dialog showing a code once" code={vec![OnceDialog::SOURCE]}>
                <OnceDialog />
            </Sample>
            <Sample title="Dialog with busy and nested actions" code={vec![InviteDialog::SOURCE]}>
                <InviteDialog />
            </Sample>
            <Sample
                title="Launcher"
                code={vec![ProgramLauncher::SOURCE, programs::SOURCE, program::SOURCE]}
            >
                <ProgramLauncher />
            </Sample>
            <Sample title="Menu as a sheet" code={vec![ActionsSheet::SOURCE]}>
                <ActionsSheet />
            </Sample>
            <Sample title="Long modal sheet" code={vec![LongSheet::SOURCE]}>
                <LongSheet />
            </Sample>
            <Sample
                title="Fullscreen"
                code={vec![FullscreenButton::SOURCE, FullscreenBody::SOURCE]}
            >
                <FullscreenButton />
            </Sample>
            <Sample title="Toasts" code={vec![ToastArea::SOURCE]}>
                <ToastArea />
            </Sample>
            <Sample title="Banners" code={vec![Banners::SOURCE]}>
                <Banners />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn Banners() -> NodeId {
    let restored = create_signal(false);
    view! {
        <List spacing=Space::Md>
            <Show value={move || !restored.get()}>
                <Frame fill=ColorRole::Background>
                    <Banner
                        @test_id="demo.banner"
                        glyph=ICON_TRASH
                        title="Deleted album"
                        caption="It is in Recently Deleted."
                    >
                        <Button
                            label="Restore"
                            @test_id="demo.banner.restore"
                            on_click={move || restored.set(true)}
                        />
                    </Banner>
                </Frame>
            </Show>
            <Frame fill=ColorRole::Background>
                <Banner
                    @test_id="demo.banner.warning"
                    glyph=ICON_TRIANGLE_ALERT
                    title="This album is stored on a card that is about to be taken out."
                    warning=true
                />
            </Frame>
        </List>
    }
}

/// What a list shows while it loads and while it is empty.
#[sample]
#[component]
fn RecipeList() -> NodeId {
    let loading = create_signal(false);
    view! {
        <Frame fill=ColorRole::Surface radius=Radius::Card height=RECIPES_HEIGHT>
            <Show
                value={loading}
                fallback={move || view! {
                    <EmptyState
                        title="No recipes yet"
                        message="Recipes you save are kept here."
                        tile={view! {
                            <IconTile
                                glyph=ICON_BOOK_OPEN
                                color={Color32::from_rgb(0xcb, 0x5b, 0x7d)}
                            />
                        }}
                        action={view! {
                            <Button
                                label="Import recipes"
                                @test_id="demo.empty.import"
                                on_click={move || loading.set(true)}
                            />
                        }}
                    />
                }}
            >
                <LoadingState label="Importing recipes" />
            </Show>
        </Frame>
    }
}

/// What a page shows once it is in place and its content is not.
#[sample]
#[component]
fn RecipeOnItsWay() -> NodeId {
    view! {
        <Frame fill=ColorRole::Surface radius=Radius::Card height=RECIPES_HEIGHT>
            <LoadingLate label="Opening the recipe" />
        </Frame>
    }
}

/// Its panel is kept, so the choices made in it are still there when it opens again.
#[sample]
#[component]
fn FiltersButton() -> NodeId {
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
            <KeepAlive>
                <Button label="Filters" @test_id="demo.filters">|handle: PopupHandle|
                    <Kept>
                        <FilterPopover handle />
                    </Kept>
                </Button>
            </KeepAlive>
        </List>
    }
}

/// Shown while a signal says so, over the middle of the node it is given.
#[sample]
#[component]
fn HeldPopover() -> NodeId {
    let open = create_signal(false);
    let place = NodeRef::new();
    view! {
        <Frame
            @node_ref=&place
            border={Border::DEFAULT}
            radius=Radius::Card
            padding={Padding::all(Space::Xl2)}
            align=Align::Center
        >
            <List align=Align::Center spacing=Space::None>
                <Button
                    label="Show it here"
                    @test_id="demo.held-popover"
                    on_click={move || open.set(true)}
                />
                <PopoverPopup label="Held popover" over=place open>|_popup: PopupHandle|
                    <Text>"Escape or a press outside closes this."</Text>
                </PopoverPopup>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn FilterPopover(handle: PopupHandle) -> NodeId {
    let close = handle.close;
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::HEADING>"Filters"</Text>
            <Checkbox label="Only starred" checked=false />
            <Checkbox label="Include archived" checked=true />
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button label="Done" role=ButtonRole::Primary on_click={move || close.call(())} />
            </List>
        </List>
    }
}

#[sample]
#[component]
fn DiscardDialog() -> NodeId {
    let dialog = create_signal(false);
    let outcome = create_signal("Nothing discarded".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id={"demo.discard.open"}
                    label="Discard changes…"
                    on_click={move || dialog.set(true)}
                />
            </List>
            <Text style=TextStyle::CAPTION>{outcome}</Text>
            <Dialog
                open={dialog}
                title="Discard changes?"
                kind=DialogKind::Alert
                id="demo.discard"
                actions={vec![
                    DialogAction::destructive("Discard", move || {
                        outcome.set("Discarded the changes".to_owned());
                        dialog.set(false);
                    }),
                    DialogAction::cancel("Keep"),
                ]}
                on_dismiss={move || dialog.set(false)}
            >
                <DialogMessage
                    text="Escape, a click outside or the back gesture dismisses a dialog."
                />
            </Dialog>
        </List>
    }
}

#[sample]
#[component]
fn RenameDialog() -> NodeId {
    let dialog = create_signal(false);
    let name = create_signal("Notes".to_owned());
    let typed = create_signal(String::new());
    let blank = create_memo(move || typed.get().trim().is_empty());
    let rename = move || {
        name.set(typed.get_untracked().trim().to_owned());
        dialog.set(false);
    };
    let opener = NodeRef::new();
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @node_ref=&opener
                    @test_id={"demo.rename.open"}
                    label="Rename…"
                    on_click={move || {
                        typed.set(name.get_untracked());
                        dialog.set(true);
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION @test_id={"demo.rename.name"}>{name}</Text>
            <Dialog
                open={dialog}
                title="Rename"
                anchor={DialogAnchor::Control(opener)}
                id="demo.rename"
                actions={vec![
                    DialogAction::cancel("Cancel"),
                    DialogAction::primary("Rename", rename).disabled(blank),
                ]}
                on_dismiss={move || dialog.set(false)}
            >
                <TextInput
                    value={typed}
                    label="Name"
                    clearable=true
                    @test_id={"demo.rename.field"}
                />
            </Dialog>
        </List>
    }
}

/// A dialog that shows what cannot be had again (a code shown once): a stray press on its scrim
/// leaves it open, and it closes from Done, its close button, Escape or back.
#[sample]
#[component]
fn OnceDialog() -> NodeId {
    let dialog = create_signal(false);
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id={"demo.once.open"}
                    label="Show code…"
                    on_click={move || dialog.set(true)}
                />
            </List>
            <Dialog
                open={dialog}
                title="Recovery code"
                id="demo.once"
                dismiss_on_outside_press=false
                actions={vec![DialogAction::cancel("Done")]}
                on_dismiss={move || dialog.set(false)}
            >
                <Text color=TextColor::Muted @test_id={"demo.once.code"}>
                    "4512-8830-1197. It is shown only once: a press outside leaves it open."
                </Text>
            </Dialog>
        </List>
    }
}

#[sample]
#[component]
fn InviteDialog() -> NodeId {
    let dialog = create_signal(false);
    let email = create_signal(String::new());
    let sending = create_signal(false);
    let asking = create_signal(false);
    let blank = create_memo(move || email.get().trim().is_empty());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id={"demo.invite.open"}
                    label="Invite…"
                    on_click={move || dialog.set(true)}
                />
            </List>
            <Dialog
                open={dialog}
                title="Invite member"
                id="demo.invite"
                actions={vec![
                    DialogAction::secondary("Clear", move || asking.set(true))
                        .disabled(blank)
                        .named("clear"),
                    DialogAction::cancel("Cancel"),
                    DialogAction::primary("Send", move || sending.set(true))
                        .disabled(blank)
                        .busy(sending),
                ]}
                on_dismiss={move || {
                    sending.set(false);
                    dialog.set(false);
                }}
            >
                <TextInput value={email} label="Email address" @test_id={"demo.invite.email"} />
                <Dialog
                    open={asking}
                    kind=DialogKind::Alert
                    title="Clear the address?"
                    id="demo.invite.clear"
                    actions={vec![
                        DialogAction::destructive("Clear", move || {
                            email.set(String::new());
                            asking.set(false);
                        }),
                        DialogAction::cancel("Keep"),
                    ]}
                    on_dismiss={move || asking.set(false)}
                >
                    <DialogMessage text="A confirmation inside a dialog is an alert of its own." />
                </Dialog>
            </Dialog>
        </List>
    }
}

#[sample]
fn program(
    key: &str,
    title: &str,
    detail: &str,
    terms: &[&str],
    color: Option<Color32>,
) -> CommandPaletteItem {
    let side = LAUNCHER_ICON_PIXELS;
    let image = color.map(|color| {
        let pixels = (0..side * side)
            .flat_map(|at| {
                let (x, y) = (at % side, at / side);
                let edge = x.min(y).min(side - 1 - x).min(side - 1 - y);
                match edge < LAUNCHER_ICON_BORDER {
                    true => [255, 255, 255, 255],
                    false => color.to_array(),
                }
            })
            .collect();
        Image::from_rgba(side, side, pixels)
    });
    CommandPaletteItem {
        key: key.to_owned(),
        title: title.to_owned(),
        detail: detail.to_owned(),
        terms: terms.iter().map(|term| (*term).to_owned()).collect(),
        glyph: Some(ICON_LAYOUT_GRID),
        image,
        ..CommandPaletteItem::default()
    }
}

#[sample]
fn programs() -> Vec<CommandPaletteItem> {
    vec![
        program(
            "calculator",
            "Calculator",
            "Perform calculations",
            &["math"],
            Some(Color32::from_rgb(52, 120, 246)),
        ),
        program(
            "files",
            "Files",
            "Access and organize files",
            &["folder", "manager"],
            Some(Color32::from_rgb(245, 166, 35)),
        ),
        program(
            "firefox",
            "Firefox",
            "Browse the web",
            &["internet", "browser"],
            Some(Color32::from_rgb(230, 80, 40)),
        ),
        program(
            "terminal",
            "Terminal",
            "Use the command line",
            &["shell", "prompt"],
            None,
        ),
        program(
            "text",
            "Text Editor",
            "Edit text files",
            &["notepad"],
            Some(Color32::from_rgb(90, 180, 110)),
        ),
    ]
}

#[sample]
#[component]
fn ProgramLauncher() -> NodeId {
    let launcher = create_signal(false);
    let outcome = create_signal("Nothing launched".to_owned());
    let items = programs();
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    @test_id={"demo.launcher.open"}
                    label="Open the launcher"
                    on_click={move || launcher.set(true)}
                />
            </List>
            <Text style=TextStyle::CAPTION>{outcome}</Text>
            <CommandPalette
                open={launcher}
                items={CommandPaletteItems::list(items)}
                placeholder="Search programs"
                label="Search programs"
                id="launcher"
                on_select={move |key: String| outcome.set(format!("Launched {key}"))}
            />
        </List>
    }
}

#[sample]
#[component]
fn ProgramGrid() -> NodeId {
    let query = create_signal(String::new());
    let outcome = create_signal("Nothing launched".to_owned());
    let columns = create_memo(move || match query.with(|query| query.trim().is_empty()) {
        true => 3,
        false => 1,
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>{outcome}</Text>
            <Frame width={Extent::at_most(360.0)}>
                <SearchList
                    items={programs()}
                    query
                    columns
                    list_height={Length::AtMost(Size::Custom(240.0))}
                    placeholder="Search programs"
                    label="Search programs"
                    id="demo.programs"
                    on_select={move |key: String| outcome.set(format!("Launched {key}"))}
                />
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn OpenedSearch() -> NodeId {
    let opened = create_signal(0u32);
    let outcome = create_memo(move || format!("Opened {} times", opened.get()));
    view! {
        <Frame width={Extent::at_most(360.0)}>
            <List spacing=Space::Md>
                <SearchButton
                    label="Search"
                    shortcut={Chord::ctrl(Key::K).label()}
                    on_click={move || opened.update(|opened| *opened += 1)}
                />
                <Text style=TextStyle::CAPTION>{outcome}</Text>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn PlacedSearch() -> NodeId {
    let query = create_signal(String::new());
    let outcome = create_signal("Nothing opened".to_owned());
    let found = create_memo(move || {
        let query = query.get().trim().to_lowercase();
        ["Launch plan", "Launch notes", "Packing list"]
            .into_iter()
            .filter(|name| !query.is_empty() && name.to_lowercase().contains(&query))
            .collect::<Vec<_>>()
    });
    view! {
        <Frame width={Extent::at_most(360.0)}>
            <SearchResults
                query
                results={found}
                label="Search files"
                on_select={move |name: &'static str| outcome.set(format!("Opened {name}"))}
            >||
                <List spacing=Space::Md>
                    <SearchField placeholder="Search files, such as launch" />
                    <Text style=TextStyle::CAPTION>{outcome}</Text>
                    <SearchResultList>
                        <ForEach value={found}>|name: &'static str|
                            <SearchResult key=name label=name>
                                <Text>{name}</Text>
                            </SearchResult>
                        </ForEach>
                    </SearchResultList>
                </List>
            </SearchResults>
        </Frame>
    }
}

#[sample]
#[component]
fn LongSheet() -> NodeId {
    let sheet = create_signal(false);
    let picked = create_signal("Nothing picked".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button label="Pick a row" on_click={move || sheet.set(true)} />
            </List>
            <Text style=TextStyle::CAPTION>
                "Swipe up on the sheet to raise it, then keep swiping to scroll its rows."
            </Text>
            <Text style=TextStyle::CAPTION>{picked}</Text>
            <ModalSheet open={sheet} detent=Detent::Middle on_dismiss={move || sheet.set(false)}>
                <List spacing=Space::None>
                    <ForEach value={(1..=60).collect::<Vec<usize>>()}>|row: usize|
                        <ActionRow
                            label={format!("Row {row}")}
                            glyph=ICON_PENCIL
                            on_click={move || {
                                picked.set(format!("Picked row {row}"));
                                sheet.set(false);
                            }}
                        />
                    </ForEach>
                </List>
            </ModalSheet>
        </List>
    }
}

#[sample]
#[component]
fn ActionsSheet() -> NodeId {
    let outcome = create_signal("No action taken".to_owned());
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button
                    label="Show actions"
                    menu={view! {
                        <MenuItem
                            label="Duplicate"
                            glyph=ICON_COPY_PLUS
                            on_click={move || outcome.set("Duplicated".to_owned())}
                        />
                        <MenuItem
                            label="Rename"
                            glyph=ICON_PENCIL
                            shortcut="Ctrl+R"
                            on_click={move || outcome.set("Renamed".to_owned())}
                        />
                        <MenuItem label="Share" glyph=ICON_SHARE_2 disabled=true />
                        <MenuItem
                            label="Delete"
                            glyph=ICON_TRASH
                            danger=true
                            separated=true
                            on_click={move || outcome.set("Deleted".to_owned())}
                        />
                    }}
                />
            </List>
            <Text style=TextStyle::CAPTION>
                "Tap the button to see its menu as a sheet; swipe it down, or tap above \
                 it, to close it. A click opens the same menu under the button."
            </Text>
            <Text style=TextStyle::CAPTION>{outcome}</Text>
        </List>
    }
}

#[sample]
#[component]
fn ToastArea() -> NodeId {
    let area = beui::reactive::NodeRef::new();
    let toasts = create_signal(vec![
        Toast {
            id: 1,
            message: "Saved a copy of the workspace.".to_owned(),
            danger: false,
            ..Toast::default()
        },
        Toast {
            id: 2,
            message: "Could not run firefox: the command was not found".to_owned(),
            danger: true,
            ..Toast::default()
        },
        message_toast(3),
    ]);
    let next = create_signal(4);
    let chosen = create_signal(String::new());
    view! {
        <Frame
            @node_ref=&area
            height=TOAST_AREA_HEIGHT
            fill=ColorRole::Surface
            radius=Radius::Card
            padding=Space::Lg
        >
            <List spacing=Space::None>
                <List direction=Direction::Horizontal align=Align::Start spacing=Space::Md>
                    <Button
                        label="Show a toast"
                        on_click={move || {
                            let id = next.get_untracked();
                            next.set(id + 1);
                            toasts.update(|toasts| toasts.push(Toast {
                                id,
                                message: format!("Toast {id}, gone in a few seconds."),
                                danger: false,
                                ..Toast::default()
                            }));
                        }}
                    />
                    <Button
                        label="Show a message"
                        on_click={move || {
                            let id = next.get_untracked();
                            next.set(id + 1);
                            toasts.update(|toasts| toasts.push(message_toast(id)));
                        }}
                    />
                    <Text color=TextColor::Muted>{chosen}</Text>
                </List>
                <Text style=TextStyle::CAPTION>
                    "Swipe a toast down, or throw it, to dismiss it."
                </Text>
                <Toasts
                    anchor={area}
                    toasts={toasts}
                    on_dismiss={move |id: u64| toasts.update(|toasts| toasts.retain(|toast| toast.id != id))}
                    on_action={move |(id, key): (u64, String)| {
                        chosen.set(format!("Chose {key} on message {id}"));
                        toasts.update(|toasts| toasts.retain(|toast| toast.id != id));
                    }}
                    on_activate={move |id: u64| {
                        chosen.set(format!("Opened message {id}"));
                        toasts.update(|toasts| toasts.retain(|toast| toast.id != id));
                    }}
                />
            </List>
        </Frame>
    }
}

fn message_toast(id: u64) -> Toast {
    Toast {
        id,
        title: "Mia Chen".to_owned(),
        message: "Lunch at noon? The new place on Bridge Street has a table free.".to_owned(),
        actions: vec![
            ToastAction {
                key: "reply".to_owned(),
                label: "Reply".to_owned(),
            },
            ToastAction {
                key: "read".to_owned(),
                label: "Mark as read".to_owned(),
            },
        ],
        activates: true,
        sticky: true,
        ..Toast::default()
    }
}

#[sample]
#[component]
fn FullscreenButton() -> NodeId {
    let fullscreen = create_signal(false);
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <Button label="Go fullscreen" on_click={move || fullscreen.set(true)} />
            </List>
            <Fullscreen open={fullscreen} on_dismiss={move || fullscreen.set(false)}>
                <FullscreenBody on_close={move || fullscreen.set(false)} />
            </Fullscreen>
        </List>
    }
}

#[sample]
#[component]
fn FullscreenBody(on_close: Callback<()>) -> NodeId {
    view! {
        <Frame fill=ColorRole::Background padding=PAGE_PADDING>
            <List spacing=ROW_SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    <ListItem grow=1.0>
                        <Text style=TextStyle::TITLE>"Fullscreen"</Text>
                    </ListItem>
                    <Button label="Close" on_click={on_close} />
                </List>
                <Text color=TextColor::Muted>
                    "This covers the whole window. Escape closes it too."
                </Text>
            </List>
        </Frame>
    }
}

#[component]
pub(crate) fn RowsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="A horizontal strip" code={vec![CardStrip::SOURCE, StripCard::SOURCE]}>
                <CardStrip />
            </Sample>
            <Sample title="A scroll that fits its rows" code={vec![FittedScroll::SOURCE]}>
                <FittedScroll />
            </Sample>
            <Sample title="A scroll that goes somewhere" code={vec![JumpingScroll::SOURCE]}>
                <JumpingScroll />
            </Sample>
            <Sample title="A log that follows its end" code={vec![FollowingLog::SOURCE]}>
                <FollowingLog />
            </Sample>
            <Sample
                title="Ten thousand rows"
                code={vec![ThousandsOfRows::SOURCE, ScrollRow::SOURCE, ScrollRowFace::SOURCE]}
            >
                <ThousandsOfRows />
            </Sample>
            <Sample
                title="Selectable lines"
                code={vec![SelectableServerLog::SOURCE, ServerLine::SOURCE]}
            >
                <SelectableServerLog />
            </Sample>
            <Sample
                title="Search list as a grid"
                code={vec![ProgramGrid::SOURCE, programs::SOURCE, program::SOURCE]}
            >
                <ProgramGrid />
            </Sample>
            <Sample title="Search whose results a page places" code={vec![PlacedSearch::SOURCE]}>
                <PlacedSearch />
            </Sample>
            <Sample title="A button that opens a search" code={vec![OpenedSearch::SOURCE]}>
                <OpenedSearch />
            </Sample>
            <Sample title="Nothing here yet" code={vec![RecipeList::SOURCE]}>
                <RecipeList />
            </Sample>
            <Sample title="Still on its way" code={vec![RecipeOnItsWay::SOURCE]}>
                <RecipeOnItsWay />
            </Sample>
        </ScrollPage>
    }
}

fn server_line(index: usize) -> String {
    format!(
        "{:>5}  {}",
        index + 1,
        SERVER_MESSAGES[index % SERVER_MESSAGES.len()]
    )
}

#[sample]
#[component]
fn SelectableServerLog() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "Drag across the lines to select them; dragging past an edge scrolls. Select \
                 All and Copy reach every line, including those the list never built."
            </Text>
            <Frame
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
            >
                <Scroll max_length=SERVER_LOG_HEIGHT @test_id="rows.server">
                    <Frame
                        padding={Padding::symmetric(ROW_PADDING_HORIZONTAL, ROW_PADDING_VERTICAL)}
                    >
                        <SelectableText child_grow=1.0 @test_id="rows.server.selection">
                            <VirtualList
                                value={(0..SERVER_LINES).collect::<Vec<usize>>()}
                                item_size=SERVER_LINE_HEIGHT
                                text={server_line}
                            >|index: ReadSignal<usize>|
                                <ServerLine index />
                            </VirtualList>
                        </SelectableText>
                    </Frame>
                </Scroll>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn ServerLine(index: ReadSignal<usize>) -> NodeId {
    let line = create_memo(move || server_line(index.get()));
    view! {
        <Text style=TextStyle::CODE>{line}</Text>
    }
}

#[sample]
#[component]
fn CardStrip() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "A horizontal list scrolls with Shift+scroll, a sideways swipe, a touch \
                 drag, or the arrow keys once something in it has focus."
            </Text>
            <ListItem length=STRIP_HEIGHT>
                <Scroll direction=Direction::Horizontal>
                    <VirtualList
                        direction=Direction::Horizontal
                        value={(0..STRIP_COUNT).collect::<Vec<usize>>()}
                        item_size=STRIP_ITEM_WIDTH
                    >|index: ReadSignal<usize>|
                        <StripCard index />
                    </VirtualList>
                </Scroll>
            </ListItem>
        </List>
    }
}

#[sample]
#[component]
fn FittedScroll() -> NodeId {
    let count = create_signal(FITTED_SCROLL_ROWS);
    let rows = create_memo(move || (0..count.get()).collect::<Vec<usize>>());
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "With max_length a scroll is as long as what it holds, up to that length, \
                 and scrolls from there on."
            </Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Button label="Add a row" on_click={move || count.update(|count| *count += 1)} />
                <Button
                    label="Remove a row"
                    on_click={move || count.update(|count| *count = count.saturating_sub(1))}
                />
            </List>
            <Frame
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
            >
                <Scroll max_length=FITTED_SCROLL_HEIGHT>
                    <ForEach value={rows}>|index: usize|
                        <Frame
                            padding={Padding::symmetric(ROW_PADDING_HORIZONTAL, ROW_PADDING_VERTICAL)}
                        >
                            <Text>{format!("Row {}", index + 1)}</Text>
                        </Frame>
                    </ForEach>
                </Scroll>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn JumpingScroll() -> NodeId {
    let api = ComponentRef::<ScrollApi>::new();
    let position = create_signal(ScrollPosition::default());
    let further = move || {
        let position = position.get_untracked();
        api.get()
            .scroll_to(position.offset + position.viewport * JUMP_FURTHER);
    };
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "What someone asks to see is there at once: only the picture moves, the whole way \
                 where that is short, and else with a cut between the two places. A wheel or a \
                 finger goes on from there meanwhile."
            </Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING wrap=true>
                <Button
                    label="To the start"
                    @test_id="demo.jump.start"
                    on_click={move || api.get().scroll_to(0.0)}
                />
                <Button label="Further" @test_id="demo.jump.further" on_click=further />
                <Button
                    label="To the end"
                    @test_id="demo.jump.end"
                    on_click={move || api.get().scroll_to_end()}
                />
            </List>
            <Frame
                height=JUMP_HEIGHT
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
                @test_id="demo.jump"
            >
                <Scroll api on_change={position}>
                    <ForEach value={(0..JUMP_SECTIONS).collect::<Vec<_>>()}>|index: usize|
                        <Frame
                            padding={Padding::symmetric(ROW_PADDING_HORIZONTAL, ROW_PADDING_VERTICAL)}
                            @test_id={format!("demo.jump.{index}")}
                        >
                            <List spacing=ROW_SPACING>
                                <Text style=TextStyle::HEADING>
                                    {format!("Section {}", index + 1)}
                                </Text>
                                <Text>{log_line(index)}</Text>
                            </List>
                        </Frame>
                    </ForEach>
                </Scroll>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn FollowingLog() -> NodeId {
    let count = create_signal(LOG_FIRST_LINES);
    let lines = create_memo(move || (0..count.get()).collect::<Vec<usize>>());
    let running = create_signal(false);
    let api = ComponentRef::<ScrollApi>::new();
    let ticker = create_timer(move || {
        count.update(|count| *count += 1);
        Some(LOG_INTERVAL)
    });
    create_effect(move || match running.get() {
        true => ticker.start(LOG_INTERVAL),
        false => ticker.stop(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "With follow_end a scroll stays at its end while what it holds grows, \
                 until you scroll away; scrolling back to the end follows again."
            </Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING wrap=true>
                <LabelledSwitch label="Running" on={running} />
                <Button label="Add a line" on_click={move || count.update(|count| *count += 1)} />
                <Button label="Jump to the end" on_click={move || api.get().scroll_to_end()} />
            </List>
            <Frame
                height=LOG_HEIGHT
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
            >
                <Scroll follow_end=true api>
                    <Frame
                        padding={Padding::symmetric(ROW_PADDING_HORIZONTAL, ROW_PADDING_VERTICAL)}
                    >
                        <VirtualList
                            value={lines}
                            item_size=LOG_LINE_ESTIMATE
                        >|line: ReadSignal<usize>| {
                            let text = create_memo(move || log_line(line.get()));
                            view! {
                                <Text style=TextStyle::CODE>{text}</Text>
                            }
                        }</VirtualList>
                    </Frame>
                </Scroll>
            </Frame>
        </List>
    }
}

fn log_line(line: usize) -> String {
    let words = LOG_WORDS.len();
    let length = 1 + (line * 7) % (words * 3);
    let text = (0..length)
        .map(|word| LOG_WORDS[(line + word) % words])
        .collect::<Vec<_>>()
        .join(" ");
    format!("{:>4}  {text}", line + 1)
}

#[sample]
#[component]
fn StripCard(index: ReadSignal<usize>) -> NodeId {
    let label = create_memo(move || format!("Card {}", index.get()));
    view! {
        <Frame padding={Padding::symmetric(Space::Xs, Space::None)}>
            <Frame
                fill=ColorRole::Control
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Control
                padding={Padding::symmetric(Space::Lg, Space::Md)}
            >
                <Text align=TextAlign::Center>{label}</Text>
            </Frame>
        </Frame>
    }
}

#[sample]
#[component]
fn ThousandsOfRows() -> NodeId {
    let status = create_signal("Nothing selected".to_owned());
    let selected = create_signal(None::<usize>);
    let selection = create_selector(move || selected.get());
    let timings = create_signal(true);
    let compact = create_signal(false);
    let row_height = create_memo(move || match compact.get() {
        true => Size::Custom(COMPACT_ROW_HEIGHT),
        false => Size::Custom(ROW_HEIGHT),
    });
    let row_room = use_tap_room(row_height);
    view! {
        <List spacing=ROW_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING wrap=true>
                <Checkbox label="Show timings" checked={timings} />
                <LabelledSwitch label="Compact rows" on={compact} />
                <ListItem grow=1.0>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{status}</Text>
                </ListItem>
            </List>
            <Separator />
            <ListItem length=ROWS_HEIGHT>
                <Scroll>
                    <VirtualList
                        value={(0..ROW_COUNT).collect::<Vec<usize>>()}
                        item_size={move || row_room.get().px()}
                    >|index: ReadSignal<usize>|
                        <ScrollRow
                            index
                            selection={selection}
                            timings={timings.read_only()}
                            compact={compact.read_only()}
                            on_click={move || {
                                let index = index.get_untracked();
                                selected.set(Some(index));
                                status.set(format!("Row {index} selected"));
                            }}
                        />
                    </VirtualList>
                </Scroll>
            </ListItem>
        </List>
    }
}

#[sample]
#[component]
fn ScrollRow(
    index: ReadSignal<usize>,
    selection: Selector<Option<usize>>,
    timings: ReadSignal<bool>,
    compact: ReadSignal<bool>,
    on_click: Callback<()>,
) -> NodeId {
    let selected = create_memo(move || selection.is_selected(&Some(index.get())));
    view! {
        <unstyled::Button on_click={on_click}>|handle|
            <ScrollRowFace index handle selected timings compact />
        </unstyled::Button>
    }
}

#[sample]
#[component]
fn ScrollRowFace(
    index: ReadSignal<usize>,
    handle: unstyled::ButtonHandle,
    selected: Memo<bool>,
    timings: ReadSignal<bool>,
    compact: ReadSignal<bool>,
) -> NodeId {
    let unstyled::ButtonHandle {
        hovered, focused, ..
    } = handle;
    let vertical = create_memo(move || match compact.get() {
        true => COMPACT_ROW_PADDING_VERTICAL,
        false => ROW_PADDING_VERTICAL,
    });
    let label = create_memo(move || format!("Row {}", index.get()));
    let timing = create_memo(move || format!("{} ms", 7 + index.get() * 3 % 91));
    let value_color = create_memo(move || match selected.get() {
        true => TextColor::Accent,
        false => TextColor::Muted,
    });
    let fill_color = create_memo(move || match (selected.get(), hovered.get()) {
        (true, _) => ColorRole::Picked,
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    });
    view! {
        <Frame
            fill={fill_color}
            focus={focused}
            radius=Radius::Control
            height={use_tap_height()}
            align={beui::Align2::new(Align::Stretch, Align::Center)}
            padding={move || Padding::symmetric(ROW_PADDING_HORIZONTAL, vertical.get())}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg>
                <ListItem grow=1.0>
                    <Text>{label}</Text>
                </ListItem>
                <Show value={timings}>
                    <Text style=TextStyle::CAPTION align=TextAlign::End color={value_color}>
                        {timing}
                    </Text>
                </Show>
            </List>
        </Frame>
    }
}

#[component]
pub(crate) fn TreePage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Tree"
                code={vec![
                    ProjectTree::SOURCE,
                    tree_item::SOURCE,
                    tree_ancestors::SOURCE,
                    has_children::SOURCE,
                    visible_tree_rows::SOURCE,
                    moved_tree_rows::SOURCE,
                    moved_tree_row::SOURCE,
                ]}
            >
                <ProjectTree />
            </Sample>
            <Sample
                title="A collection, as a tree, a list or icons"
                code={vec![DiskFiles::SOURCE, disk_rows::SOURCE, disk_depth::SOURCE]}
            >
                <DiskFiles />
            </Sample>
            <Sample title="A collection, as the cells of a table" code={vec![Slots::SOURCE]}>
                <Slots />
            </Sample>
            <Sample
                title="A grid of cells, typed in where they are"
                code={vec![
                    Budget::SOURCE,
                    budget_column::SOURCE,
                    budget_value::SOURCE,
                    budget_row::SOURCE,
                    budget_cost::SOURCE,
                    budget_formula::SOURCE,
                    budget_edit::SOURCE,
                ]}
            >
                <Budget />
            </Sample>
            <Sample
                title="Treemap"
                code={vec![DiskTreemap::SOURCE, disk_level::SOURCE, disk_size::SOURCE]}
            >
                <DiskTreemap />
            </Sample>
            <Sample title="Bar chart" code={vec![FrameTimes::SOURCE, frame_time::SOURCE]}>
                <FrameTimes />
            </Sample>
        </ScrollPage>
    }
}

const COSTS: [[&str; 3]; 6] = [
    ["Venue", "1200", "yes"],
    ["Food", "about 800", ""],
    ["Music", "450", ""],
    ["Flowers", "180", "yes"],
    ["Printing", "95.5", ""],
    ["Travel", "", ""],
];

/// A disk: (name, parent, size in bytes, opens). A folder's size is its own
/// field, as a server would report it, never added up from below.
const DISK: [(&str, Option<usize>, u64, bool); 16] = [
    ("Photos", None, 6_400_000_000, true),
    ("Music", None, 2_100_000_000, true),
    ("Projects", None, 1_300_000_000, true),
    ("Notes", None, 220_000_000, false),
    ("Backups", None, 4_800_000_000, false),
    ("2025", Some(0), 3_900_000_000, true),
    ("2024", Some(0), 2_500_000_000, false),
    ("Summer", Some(5), 2_600_000_000, false),
    ("Winter", Some(5), 1_300_000_000, false),
    ("Albums", Some(1), 1_700_000_000, false),
    ("Podcasts", Some(1), 400_000_000, false),
    ("be3", Some(2), 900_000_000, false),
    ("site", Some(2), 250_000_000, false),
    ("notes.md", Some(2), 90_000_000, false),
    ("scratch", Some(2), 60_000_000, false),
    ("Readme", None, 3_000_000, false),
];

const TREEMAP_HEIGHT: f32 = 280.0;
const DISK_HEIGHT: f32 = 240.0;
/// About how tall a row of the groups is.
const GROUP_ROW: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Arranged {
    Tree,
    List,
    Groups,
    Icons(TileSize),
}

/// The disk as a tree of all of it, its top folders as headers over their files, or its top level as
/// a list or icons: one collection, whose arrangement the control picks. What is selected stays,
/// text pasted on an item (Ctrl+V) reaches the collection with its key, and F2 edits a name in any.
#[sample]
#[component]
fn DiskFiles() -> NodeId {
    let shown = create_signal(Arranged::Tree);
    let names = create_signal(DISK.map(|(name, ..)| name.to_owned()).to_vec());
    let editing = create_signal(None::<usize>);
    let expanded = create_signal(vec![0usize]);
    let status = create_signal(String::from("Nothing pasted yet"));
    let rows = create_memo(move || expanded.with(|expanded| disk_rows(None, expanded)));
    // The top folders as headers, over the files in them.
    let disk_groups = create_memo(move || {
        let mut groups = rows.get();
        groups.retain(|at| disk_depth(*at) == 0 || (disk_depth(*at) == 1 && !DISK[*at].3));
        groups
    });
    let expand = move |(at, open): (usize, bool)| {
        expanded.update(|expanded| match open {
            true => expanded.push(at),
            false => expanded.retain(|shown| *shown != at),
        });
    };
    let glyph = |at: usize| match DISK[at].3 {
        true => ICON_FOLDER,
        false => ICON_FILE,
    };
    let name =
        move |at: Memo<usize>| create_memo(move || names.with(|names| names[at.get()].clone()));
    view! {
        <List spacing=SECTION_SPACING>
            <SegmentedControl
                selected={shown}
                options={view! {
                    <ChoiceItem value={Arranged::Tree} label="Tree" @test_id="demo.disk.tree" />
                    <ChoiceItem value={Arranged::List} label="List" @test_id="demo.disk.list" />
                    <ChoiceItem
                        value={Arranged::Groups}
                        label="Groups"
                        @test_id="demo.disk.groups"
                    />
                    <ChoiceItem
                        value={Arranged::Icons(TileSize::Small)}
                        label="Small"
                        @test_id="demo.disk.small"
                    />
                    <ChoiceItem
                        value={Arranged::Icons(TileSize::Large)}
                        label="Large"
                        @test_id="demo.disk.large"
                    />
                }}
            />
            <Text style=TextStyle::CAPTION @test_id="demo.disk.status">{status}</Text>
            <ListItem length=DISK_HEIGHT>
                <Collection
                    item={move |at: usize| CollectionItem {
                        label: names.with(|names| names[at].clone()),
                        description: disk_size(DISK[at].2),
                        heading: DISK[at].3 && shown.get() == Arranged::Groups,
                        expandable: DISK[at].3,
                        expanded: expanded.with(|expanded| expanded.contains(&at)),
                        ..CollectionItem::default()
                    }}
                    editing
                    pastes={|_: usize| vec![beui::clipboard::formats::TEXT.to_owned()]}
                    on_paste={move |(at, clip): (usize, beui::ClipItem)| {
                        let text = clip.as_text().unwrap_or_default();
                        status.set(format!("Pasted \u{201c}{text}\u{201d} on {}", DISK[at].0));
                    }}
                    on_edit={move |at: usize| editing.set(Some(at))}
                    on_rename={move |(at, renamed): (usize, String)| {
                        names.update(|names| names[at] = renamed);
                        editing.set(None);
                    }}
                    on_cancel_edit={move |_: usize| editing.set(None)}
                >||
                    <Dynamic value={shown}>|shown: Arranged| {
                        match shown {
                            Arranged::Tree => view! {
                                <CollectionTree
                                    keys={rows}
                                    depth={disk_depth}
                                    entry_test_id={|at: usize| format!("demo.disk.{at}")}
                                    on_expand={expand}
                                    leading={move |row: CollectionEntryHandle<usize>| {
                                        Children::from([into_segment(view! {
                                            <Text color=TextColor::Muted>
                                                <Icon glyph={move || glyph(row.key.get())} />
                                            </Text>
                                        })])
                                    }}
                                >|row: CollectionEntryHandle<usize>|
                                    <Text>{name(row.key)}</Text>
                                </CollectionTree>
                            },
                            Arranged::List => view! {
                                <Scroll>
                                    <CollectionList
                                        keys={disk_rows(None, &[])}
                                        entry_test_id={|at: usize| format!("demo.disk.{at}")}
                                        leading={move |row: CollectionEntryHandle<usize>| {
                                            Children::from([into_segment(view! {
                                                <Text
                                                    color=TextColor::Muted
                                                    align=TextAlign::Center
                                                >
                                                    <Icon glyph={move || glyph(row.key.get())} />
                                                </Text>
                                            })])
                                        }}
                                    />
                                </Scroll>
                            },
                            Arranged::Groups => view! {
                                <Scroll>
                                    <CollectionGroups
                                        keys={disk_groups}
                                        depth={disk_depth}
                                        item_size=GROUP_ROW
                                        entry_test_id={|at: usize| format!("demo.disk.{at}")}
                                        on_expand={expand}
                                        header={move |row: CollectionEntryHandle<usize>| view! {
                                            <Frame
                                                fill=ColorRole::Surface
                                                padding={Padding::symmetric(Space::Md, Space::Xs)}
                                            >
                                                <Text style=TextStyle::CAPTION>
                                                    {name(row.key)}
                                                </Text>
                                            </Frame>
                                        }}
                                    >|row: CollectionEntryHandle<usize>|
                                        <Text>{name(row.key)}</Text>
                                    </CollectionGroups>
                                </Scroll>
                            },
                            Arranged::Icons(size) => view! {
                                <CollectionGrid
                                    keys={disk_rows(None, &[])}
                                    size
                                    entry_test_id={|at: usize| format!("demo.disk.{at}")}
                                    leading={move |tile: CollectionEntryHandle<usize>| {
                                        Children::from([into_segment(view! {
                                            <ListItem grow=1.0>
                                                <Frame align={beui::Align2::CENTER}>
                                                    <Text size={size.icon()} color=TextColor::Muted>
                                                        <Icon
                                                            glyph={move || glyph(tile.key.get())}
                                                        />
                                                    </Text>
                                                </Frame>
                                            </ListItem>
                                        })])
                                    }}
                                >|tile: CollectionEntryHandle<usize>|
                                    <Text overflow={beui::Overflow::Ellipsis}>
                                        {name(tile.key)}
                                    </Text>
                                </CollectionGrid>
                            },
                        }
                    }</Dynamic>
                </Collection>
            </ListItem>
        </List>
    }
}

/// The hours free for a meeting, a cell for each over the days. One that is taken is disabled, which
/// the arrow keys pass, and one that is not offered has no cell.
#[sample]
#[component]
fn Slots() -> NodeId {
    let picked = create_signal(None::<usize>);
    // A cell's key is its row's number times the columns, and its column's.
    let offered = |slot: &usize| *slot != 5;
    let day = |slot: usize| ["Monday", "Tuesday", "Wednesday"][slot % 3];
    let hour = |slot: usize| ["9:00", "10:00", "11:00"][slot / 3];
    let said = create_memo(move || match picked.get() {
        Some(slot) => format!("{} at {}", day(slot), hour(slot)),
        None => "Nothing picked yet".to_owned(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Collection
                label="Hours"
                item={move |slot: usize| CollectionItem {
                    label: hour(slot).to_owned(),
                    description: day(slot).to_owned(),
                    disabled: slot == 4,
                    ..CollectionItem::default()
                }}
                on_open={move |open: CollectionOpen<usize>| picked.set(Some(open.key))}
            >||
                <CollectionTable keys={(0..9).filter(offered).collect::<Vec<usize>>()}>||
                    <List spacing=Space::Xs>
                        <ForEach value={vec![0usize, 1, 2]}>|row: usize|
                            <List direction=Direction::Horizontal spacing=Space::Xs>
                                <ForEach value={vec![0usize, 1, 2]}>|column: usize| {
                                    let slot = row * 3 + column;
                                    view! {
                                        <ListItem grow=1.0>
                                            {match offered(&slot) {
                                                true => view! {
                                                    <CollectionCell
                                                        key={slot}
                                                        @test_id={format!("demo.slot.{slot}")}
                                                    />
                                                },
                                                false => view! {
                                                    <Frame />
                                                },
                                            }}
                                        </ListItem>
                                    }
                                }</ForEach>
                            </List>
                        </ForEach>
                    </List>
                </CollectionTable>
            </Collection>
            <Text style=TextStyle::CAPTION @test_id="demo.slot.picked">{said}</Text>
        </List>
    }
}

/// What is in `parent`, each folder of `expanded` followed by what is in it.
#[sample]
fn disk_rows(parent: Option<usize>, expanded: &[usize]) -> Vec<usize> {
    let mut rows = Vec::new();
    for at in (0..DISK.len()).filter(|at| DISK[*at].1 == parent) {
        rows.push(at);
        if expanded.contains(&at) {
            rows.extend(disk_rows(Some(at), expanded));
        }
    }
    rows
}

#[sample]
fn disk_depth(at: usize) -> usize {
    DISK[at].1.map_or(0, |parent| 1 + disk_depth(parent))
}

/// The series a frame's time stacks, each in the chart colour of its place.
const FRAME_PHASES: [&str; 3] = ["Layout", "Paint", "Other"];

#[sample]
#[component]
fn FrameTimes() -> NodeId {
    let series: Vec<ChartSeries> = FRAME_PHASES
        .iter()
        .zip(ColorRole::CHART)
        .map(|(label, color)| ChartSeries::new(*label, color))
        .collect();
    let bars: Rc<[ChartBar]> = (0..48).map(frame_time).collect();
    let picked = create_signal(None::<u64>);
    let hovered = create_signal(None::<u64>);
    // The legend tells of the bar pointed at, else the one picked, else the newest.
    let values = create_memo(move || {
        let frame = frame_time(hovered.get().or(picked.get()).unwrap_or(47));
        frame
            .values
            .iter()
            .map(|value| format!("{value:.1} ms"))
            .collect::<Vec<_>>()
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "Each bar is a frame, stacked by where its time went; the line is one 60 Hz frame. Point at a bar to read it; click it or use the arrow keys to pick one, and Escape to let it go."
            </Text>
            <BarChart
                @test_id={"demo.bar_chart"}
                bars
                series={series.clone()}
                slots=60usize
                top=33.0
                reference={Some(16.7)}
                picked
                label="Frame times"
                text={move |key: u64| format!("Frame {key}")}
                on_hover_change={hovered}
            />
            <ChartLegend series values />
        </List>
    }
}

/// A frame's made-up phases, in milliseconds: a steady frame, with a spike now and then.
#[sample]
fn frame_time(key: u64) -> ChartBar {
    let wave = (key % 7) as f32;
    let spike = if key % 11 == 5 { 14.0 } else { 0.0 };
    ChartBar {
        key,
        values: vec![
            2.0 + wave * 0.6 + spike,
            3.0 + (key % 3) as f32,
            1.0 + (key % 5) as f32 * 0.4,
        ],
    }
}

/// What a [`DataGrid`] shows: rows of a name, a cost and whether it is paid, each as its text.
#[sample]
#[component]
fn Budget() -> NodeId {
    let held = create_signal(COSTS.map(|row| row.map(str::to_owned).to_vec()).to_vec());
    let widths = create_signal([None::<f32>; 3]);
    let filled = create_memo(move || held.with(Vec::len));
    // One more than hold something, to type another in.
    let rows = create_memo(move || (0..filled.get() + 1).collect::<Vec<usize>>());
    let columns = create_memo(|| vec![0usize, 1, 2]);
    let selection = GridSelection::new(create_signal(None), rows, filled, columns);
    let text = move |(row, column): (usize, usize)| {
        held.with(|held| held.get(row).map(|row| row[column].clone()))
            .unwrap_or_default()
    };
    let highest = create_signal(false);
    let source = GridSource {
        column: Func::new(move |column: usize| budget_column(column, widths.get()[column])),
        value: Func::new(move |at: (usize, usize)| {
            let text = text(at);
            let cost = held.with(|held| budget_cost(held, &text));
            budget_value(at.1, text, cost)
        }),
        number: Func::new(|row: usize| row + 1),
        takes: Func::new(|_: (usize, usize)| true),
        read_only: create_memo(|| false),
        widths_read_only: create_memo(|| false),
        format: None,
        formulas: Some(GridFormulas {
            held: Func::new(move |(row, column): (Option<usize>, usize)| {
                let text = text((row?, column));
                (column == 1 && text.starts_with('=')).then_some(text)
            }),
            read: Func::new(move |typing: GridTyping<usize, usize>| {
                held.with(|held| budget_formula(held, &typing))
            }),
            named: Func::new(
                |(_, named): (GridTyping<usize, usize>, GridNamed<usize>)| match named {
                    GridNamed::Cells(area) if area.is_cell() && area.columns.start == 1 => {
                        Some(format!("B{}", area.rows.start + 1))
                    }
                    _ => None,
                },
            ),
        }),
        totals: Some(GridTotals {
            shown: create_memo(|| true),
            of: Func::new(move |column: usize| {
                let total = || held.with(|held| budget_total(held, highest.get()));
                (column == 1).then(total)
            }),
        }),
        on_edit: Callback::new(move |edit: GridEdit<usize, usize>| match edit {
            GridEdit::Widened { column, width } => {
                widths.update(|widths| widths[column] = Some(width));
            }
            edit => held.update(|held| budget_edit(held, edit)),
        }),
    };
    let formula = selection.watch_formula(source.formulas);
    let formula_text = create_memo(move || {
        let text = formula.with(|formula| Some(formula.as_ref()?.0.text.clone()));
        text.unwrap_or_default()
    });
    let references = create_memo(move || {
        let of = formula.with(|formula| Some(formula.as_ref()?.1.references.clone()));
        of.unwrap_or_default()
    });
    let total_items = RenderFn::new(move |_: ReadSignal<usize>| {
        view! {
            <MenuItem
                label="Sum"
                radio=true
                checked={move || Some(!highest.get())}
                on_click={move || highest.set(false)}
            />
            <MenuItem
                label="Highest"
                radio=true
                checked={move || Some(highest.get())}
                on_click={move || highest.set(true)}
            />
        }
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "A press selects a cell, and a drag or Shift more of them. Typing goes straight into a cell, Enter and Tab go on to the next, and the corner of the selection fills on. Ctrl+C, X and V copy to and from any spreadsheet. A head selects its column, and its edge draws it wider. A cost that begins with = adds up numbers and other costs, each named as B2 is, by a press on it or by its item. What stands below a column says what it is by a press."
            </Text>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <DataGridMenu selection source parts_test_id="demo.budget" />
                <ListItem grow=1.0 shrink=1.0>
                    <GridFormulaText
                        text={formula_text}
                        references
                        @test_id="demo.budget.formula"
                    />
                </ListItem>
            </List>
            <DataGrid selection source total_items label="Budget" parts_test_id="demo.budget" />
        </List>
    }
}

#[sample]
fn budget_column(column: usize, width: Option<f32>) -> GridColumn {
    let (name, usual) = [("Item", 180.0), ("Cost", 110.0), ("Paid", 80.0)][column];
    GridColumn {
        name: name.to_owned(),
        label: name.to_owned(),
        width: width.unwrap_or(usual),
        sorted: None,
        worked_out: false,
    }
}

/// What doesn't read as a cost is kept as it was typed, and marked.
#[sample]
fn budget_value(column: usize, text: String, cost: Option<f64>) -> GridValue {
    let cost = cost.filter(|_| column == 1);
    let wrong = column == 1 && !text.is_empty() && cost.is_none();
    GridValue {
        shown: cost.map(|cost| format!("€{cost:.2}")),
        ticked: (column == 2).then(|| text == "yes"),
        wrong: wrong.then(|| "Not a number".to_owned()),
        note: None,
        look: GridLook {
            bold: column == 0,
            align: cost.map(|_| TextAlign::End),
            ..GridLook::default()
        },
        text,
        swatch: None,
    }
}

/// The row of a cost that a formula names, as B2 is the one of the second.
#[sample]
fn budget_row(name: &str) -> Option<usize> {
    let number = name.trim().strip_prefix(['B', 'b'])?;
    number.parse::<usize>().ok()?.checked_sub(1)
}

/// What a text comes to: a number, or after `=` the sum of numbers and of costs that are numbers.
#[sample]
fn budget_cost(held: &[Vec<String>], text: &str) -> Option<f64> {
    let number = |text: &str| text.trim().parse::<f64>().ok();
    let Some(sum) = text.strip_prefix('=') else {
        return number(text);
    };
    let terms = sum.split('+').map(|term| match budget_row(term) {
        Some(row) => number(&held.get(row)?[1]),
        None => number(term),
    });
    terms.sum()
}

/// What the grid says of a formula: the costs it names, those whose item begins as the word at the
/// caret does, and what it comes to.
#[sample]
fn budget_formula(held: &[Vec<String>], typing: &GridTyping<usize, usize>) -> GridFormula {
    let text = typing.text.as_str();
    let mut references = Vec::new();
    let mut start = 1;
    for term in text.get(1..).unwrap_or_default().split('+') {
        if let Some(row) = budget_row(term).filter(|row| *row < held.len()) {
            references.push(GridReference {
                range: start..start + term.len(),
                color: row,
                areas: vec![GridArea::cell(row, 1)],
            });
        }
        start += term.len() + 1;
    }

    // With no caret it is only read.
    let before = typing.caret.and_then(|caret| text.get(..caret));
    let before = before.unwrap_or_default();
    let word = before.rfind(['=', '+']).map_or(0, |sign| sign + 1)..before.len();
    let begun = before[word.clone()].trim().to_lowercase();
    let items = held.iter().enumerate().filter(|(_, row)| {
        let item = row[0].to_lowercase();
        !begun.is_empty() && item.starts_with(&begun)
    });
    let suggestions = items.map(|(at, row)| GridSuggestion {
        name: row[0].clone(),
        about: row[1].clone(),
        text: format!("B{}", at + 1),
    });

    let cost = budget_cost(held, text);
    GridFormula {
        references,
        word,
        suggestions: suggestions.collect(),
        note: match cost {
            Some(cost) => format!("= €{cost:.2}"),
            None => "Press a cost to add it".to_owned(),
        },
        wrong: cost.is_none(),
    }
}

/// What stands below the costs.
#[sample]
fn budget_total(held: &[Vec<String>], highest: bool) -> GridTotal {
    let costs = (held.iter()).filter_map(|row| budget_cost(held, &row[1]));
    let (name, total) = match highest {
        true => ("Highest", costs.fold(0.0, f64::max)),
        false => ("Sum", costs.sum::<f64>()),
    };
    GridTotal {
        name: name.to_owned(),
        is_usual: !highest,
        text: format!("€{total:.2}"),
        wrong: None,
    }
}

#[sample]
fn budget_edit(held: &mut Vec<Vec<String>>, edit: GridEdit<usize, usize>) {
    let set = |held: &mut Vec<Vec<String>>, row: usize, column: usize, text: String| {
        if column < 3 {
            held.resize(held.len().max(row + 1), vec![String::new(); 3]);
            held[row][column] = text;
        }
    };
    match edit {
        GridEdit::Typed { row, column, text } => set(held, row, column, text),
        GridEdit::Toggled { row, column } => {
            let ticked = held.get(row).is_some_and(|row| row[column] == "yes");
            let text = if ticked { "" } else { "yes" };
            budget_edit(
                held,
                GridEdit::Typed {
                    row,
                    column,
                    text: text.to_owned(),
                },
            );
        }
        GridEdit::Cleared(area) => {
            for row in area.rows {
                area.columns
                    .clone()
                    .for_each(|column| set(held, row, column, String::new()));
            }
        }
        GridEdit::Pasted { area, item } => {
            let cells = text_to_cells(&item.as_text().unwrap_or_default());
            // Over more cells than came, they go on over and over.
            for down in 0..cells.len().max(area.rows.len()) {
                let line = &cells[down % cells.len()];
                for across in 0..line.len().max(area.columns.len()) {
                    let text = line.get(across % line.len().max(1)).cloned();
                    let column = area.columns.start + across;
                    set(
                        held,
                        area.rows.start + down,
                        column,
                        text.unwrap_or_default(),
                    );
                }
            }
        }
        // Each cell has what is in the first ones, over and over.
        GridEdit::Filled { from, to } => {
            let first = from.rows.clone().map(|row| held.get(row).cloned());
            let first = first.map(Option::unwrap_or_default).collect::<Vec<_>>();
            for row in to.rows {
                for column in to.columns.clone() {
                    let across = (column - from.columns.start) % from.columns.len();
                    let source = &first[(row - from.rows.start) % first.len()];
                    let text = source.get(from.columns.start + across);
                    set(held, row, column, text.cloned().unwrap_or_default());
                }
            }
        }
        GridEdit::Formula { .. } | GridEdit::Widened { .. } => {}
    }
}

#[sample]
#[component]
fn DiskTreemap() -> NodeId {
    let path = create_signal(Vec::<TreemapItem<usize>>::new());
    let items = create_memo(move || disk_level(path.with(|path| path.last().map(|item| item.key))));
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "Each tile's area is its size; pointing at one or focusing it names it. A press, Enter or Space goes into a tile that opens, and Up, Backspace or Alt+Up comes back out. The arrow keys move between tiles."
            </Text>
            <ListItem length=TREEMAP_HEIGHT>
                <Treemap
                    items
                    path
                    format={disk_size}
                    label="Disk"
                    tile_test_id="demo.treemap.tile"
                    up_test_id="demo.treemap.up"
                />
            </ListItem>
        </List>
    }
}

#[sample]
fn disk_level(parent: Option<usize>) -> Vec<TreemapItem<usize>> {
    DISK.iter()
        .enumerate()
        .filter(|(_, (_, above, _, _))| *above == parent)
        .map(|(key, (label, _, size, opens))| TreemapItem {
            key,
            label: (*label).to_owned(),
            size: *size,
            opens: *opens,
        })
        .collect()
}

#[sample]
fn disk_size(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

#[sample]
#[component]
fn ProjectTree() -> NodeId {
    let nodes = create_signal(
        TREE_NODES
            .iter()
            .enumerate()
            .map(|(row, (_, depth))| (row, *depth))
            .collect::<Vec<_>>(),
    );
    let collapsed = create_signal(Vec::<usize>::new());
    let open = create_signal(None::<usize>);
    let chosen = create_signal(None::<String>);
    let names = create_signal(TREE_NODES.map(|(name, _)| name.to_owned()).to_vec());
    let editing = create_signal(None::<usize>);
    let name = move |row: usize| names.with(|names| names[row].clone());
    let keys = create_memo(move || nodes.with(|nodes| visible_tree_rows(nodes, &collapsed.get())));
    let selected = create_signal(Vec::<usize>::new());
    let status_text = create_memo(move || {
        let several = selected.with(Vec::len);
        match (chosen.get(), open.get()) {
            (Some(chosen), _) => chosen,
            _ if several > 1 => format!("{several} rows are selected"),
            (None, Some(row)) => format!("{} is open", name(row)),
            (None, None) => "Nothing is open".to_owned(),
        }
    });
    // The rows carried are lifted by their keys, which the tree takes back wherever moving them
    // there changes it.
    let drops = RowDrops::new(
        move |rows: &Vec<usize>| {
            let rows = rows.clone();
            move |drop: &RowDrop<usize>| {
                nodes.with(|nodes| moved_tree_rows(nodes, &rows, drop).is_some())
            }
        },
        move |rows: Vec<usize>, drop: RowDrop<usize>| {
            let moved = nodes.with_untracked(|nodes| moved_tree_rows(nodes, &rows, &drop));
            if let Some(moved) = moved {
                chosen.set(Some(match &rows[..] {
                    [row] => format!("Moved {}", name(*row)),
                    rows => format!("Moved {} rows", rows.len()),
                }));
                nodes.set(moved);
            }
        },
    );
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "Click a row to select it, with Ctrl or Shift to select several, or hold a finger on one and tap others. Drag rows to move them, or press F2 to rename one."
            </Text>
            <ListItem length=TREE_HEIGHT>
                <Collection
                    item={move |row: usize| nodes.with(|nodes| tree_item(nodes, row, &name(row), &collapsed.get()))}
                    current={open}
                    editing
                    drag={|rows: Vec<usize>| Some(beui::drag::Carry::new(rows))}
                    drops={vec![drops.clone()]}
                    menu={move |row: usize| Some(ItemMenu::new(move || view! {
                        <MenuItem
                            label="Rename"
                            glyph=ICON_PENCIL
                            @test_id={"demo.tree.rename".to_owned()}
                            on_click={move || editing.set(Some(row))}
                        />
                        <MenuItem
                            label="Delete"
                            glyph=ICON_TRASH
                            danger=true
                            on_click={move || {
                                let several = selected.get_untracked();
                                chosen.set(Some(match several.len() > 1 && several.contains(&row) {
                                    true => format!("Delete {} rows", several.len()),
                                    false => format!("Delete {}", name(row)),
                                }));
                            }}
                        />
                    }))}
                    selected={create_memo(move || selected.get())}
                    on_select={selected}
                    on_edit={move |row: usize| editing.set(Some(row))}
                    on_rename={move |(row, renamed): (usize, String)| {
                        chosen.set(Some(format!("Renamed {} to {renamed}", name(row))));
                        names.update(|names| names[row] = renamed);
                        editing.set(None);
                    }}
                    on_cancel_edit={move |row: usize| {
                        chosen.set(Some(format!("Kept {}", name(row))));
                        editing.set(None);
                    }}
                    on_open={move |CollectionOpen { key: row, .. }: CollectionOpen<usize>| {
                        // A folder is selected and nothing more: what is open stays so.
                        chosen.set(None);
                        if !nodes.with_untracked(|nodes| has_children(nodes, row)) {
                            open.set(Some(row));
                        }
                    }}
                >||
                    <CollectionTree
                        keys
                        depth={move |row: usize| nodes.with(|nodes| depth_of(nodes, row))}
                        ancestors={move |row: usize| nodes.with(|nodes| tree_ancestors(nodes, row))}
                        entry_test_id={|row: usize| format!("demo.tree.{row}")}
                        on_reveal={move |row: usize| {
                            collapsed.update(|collapsed| {
                                let ancestors = nodes.with(|nodes| tree_ancestors(nodes, row));
                                collapsed.retain(|candidate| !ancestors.contains(candidate));
                            });
                        }}
                        leading={move |row: CollectionEntryHandle<usize>| {
                            let glyph = create_memo(move || match nodes.with(|nodes| has_children(nodes, row.key.get())) {
                                true => ICON_FOLDER,
                                false => ICON_FILE,
                            });
                            Children::from([into_segment(view! {
                                <Text color=TextColor::Muted>
                                    <Icon glyph=glyph />
                                </Text>
                            })])
                        }}
                        on_expand={move |(row, expanded): (usize, bool)| {
                            collapsed.update(|collapsed| {
                                collapsed.retain(|candidate| *candidate != row);
                                if !expanded {
                                    collapsed.push(row);
                                }
                            });
                        }}
                    >|row: CollectionEntryHandle<usize>|
                        <Text>{create_memo(move || name(row.key.get()))}</Text>
                    </CollectionTree>
                </Collection>
            </ListItem>
            <Text style=TextStyle::CAPTION>{status_text}</Text>
        </List>
    }
}

#[sample]
fn tree_item(
    nodes: &[(usize, usize)],
    row: usize,
    name: &str,
    collapsed: &[usize],
) -> CollectionItem {
    CollectionItem {
        label: name.to_owned(),
        expandable: has_children(nodes, row),
        expanded: !collapsed.contains(&row),
        ..CollectionItem::default()
    }
}

fn depth_of(nodes: &[(usize, usize)], row: usize) -> usize {
    nodes
        .iter()
        .find(|(id, _)| *id == row)
        .map_or(0, |(_, depth)| *depth)
}

#[sample]
fn tree_ancestors(nodes: &[(usize, usize)], row: usize) -> Vec<usize> {
    let Some(at) = nodes.iter().position(|(id, _)| *id == row) else {
        return Vec::new();
    };
    let mut depth = nodes[at].1;
    let mut ancestors: Vec<usize> = nodes[..at]
        .iter()
        .rev()
        .filter(|(_, above)| {
            let outer = *above < depth;
            if outer {
                depth = *above;
            }
            outer
        })
        .map(|(id, _)| *id)
        .collect();
    ancestors.reverse();
    ancestors
}

#[sample]
fn has_children(nodes: &[(usize, usize)], row: usize) -> bool {
    nodes
        .iter()
        .position(|(id, _)| *id == row)
        .is_some_and(|at| {
            nodes
                .get(at + 1)
                .is_some_and(|(_, depth)| *depth > nodes[at].1)
        })
}

#[sample]
fn visible_tree_rows(nodes: &[(usize, usize)], collapsed: &[usize]) -> Vec<usize> {
    let mut rows = Vec::new();
    let mut hidden_below: Option<usize> = None;
    for (row, depth) in nodes {
        match hidden_below {
            Some(limit) if *depth > limit => continue,
            _ => hidden_below = None,
        }
        rows.push(*row);
        if collapsed.contains(row) {
            hidden_below = Some(*depth);
        }
    }
    rows
}

fn subtree_end(nodes: &[(usize, usize)], at: usize) -> usize {
    let depth = nodes[at].1;
    at + 1
        + nodes[at + 1..]
            .iter()
            .take_while(|(_, below)| *below > depth)
            .count()
}

/// The tree once `moved` go where `drop` says, one after the other: none where one would go beneath
/// itself, or nothing changes.
#[sample]
fn moved_tree_rows(
    nodes: &[(usize, usize)],
    moved: &[usize],
    drop: &RowDrop<usize>,
) -> Option<Vec<(usize, usize)>> {
    let beneath = |row: usize| {
        let above = tree_ancestors(nodes, row);
        above.iter().any(|above| moved.contains(above))
    };
    let into = match drop {
        RowDrop::Into(folder) => Some(*folder),
        RowDrop::Among { parent, .. } => *parent,
    };
    if into.is_some_and(|into| moved.contains(&into) || beneath(into)) {
        return None;
    }
    let (mut placed, mut drop) = (nodes.to_vec(), drop.clone());
    // What is beneath another of them goes with it.
    for row in moved.iter().filter(|row| !beneath(**row)) {
        if let Some(moved) = moved_tree_row(&placed, *row, &drop) {
            placed = moved;
        }
        if let RowDrop::Among { after, .. } = &mut drop {
            *after = Some(*row);
        }
    }
    (placed != nodes).then_some(placed)
}

#[sample]
fn moved_tree_row(
    nodes: &[(usize, usize)],
    moved: usize,
    drop: &RowDrop<usize>,
) -> Option<Vec<(usize, usize)>> {
    let from = nodes.iter().position(|(id, _)| *id == moved)?;
    let carried = nodes[from..subtree_end(nodes, from)].to_vec();
    let mut rest: Vec<(usize, usize)> = nodes[..from]
        .iter()
        .chain(&nodes[from + carried.len()..])
        .copied()
        .collect();
    let find = |id: usize| rest.iter().position(|(shown, _)| *shown == id);
    let (at, depth) = match drop {
        RowDrop::Into(folder) => {
            let at = find(*folder).filter(|at| has_children(&rest, rest[*at].0))?;
            (subtree_end(&rest, at), rest[at].1 + 1)
        }
        RowDrop::Among { parent, after } => {
            let depth = match parent {
                Some(parent) => rest[find(*parent)?].1 + 1,
                None => 0,
            };
            let at = match (after, parent) {
                (Some(after), _) => subtree_end(&rest, find(*after)?),
                (None, Some(parent)) => find(*parent)? + 1,
                (None, None) => 0,
            };
            (at, depth)
        }
    };
    let shift = depth as isize - carried[0].1 as isize;
    let placed = carried
        .iter()
        .map(|(id, below)| (*id, below.saturating_add_signed(shift)));
    rest.splice(at..at, placed);
    (rest != nodes).then_some(rest)
}

#[component]
pub(crate) fn LayoutPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Cards in a stack" code={vec![StackedCards::SOURCE]}>
                <StackedCards />
            </Sample>
            <Sample title="Disclosures" code={vec![Disclosures::SOURCE]}>
                <Disclosures />
            </Sample>
            <Sample title="Settings sections" code={vec![SettingsSections::SOURCE]}>
                <SettingsSections />
            </Sample>
            <Sample title="Page" code={vec![ProfilePage::SOURCE]}>
                <ProfilePage />
            </Sample>
            <Sample title="Table" code={vec![PlanetTable::SOURCE]}>
                <PlanetTable />
            </Sample>
            <Sample title="Separators and borders" code={vec![Separators::SOURCE]}>
                <Separators />
            </Sample>
            <Sample title="Frame tokens" code={vec![FrameTokens::SOURCE]}>
                <FrameTokens />
            </Sample>
            <Sample title="Spacers" code={vec![SpacedMarks::SOURCE]}>
                <SpacedMarks />
            </Sample>
            <Sample title="Movements" code={vec![Movements::SOURCE]}>
                <Movements />
            </Sample>
            <Sample title="Pictures" code={vec![Pictures::SOURCE, sunset::SOURCE]}>
                <Pictures />
            </Sample>
            <Sample title="A scroll inside a scroll" code={vec![NestedScroll::SOURCE]}>
                <NestedScroll />
            </Sample>
            <Sample
                title="A scroll that reaches its card's edges"
                code={vec![ReachingScroll::SOURCE]}
            >
                <ReachingScroll />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
fn sunset() -> Image {
    const SIDE: u32 = 48;
    let pixels = (0..SIDE * SIDE)
        .flat_map(|at| {
            let (x, y) = (at % SIDE, at / SIDE);
            let shade = |of: u32| (of * 255 / (SIDE - 1)) as u8;
            [255 - shade(y) / 2, shade(x) / 2 + 64, shade(y), 255]
        })
        .collect();
    Image::from_rgba(SIDE, SIDE, pixels)
}

#[sample]
#[component]
fn Pictures() -> NodeId {
    const RADII: [Radius; 4] = [Radius::None, Radius::Inner, Radius::Card, Radius::Full];
    let image = sunset();
    view! {
        <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
            <ForEach value={(0..RADII.len()).collect::<Vec<_>>()}>|index: usize| {
                let image = image.clone();
                view! {
                    <List spacing=Space::Xs>
                        <Frame width={Size::Xl2} height={Size::Xl2}>
                            <Picture image={Some(image)} fit=ImageFit::Fill radius={RADII[index]} />
                        </Frame>
                        <Text style=TextStyle::CAPTION>{RADII[index].name()}</Text>
                    </List>
                }
            }</ForEach>
        </List>
    }
}

#[sample]
#[component]
fn SpacedMarks() -> NodeId {
    view! {
        <List @test_id="demo.layout.spacers" spacing=Space::Xs>
            <ForEach value={(0..Space::ALL.len()).collect::<Vec<_>>()}>|index: usize|
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <Frame
                        width=Size::Xs
                        height=Size::Xs
                        fill=ColorRole::Accent
                        radius=Radius::Inner
                    />
                    <Spacer width={Space::ALL[index]} />
                    <Frame
                        width=Size::Xs
                        height=Size::Xs
                        fill=ColorRole::Accent
                        radius=Radius::Inner
                    />
                    <Spacer />
                    <Text style=TextStyle::CAPTION>{Space::ALL[index].name()}</Text>
                </List>
            </ForEach>
        </List>
    }
}

const PLOT_STEPS: usize = 24;
const PLOT_HEIGHT: f32 = 40.0;
const PLOT_DOT: f32 = 3.0;

/// Where `movement`'s easing has a motion at each of `PLOT_STEPS` even steps.
fn eased(movement: Movement) -> Vec<f32> {
    let last = (PLOT_STEPS - 1) as f32;
    (0..PLOT_STEPS)
        .map(|step| movement.easing().sample(step as f32 / last))
        .collect()
}

/// How far a plotted spring travels, in pixels: a spring comes to rest by
/// pixel distances, so it runs over a real one and is drawn as a share of it.
const SPRUNG_DISTANCE: f32 = 200.0;

/// Where `movement`'s spring has a motion let go still, over 0.3 seconds.
fn sprung(movement: Movement) -> Vec<f32> {
    let spring = movement.spring();
    let step = 0.3 / (PLOT_STEPS - 1) as f32;
    let mut motion = SpringMotion::new(SPRUNG_DISTANCE, 0.0);
    (0..PLOT_STEPS)
        .map(|index| {
            if index > 0 {
                motion.advance(spring, step);
            }
            1.0 - motion.displacement / SPRUNG_DISTANCE
        })
        .collect()
}

#[sample]
#[component]
fn Movements() -> NodeId {
    view! {
        <List @test_id="demo.layout.movements" spacing=Space::Md>
            <ForEach value={Movement::ALL.to_vec()}>|movement: Movement|
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Lg>
                    <Frame width={Size::Custom(56.0)}>
                        <Text style=TextStyle::CAPTION>{movement.name()}</Text>
                    </Frame>
                    <MovementPlot points={eased(movement)} />
                    <MovementPlot points={sprung(movement)} />
                </List>
            </ForEach>
        </List>
    }
}

/// `points` from 0 to 1 (a spring may pass 1), a dot each, left to right.
#[component]
fn MovementPlot(points: Vec<f32>) -> NodeId {
    let points = std::rc::Rc::new(points);
    let room = PLOT_HEIGHT - PLOT_DOT;
    view! {
        <Frame fill=ColorRole::Shade radius=Radius::Inner padding=Space::Xs>
            <List direction=Direction::Horizontal spacing=Space::Xs2>
                <ForEach value={(0..points.len()).collect::<Vec<_>>()}>|index: usize| {
                    let y = (1.2 - points[index]) / 1.4 * room;
                    view! {
                        <Frame
                            width={Size::Custom(PLOT_DOT)}
                            height={Size::Custom(PLOT_HEIGHT)}
                            align={beui::Align2::START}
                        >
                            <Frame
                                width={Size::Custom(PLOT_DOT)}
                                height={Size::Custom(PLOT_DOT)}
                                fill=ColorRole::Accent
                                radius=Radius::Full
                                translate={beui::Vec2::new(0.0, y)}
                            />
                        </Frame>
                    }
                }</ForEach>
            </List>
        </Frame>
    }
}

#[sample]
#[component]
fn FrameTokens() -> NodeId {
    const BORDERS: [(&str, Border); 4] = [
        ("default", Border::DEFAULT),
        ("focus", Border::FOCUS),
        (
            "danger, focus width",
            Border {
                width: Stroke::Focus,
                ..Border::new(ColorRole::Danger)
            },
        ),
        (
            "focus offset",
            Border {
                offset: Stroke::Focus,
                ..Border::DEFAULT
            },
        ),
    ];
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <ForEach value={ColorRole::ROLES.to_vec()}>|role: ColorRole|
                    <List spacing=Space::Xs>
                        <Frame
                            width={Size::Custom(88.0)}
                            height={Size::Lg}
                            fill=role
                            border=Border::DEFAULT
                            radius=Radius::Inner
                        />
                        <Text style=TextStyle::CAPTION>{role.name()}</Text>
                    </List>
                </ForEach>
            </List>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <ForEach value={(0..Radius::ALL.len()).collect::<Vec<_>>()}>|index: usize|
                    <List spacing=Space::Xs>
                        <Frame
                            width={Size::Xl2}
                            height={Size::Xl2}
                            fill=ColorRole::AccentSoft
                            radius={Radius::ALL[index]}
                        />
                        <Text style=TextStyle::CAPTION>{Radius::ALL[index].name()}</Text>
                    </List>
                </ForEach>
            </List>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <ForEach value={(0..Space::ALL.len()).collect::<Vec<_>>()}>|index: usize|
                    <List spacing=Space::Xs>
                        <Frame fill=ColorRole::Surface border=Border::DEFAULT radius=Radius::Inner>
                            <Frame padding={Space::ALL[index]}>
                                <Frame width=Size::Xs height=Size::Xs fill=ColorRole::AccentSoft />
                            </Frame>
                        </Frame>
                        <Text style=TextStyle::CAPTION>{Space::ALL[index].name()}</Text>
                    </List>
                </ForEach>
            </List>
            <List direction=Direction::Horizontal wrap=true align=Align::End spacing=ROW_SPACING>
                <ForEach value={(0..7).collect::<Vec<_>>()}>|index: usize|
                    <List spacing=Space::Xs>
                        <Frame
                            width={Size::ALL[index]}
                            height={Size::ALL[index]}
                            fill=ColorRole::AccentSoft
                            radius=Radius::Inner
                        />
                        <Text style=TextStyle::CAPTION>{Size::ALL[index].name()}</Text>
                    </List>
                </ForEach>
            </List>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <ForEach value={(0..BORDERS.len()).collect::<Vec<_>>()}>|index: usize|
                    <List spacing=Space::Xs>
                        <Frame
                            width={Size::Custom(88.0)}
                            height={Size::Xl2}
                            fill=ColorRole::Surface
                            border={Some(BORDERS[index].1)}
                            radius=Radius::Control
                        />
                        <Text style=TextStyle::CAPTION>{BORDERS[index].0}</Text>
                    </List>
                </ForEach>
            </List>
        </List>
    }
}

#[sample]
#[component]
fn StackedCards() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "A stack lays its children side by side, and one above the other once it is narrow."
            </Text>
            <Stack spacing=COLUMN_SPACING narrow={narrower_than(COLUMNS_BREAKPOINT)}>
                <ListItem grow=0.5>
                    <Card>
                        <List spacing=Space::Xs>
                            <Text style=TextStyle::CAPTION>"Left"</Text>
                            <Text style=TextStyle::DISPLAY>"42"</Text>
                        </List>
                    </Card>
                </ListItem>
                <ListItem grow=0.5>
                    <Card>
                        <List spacing=Space::Xs>
                            <Text style=TextStyle::CAPTION>"Right"</Text>
                            <Text style=TextStyle::DISPLAY>"17"</Text>
                        </List>
                    </Card>
                </ListItem>
            </Stack>
        </List>
    }
}

#[sample]
#[component]
fn Disclosures() -> NodeId {
    view! {
        <Card>
            <List spacing=ROW_SPACING>
                <Disclosure title="About" open=true>
                    <Text color=TextColor::Muted>
                        "beui keeps a retained tree of nodes. Base nodes carry \
                         behaviour only, unstyled components compose them, and the \
                         styled components paint them."
                    </Text>
                </Disclosure>
                <Separator />
                <Disclosure title="Layout" open=false>
                    <Text color=TextColor::Muted>
                        "Layout is linear in the number of nodes, and only the \
                         parts of the tree whose inputs changed are laid out again."
                    </Text>
                </Disclosure>
                <Separator />
                <Disclosure
                    title="More options"
                    detail="Repeats, ends at midnight"
                    size=TextSize::Body
                    open=false
                >
                    <Text color=TextColor::Muted>
                        "A smaller one tucks options away inside a form, and says \
                         what is set while it is closed."
                    </Text>
                </Disclosure>
            </List>
        </Card>
    }
}

const PAGE_HEIGHT: f32 = 340.0;

#[sample]
#[component]
fn ProfilePage() -> NodeId {
    let name = create_signal("Ada".to_owned());
    let handle = create_signal("ada lovelace".to_owned());
    let problem = create_memo(move || match handle.with(|handle| handle.contains(' ')) {
        true => "A handle has no spaces.".to_owned(),
        false => String::new(),
    });
    view! {
        <Frame height={Size::Custom(PAGE_HEIGHT)} border={Border::DEFAULT} radius=Radius::Card>
            <Page
                title="Profile"
                description="A page insets its sections, keeps them no wider than reads well, and scrolls."
            >
                <Section
                    title="You"
                    description="How other people see you."
                    @test_id="demo.page.you"
                >
                    <Form>
                        <Field label="Name">
                            <TextInput value={name} label="Name" />
                        </Field>
                        <Field
                            label="Handle"
                            description="What people type to mention you."
                            error={problem}
                        >
                            <TextInput value={handle} label="Handle" @test_id="demo.page.handle" />
                        </Field>
                    </Form>
                </Section>
                <Section title="Devices" @test_id="demo.page.devices">
                    <Text color=TextColor::Muted>"Only this one."</Text>
                </Section>
            </Page>
        </Frame>
    }
}

#[sample]
#[component]
fn PlanetTable() -> NodeId {
    const PLANETS: [(&str, &str, &str, &str); 3] = [
        ("Mercury", "88 days", "None", ""),
        ("Earth", "365 days", "1", "The Moon"),
        ("Jupiter", "12 years", "95", "Four large ones"),
    ];
    view! {
        <Section
            grouped=true
            title="Planets"
            description="A table heads its rows down the side and its columns along the top. A cell can carry a caption under its value."
        >
            <Table
                label="Planets"
                heading="Planet"
                columns={vec![TableColumn::new("Year"), TableColumn::new("Moons").caption("Known")]}
            >
                <ForEach
                    value={PLANETS.to_vec()}
                >|(name, year, moons, caption): (&'static str, &'static str, &'static str, &'static str)|
                    <TableRow
                        label={name.to_owned()}
                        @test_id={format!("table.{}", name.to_lowercase())}
                    >||
                        <TableCell
                            text={year.to_owned()}
                            color=TextColor::Muted
                            @test_id={format!("table.{}.year", name.to_lowercase())}
                        />
                        <TableCell
                            text={moons.to_owned()}
                            caption={caption.to_owned()}
                            @test_id={format!("table.{}.moons", name.to_lowercase())}
                        />
                    </TableRow>
                </ForEach>
            </Table>
        </Section>
    }
}

#[sample]
#[component]
fn SettingsSections() -> NodeId {
    let sounds = create_signal(true);
    let volume = create_signal(DEFAULT_VOLUME);
    let size = create_signal(Some("medium"));
    let effects = create_signal(true);
    let volume_changed = create_memo(move || volume.get() != DEFAULT_VOLUME);
    let size_changed = create_memo(move || size.get() != Some("medium"));
    let haptics = create_signal(false);
    let haptics_pinned = create_signal(true);
    let haptics_changed = create_memo(move || haptics.get());
    let pinned = create_memo(move || Some(haptics_pinned.get()));
    let note = create_memo(move || match haptics_pinned.get() {
        true => "Kept on this device".to_owned(),
        false => String::new(),
    });
    view! {
        <List spacing=SECTION_SPACING>
            <Section
                grouped=true
                title="Sound"
                description="A row lays its label beside its control, and stacks them once narrow. A changed setting is marked, and its menu brings back the default and can hold more, with a note under its label."
            >
                <SettingsRow
                    label="Sounds"
                    description="Play a sound when something finishes."
                    compact=true
                >||
                    <Switch label="Sounds" on={sounds} />
                </SettingsRow>
                <SettingsRow
                    label="Volume"
                    modified={volume_changed}
                    menu={view! {
                        <MenuItem
                            label="Reset to default"
                            glyph={beui::icons::ICON_ROTATE_CCW.to_owned()}
                            on_click={move || volume.set(DEFAULT_VOLUME)}
                        />
                    }}
                >||
                    <ListItem grow=1.0>
                        <Slider value={volume} min=0.0 max=1.0 label="Volume" />
                    </ListItem>
                </SettingsRow>
                <SettingsRow
                    label="Text size"
                    modified={size_changed}
                    menu={view! {
                        <MenuItem
                            label="Reset to default"
                            glyph={beui::icons::ICON_ROTATE_CCW.to_owned()}
                            on_click={move || size.set(Some("medium"))}
                        />
                    }}
                >||
                    <ListItem grow=1.0>
                        <Select
                            width={Extent::fraction(1.0)}
                            options={view! {
                                <ChoiceItem value="small" label="Small" />
                                <ChoiceItem value="medium" label="Medium" />
                                <ChoiceItem value="large" label="Large" />
                            }}
                            selected={size}
                            label="Text size"
                        />
                    </ListItem>
                </SettingsRow>
                <SettingsRow
                    label="Vibrate"
                    compact=true
                    modified={haptics_changed}
                    note={note}
                    menu={view! {
                        <MenuItem
                            label="Keep on this device"
                            glyph={beui::icons::ICON_PIN.to_owned()}
                            checked={pinned}
                            on_click={move || haptics_pinned.update(|on| *on = !*on)}
                        />
                        <MenuItem
                            label="Reset to default"
                            glyph={beui::icons::ICON_ROTATE_CCW.to_owned()}
                            on_click={move || haptics.set(false)}
                        />
                    }}
                >||
                    <Switch label="Vibrate" on={haptics} />
                </SettingsRow>
                <GroupedRow modified={effects}>
                    <ActionRow
                        label="Sound effects"
                        detail="A row that acts opens a page of its own."
                        trailing=RowTrailing::Chevron
                        on_click={|| {}}
                    />
                </GroupedRow>
                <SettingsRow
                    label="Ada"
                    description="ada@example.org"
                    warning="Nobody invited them."
                >||
                    <Button label="Make administrator" on_click={|| {}} />
                    <Button
                        icon_only=true
                        glyph={beui::icons::ICON_USER_MINUS}
                        label="Remove"
                        on_click={|| {}}
                    />
                </SettingsRow>
            </Section>
        </List>
    }
}

#[sample]
#[component]
fn Separators() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Text>"One"</Text>
                <Separator direction=Direction::Vertical length=TOOLBAR_RULE_LENGTH />
                <Text>"Two"</Text>
                <Separator direction=Direction::Vertical length=TOOLBAR_RULE_LENGTH />
                <Text>"Three"</Text>
            </List>
            <Separator />
            <Frame border={Border::DEFAULT} radius=Radius::Card padding=ROW_SPACING>
                <Text>"A border drawn around whatever it holds"</Text>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn NestedScroll() -> NodeId {
    view! {
        <Card>
            <List spacing=Space::None>
                <ListItem length=NESTED_SCROLL_HEIGHT>
                    <Scroll>
                        <List spacing=Space::Xs>
                            <ForEach
                                value={(1..=NESTED_SCROLL_ROWS).collect::<Vec<usize>>()}
                            >|line: usize|
                                <Text>{format!("Line {line}")}</Text>
                            </ForEach>
                        </List>
                    </Scroll>
                </ListItem>
            </List>
        </Card>
    }
}

#[sample]
#[component]
fn ReachingScroll() -> NodeId {
    view! {
        <Card>
            <List spacing=Space::None>
                <ListItem length=NESTED_SCROLL_HEIGHT>
                    <Scroll>
                        <List spacing=Space::Md>
                            <ForEach
                                value={(1..=NESTED_SCROLL_ROWS).collect::<Vec<usize>>()}
                            >|topic: usize|
                                <Checkbox label={format!("Topic {topic}")} checked=false />
                            </ForEach>
                        </List>
                    </Scroll>
                </ListItem>
            </List>
        </Card>
    }
}

#[component]
pub(crate) fn EditorPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="Markdown editor" code={vec![MarkdownEditor::SOURCE]}>
                <MarkdownEditor />
            </Sample>
            <Sample title="Read-only text" code={vec![ReadOnlyNote::SOURCE]}>
                <ReadOnlyNote />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn MarkdownEditor() -> NodeId {
    let document =
        Arc::new(TextBuffer::new(EDITOR_TEXT)) as Arc<dyn beui_text_editor_core::Document>;
    let state = TextAreaState::new(document);
    state.execute(EditorCommand::SetLanguage(TextLanguage::Markdown));
    view! {
        <List spacing=ROW_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <Button
                    label="Bold"
                    on_click={move || state.execute(EditorCommand::Markdown(MarkdownCommand::Bold))}
                />
                <Button
                    label="Italic"
                    on_click={move || {
                        state.execute(EditorCommand::Markdown(MarkdownCommand::Italic));
                    }}
                />
            </List>
            <ListItem length=EDITOR_HEIGHT>
                <TextArea @test_id="demo.markdown-editor" state={state} />
            </ListItem>
        </List>
    }
}

#[sample]
#[component]
fn ReadOnlyNote() -> NodeId {
    let document = Arc::new(TextBuffer::new(NOTE_TEXT)) as Arc<dyn beui_text_editor_core::Document>;
    let state = TextAreaState::new(document);
    view! {
        <List spacing=Space::None>
            <ListItem length=NOTE_HEIGHT>
                <TextArea
                    @test_id={"demo.read-only-note"}
                    state={state}
                    read_only=true
                    color=TextColor::Accent
                    size=TextSize::Name
                    line_numbers=false
                    find=false
                />
            </ListItem>
        </List>
    }
}

#[component]
pub(crate) fn CanvasPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Pan and zoom"
                code={vec![
                    ZoomableStage::SOURCE,
                    CanvasBoard::SOURCE,
                    StageCard::SOURCE,
                ]}
            >
                <ZoomableStage />
            </Sample>
        </ScrollPage>
    }
}

#[sample]
#[component]
fn ZoomableStage() -> NodeId {
    let camera = Camera::new(Some(STAGE_WORLD));
    let zoom_label = create_memo(move || format!("{:.0}%", camera.scale().get() * 100.0));
    view! {
        <List spacing=ROW_SPACING>
            <List direction=Direction::Horizontal align=Align::Center spacing=ROW_SPACING>
                <ListItem grow=1.0>
                    <Text style=TextStyle::CAPTION>{zoom_label}</Text>
                </ListItem>
                <ListItem length=ICON_BUTTON_WIDTH>
                    <Button label="-" on_click={move || camera.zoom(1.0 / ZOOM_STEP)} />
                </ListItem>
                <ListItem length=ICON_BUTTON_WIDTH>
                    <Button label="+" on_click={move || camera.zoom(ZOOM_STEP)} />
                </ListItem>
                <Button label="Fit" on_click={move || camera.fit()} />
            </List>
            <ListItem length=STAGE_HEIGHT>
                <PanZoom camera>
                    <CanvasBoard camera />
                </PanZoom>
            </ListItem>
            <Text style=TextStyle::CAPTION>
                "Scroll to pan, Shift+scroll sideways, Ctrl+scroll or pinch to zoom, and drag with \
                 the middle button or with Space held. Tab to it for arrows, + and -."
            </Text>
        </List>
    }
}

#[sample]
#[component]
fn CanvasBoard(camera: Camera) -> NodeId {
    let [first, second, third, fourth] = STAGE_CARDS;
    view! {
        <Frame focus={camera.focused()} radius=Radius::Control>
            <Canvas view={camera.view()}>
                <StageCard card=first />
                <StageCard card=second />
                <StageCard card=third />
                <StageCard card=fourth />
            </Canvas>
        </Frame>
    }
}

#[sample]
#[component]
fn StageCard(card: (f32, f32, f32, f32, &'static str)) -> CanvasItem {
    let (x, y, width, height, label) = card;
    view! {
        <CanvasItem x y width height scales=true>
            <Frame
                fill=ColorRole::Control
                border={Border::new(ColorRole::Border).width(Stroke::Hairline)}
                radius=Radius::Card
                padding=STAGE_PADDING
            >
                <Text size=TextSize::Custom(STAGE_LABEL_SIZE)>{label.to_string()}</Text>
            </Frame>
        </CanvasItem>
    }
}

#[component]
pub(crate) fn ThemesPage() -> NodeId {
    let windowed = use_context::<DemoWindow>().is_some();
    view! {
        <ScrollPage>
            <Sample
                title="Themes"
                code={vec![ThemedSamples::SOURCE, ThemeSample::SOURCE, LabelledSwitch::SOURCE]}
            >
                <ThemedSamples />
            </Sample>
            <Sample title="Materials" code={vec![MaterialSample::SOURCE, MaterialPane::SOURCE]}>
                <MaterialSample />
            </Sample>
            {windowed.then(|| view! {
                <Sample title="Window" code={vec![WindowSample::SOURCE]}>
                    <WindowSample />
                </Sample>
            })}
        </ScrollPage>
    }
}

#[sample]
#[component]
fn MaterialSample() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text color=TextColor::Muted>
                "A pane of a window's frame is made of a material: glass where the window's host \
                 draws glass under it, and a plain fill elsewhere, as here."
            </Text>
            <Pane material=Material::Seam radius=Radius::Control border={Border::DEFAULT}>
                <List direction=Direction::Horizontal spacing={Space::Custom(1.0)}>
                    <ForEach value={Material::ALL.to_vec()}>|material: Material|
                        <ListItem grow=1.0>
                            <MaterialPane material />
                        </ListItem>
                    </ForEach>
                </List>
            </Pane>
        </List>
    }
}

#[sample]
#[component]
fn MaterialPane(material: Material) -> NodeId {
    view! {
        <Pane material padding=ROW_SPACING>
            <Text>{material.name().to_owned()}</Text>
        </Pane>
    }
}

#[sample]
#[component]
fn ThemedSamples() -> NodeId {
    view! {
        <List spacing=SECTION_SPACING>
            <Text color=TextColor::Muted>
                "Theme, in the toolbar, changes the theme of the whole document. \
                 A theme provider restyles only what it holds, as the samples below show."
            </Text>
            <Stack spacing=COLUMN_SPACING narrow={narrower_than(COLUMNS_BREAKPOINT)}>
                <ListItem grow=0.5>
                    <ThemeProvider theme=Theme::DARK>
                        <ThemeSample name="Dark" />
                    </ThemeProvider>
                </ListItem>
                <ListItem grow=0.5>
                    <ThemeProvider theme=Theme::OLED>
                        <ThemeSample name="OLED dark" />
                    </ThemeProvider>
                </ListItem>
            </Stack>
            <Stack spacing=COLUMN_SPACING narrow={narrower_than(COLUMNS_BREAKPOINT)}>
                <ListItem grow=0.5>
                    <ThemeProvider theme=Theme::LIGHT>
                        <ThemeSample name="Light" />
                    </ThemeProvider>
                </ListItem>
                <ListItem grow=0.5>
                    <ThemeProvider theme=Theme::EPAPER>
                        <ThemeSample name="E-paper" />
                    </ThemeProvider>
                </ListItem>
            </Stack>
        </List>
    }
}

#[sample]
#[component]
fn WindowSample() -> NodeId {
    let window = use_context::<DemoWindow>().expect("the demo provides its window");
    view! {
        <List spacing=SECTION_SPACING>
            <Text color=TextColor::Muted>
                "The Root at the top of the document sets the window's title and the \
                 colour it is cleared to, which shows wherever nothing paints over it."
            </Text>
            <TextInput @test_id="demo.window.title" value={window.title} label="Window title" />
            <RadioGroup
                options={view! {
                    <ChoiceItem value=ColorRole::Background label="Background" />
                    <ChoiceItem value=ColorRole::Surface label="Surface" />
                }}
                selected={Binding::new(
                    Prop::dynamic(move || Some(window.clear_color.get())),
                    move |role: Option<ColorRole>| {
                        if let Some(role) = role {
                            window.clear_color.set(role);
                        }
                    },
                )}
            />
        </List>
    }
}

#[sample]
#[component]
fn ThemeSample(name: &'static str) -> NodeId {
    view! {
        <Frame fill=ColorRole::Background radius=Radius::Card padding=ROW_SPACING>
            <Card>
                <List spacing=SECTION_SPACING>
                    <Text style=TextStyle::HEADING>{name}</Text>
                    <Text style=TextStyle::CAPTION>
                        "Every styled component reads its colors from the theme."
                    </Text>
                    <Checkbox label="A checkbox" checked=true />
                    <LabelledSwitch label="A switch" on=true />
                    <Slider value=0.6 label="A slider" />
                    <Progress value={Some(0.6)} />
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=Space::Md
                        wrap=true
                    >
                        <Button label="Primary" role=ButtonRole::Primary />
                        <Button label="Secondary" />
                    </List>
                </List>
            </Card>
        </Frame>
    }
}

const REORDER_TABS: [&str; 5] = ["Inbox", "A longer tab", "Notes", "Q3", "Drafts"];
const REORDER_TASKS: [&str; 5] = [
    "Write the release notes",
    "Review the layout change",
    "Answer the support thread",
    "Plan the next sprint",
    "Tidy the issue tracker",
];
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct ReorderTab(usize);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct ReorderTask(usize);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct ReorderCard(usize);

const REORDER_COLUMN_WIDTH: Size = Size::Custom(200.0);
const REORDER_LIST_WIDTH: Size = Size::Custom(320.0);
const REORDER_COLUMN_HEIGHT: Size = Size::Custom(180.0);

#[component]
pub(crate) fn ReorderingPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample title="A strip of tabs" code={vec![ReorderTabs::SOURCE, ReorderChip::SOURCE]}>
                <ReorderTabs />
            </Sample>
            <Sample title="A list" code={vec![ReorderTasks::SOURCE, ReorderChip::SOURCE]}>
                <ReorderTasks />
            </Sample>
            <Sample
                title="Two lists to drag between"
                code={vec![ReorderColumns::SOURCE, ReorderColumn::SOURCE, ReorderChip::SOURCE]}
            >
                <ReorderColumns />
            </Sample>
            <Sample
                title="Rows that only part"
                code={vec![PartingTasks::SOURCE, ReorderChip::SOURCE]}
            >
                <PartingTasks />
            </Sample>
        </ScrollPage>
    }
}

fn reordered<K: Clone + PartialEq>(keys: &mut Vec<K>, moved: K, after: Option<K>) {
    keys.retain(|key| *key != moved);
    let at = after
        .and_then(|after| keys.iter().position(|key| *key == after))
        .map_or(0, |at| at + 1);
    keys.insert(at, moved);
}

#[sample]
#[component]
fn ReorderTabs() -> NodeId {
    let tabs = create_signal((0..REORDER_TABS.len()).map(ReorderTab).collect::<Vec<_>>());
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "Drag a tab along the strip, or focus one and press Ctrl+Shift with an arrow key."
            </Text>
            <Reorder
                value={tabs}
                direction=Direction::Horizontal
                payload={Func::new(|tab: ReorderTab| Some(tab))}
                text={|tab: ReorderTab| REORDER_TABS[tab.0].to_owned()}
                preview={|tab: ReorderTab| view! {
                    <ReorderChip label={REORDER_TABS[tab.0].to_owned()} />
                }}
                on_move={move |moved: ReorderMove<ReorderTab, ReorderTab>| {
                    tabs.update(|tabs| reordered(tabs, moved.payload, moved.after))
                }}
            >|reorder: ReorderHandle<ReorderTab, ReorderTab>|
                <List direction=Direction::Horizontal spacing=Space::Xs>
                    <ForEach value={reorder.order} handle={reorder.rows}>|tab: ReorderTab|
                        <ReorderEntry reorder item=tab>|_: ReorderEntryHandle|
                            <Interactive
                                @test_id={format!("demo.reorder.tab.{}", tab.0)}
                                focusable=true
                            >
                                <ReorderChip label={REORDER_TABS[tab.0].to_owned()} />
                            </Interactive>
                        </ReorderEntry>
                    </ForEach>
                </List>
            </Reorder>
        </List>
    }
}

#[sample]
#[component]
fn ReorderTasks() -> NodeId {
    let tasks = create_signal(
        (0..REORDER_TASKS.len())
            .map(ReorderTask)
            .collect::<Vec<_>>(),
    );
    view! {
        <Frame width=REORDER_LIST_WIDTH>
            <Reorder
                value={tasks}
                payload={Func::new(|task: ReorderTask| Some(task))}
                text={|task: ReorderTask| REORDER_TASKS[task.0].to_owned()}
                preview={|task: ReorderTask| view! {
                    <ReorderChip label={REORDER_TASKS[task.0].to_owned()} />
                }}
                on_move={move |moved: ReorderMove<ReorderTask, ReorderTask>| {
                    tasks.update(|tasks| reordered(tasks, moved.payload, moved.after))
                }}
            >|reorder: ReorderHandle<ReorderTask, ReorderTask>|
                <List spacing=Space::Xs>
                    <ForEach value={reorder.order} handle={reorder.rows}>|task: ReorderTask|
                        <ReorderEntry reorder item=task>|_: ReorderEntryHandle|
                            <Interactive
                                @test_id={format!("demo.reorder.task.{}", task.0)}
                                focusable=true
                            >
                                <ReorderChip label={REORDER_TASKS[task.0].to_owned()} />
                            </Interactive>
                        </ReorderEntry>
                    </ForEach>
                </List>
            </Reorder>
        </Frame>
    }
}

#[sample]
#[component]
fn ReorderColumns() -> NodeId {
    let columns = create_signal(vec![
        vec![ReorderCard(0), ReorderCard(1), ReorderCard(2)],
        vec![ReorderCard(3), ReorderCard(4)],
    ]);
    view! {
        <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
            <ReorderColumn column=0 columns />
            <ReorderColumn column=1 columns />
        </List>
    }
}

#[sample]
#[component]
fn ReorderColumn(column: usize, columns: Signal<Vec<Vec<ReorderCard>>>) -> NodeId {
    let keys = create_memo(move || columns.with(|columns| columns[column].clone()));
    view! {
        <Frame
            width=REORDER_COLUMN_WIDTH
            height=REORDER_COLUMN_HEIGHT
            border={Border::DEFAULT}
            radius=Radius::Card
            padding=Space::Sm
        >
            <Reorder
                value={keys}
                payload={Func::new(|card: ReorderCard| Some(card))}
                accepts={Func::new(|_: ReorderCard| true)}
                text={|card: ReorderCard| REORDER_TASKS[card.0].to_owned()}
                preview={|card: ReorderCard| view! {
                    <ReorderChip label={REORDER_TASKS[card.0].to_owned()} />
                }}
                on_move={move |moved: ReorderMove<ReorderCard, ReorderCard>| columns.update(|columns| {
                    for list in columns.iter_mut() {
                        list.retain(|card| *card != moved.payload);
                    }
                    reordered(&mut columns[column], moved.payload, moved.after);
                })}
            >|reorder: ReorderHandle<ReorderCard, ReorderCard>|
                <List spacing=Space::Xs>
                    <ForEach value={reorder.order} handle={reorder.rows}>|card: ReorderCard|
                        <ReorderEntry reorder item=card>|_: ReorderEntryHandle|
                            <Frame @test_id={format!("demo.reorder.card.{}", card.0)}>
                                <ReorderChip label={REORDER_TASKS[card.0].to_owned()} />
                            </Frame>
                        </ReorderEntry>
                    </ForEach>
                </List>
            </Reorder>
        </Frame>
    }
}

#[sample]
#[component]
fn PartingTasks() -> NodeId {
    let tasks = create_memo(|| {
        (0..REORDER_TASKS.len())
            .map(ReorderTask)
            .collect::<Vec<_>>()
    });
    beui::unstyled::provide_settle(Movement::Settle.spring());
    let parting = Parting::new(tasks, None, Prop::Static(Direction::Vertical));
    // The row the gap opens before: one past the last opens it at the end.
    let before = create_signal(None::<usize>);
    let move_gap = move || {
        let next = before
            .get_untracked()
            .map_or(0, |at| (at + 1) % (REORDER_TASKS.len() + 1));
        before.set(Some(next));
        // As wide as a row, with the spacing between rows.
        let row = parting.resting(&ReorderTask(0)).unwrap_or(Rect::ZERO);
        parting.part(Some(PartingGap {
            before: tasks.with_untracked(|tasks| tasks.get(next).copied()),
            size: parting.gap_for(row),
        }));
    };
    let close = move || {
        before.set(None);
        parting.part(None);
    };
    view! {
        <List spacing=SECTION_SPACING>
            <Text style=TextStyle::CAPTION>
                "A collection parts its entries like this for a drag the host carries: the gap moves on a spring and nothing is carried."
            </Text>
            <List direction=Direction::Horizontal wrap=true spacing=ROW_SPACING>
                <Button @test_id="demo.parting.move" label="Move the gap" on_click={move_gap} />
                <Button @test_id="demo.parting.close" label="Close it" on_click={close} />
            </List>
            <Frame width=REORDER_LIST_WIDTH>
                <List spacing=Space::Xs>
                    <ForEach value={tasks} handle={parting.rows}>|task: ReorderTask|
                        <PartingEntry parting item=task>
                            <Frame @test_id={format!("demo.parting.task.{}", task.0)}>
                                <ReorderChip label={REORDER_TASKS[task.0].to_owned()} />
                            </Frame>
                        </PartingEntry>
                    </ForEach>
                </List>
            </Frame>
        </List>
    }
}

#[sample]
#[component]
fn ReorderChip(label: String) -> NodeId {
    view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            radius=Radius::Control
            padding={Padding::symmetric(Space::Md, Space::Sm)}
        >
            <Text>{label}</Text>
        </Frame>
    }
}

#[sample]
#[component]
pub(crate) fn NestedDocksPage() -> NodeId {
    let layout = DockingLayout::<u64>::new();
    view! {
        <Docking layout>
            <DockSplit id="nested" size={SplitSize::Fraction(0.3)}>
                <DockPane id="outline" locked=true>
                    <DockTab id=1u64 title="Outline" icon=beui::icons::ICON_LIST_TREE>
                        <NestedNote
                            text="This page is a Docking of its own. Inside a tab of the demo's dock it joins that dock: its tabs are a locked group in place of the page's tab, and the demo's dock draws their bars."
                        />
                    </DockTab>
                </DockPane>
                <DockPane id="views">
                    <DockTab id=2u64 title="Preview" icon=beui::icons::ICON_EYE>
                        <NestedNote
                            text="Right-click this pane's grip and untick Locked to drag these tabs anywhere in the demo's dock. Tick it again to hold the tabs that are back in the group."
                        />
                    </DockTab>
                    <DockTab id=3u64 title="Notes" icon=beui::icons::ICON_STICKY_NOTE>
                        <NestedNote
                            text="The Outline pane is a locked area: its tab stays in it and the group's other tabs stay out, until the area or their group is unlocked from a grip."
                        />
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}

#[component]
fn NestedNote(text: &'static str) -> NodeId {
    view! {
        <Scroll>
            <Frame padding=PAGE_PADDING>
                <Text color=TextColor::Muted>{text}</Text>
            </Frame>
        </Scroll>
    }
}

const BARS_SIDE_WIDTH: f32 = 280.0;

const BLEND_MODES: [&str; 6] = [
    "Normal", "Multiply", "Screen", "Overlay", "Darken", "Lighten",
];

/// The side pane's tab: a select as wide as the narrow pane.
#[sample]
#[component]
fn LayersSide() -> NodeId {
    let blend = create_signal(Some(BLEND_MODES[0]));
    view! {
        <Frame @test_id="bars.note" width=Length::FILL height=Length::FILL>
            <Scroll>
                <Frame padding=PAGE_PADDING>
                    <List spacing=SECTION_SPACING>
                        <Select
                            options={view! {
                                <ForEach value={BLEND_MODES.to_vec()}>|label: &'static str|
                                    <ChoiceItem value=label label />
                                </ForEach>
                            }}
                            selected={blend}
                            label="Blend mode"
                            width=Length::FILL
                            @test_id="bars.blend"
                        />
                        <Text color=TextColor::Muted>
                            "The three status bars belong to this page's dock rather than to a tab, so they show whichever tab is shown. They share one band, at its start, its centre and its end. That band takes the whole length of the dock, out of every pane, whether the dock stands alone or is joined into another, as here. The blend mode's list is as wide as its select and keeps within this pane."
                        </Text>
                    </List>
                </Frame>
            </Scroll>
        </Frame>
    }
}

#[component]
pub(crate) fn DockBarsPage() -> NodeId {
    let menu = menu_scope();
    view! {
        <Docking>
            <DockSplit id="bars" size={SplitSize::Second(BARS_SIDE_WIDTH)}>
                <DockPane id="stage" stage=true>
                    <DockTab id=1u64>
                        <BarsStage menu />
                    </DockTab>
                </DockPane>
                <DockPane id="side">
                    <DockTab id=4u64 title="Layers" icon=beui::icons::ICON_LAYERS bare=true>
                        <LayersSide />
                    </DockTab>
                </DockPane>
            </DockSplit>
            <DockBar
                id=5u64
                title="Status"
                placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Start)}
            >
                <DemoToolBar name="status" tools={STATUS_TOOLS.to_vec()} />
            </DockBar>
            <DockBar
                id=6u64
                title="Pages"
                placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Center)}
            >
                <DemoToolBar name="pages" tools={PAGE_TOOLS.to_vec()} />
            </DockBar>
            <DockBar
                id=7u64
                title="Zoom"
                placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::End)}
            >
                <DemoToolBar name="zoom" tools={ZOOM_TOOLS.to_vec()} />
            </DockBar>
            <DockBar
                id=8u64
                title="History"
                placement={DockBarPlacement::Over(DockEdge::Right, DockAlign::Center)}
            >
                <DemoToolBar name="history" tools={HISTORY_TOOLS.to_vec()} />
            </DockBar>
            <DockBar
                id=2u64
                title="Tools"
                parent=1u64
                placement={DockBarPlacement::Over(DockEdge::Left, DockAlign::Center)}
            >
                <DemoToolBar name="tools" tools={DRAWING_TOOLS.to_vec()} />
            </DockBar>
            <DockBar
                id=3u64
                title="Style"
                parent=1u64
                placement={DockBarPlacement::Over(DockEdge::Left, DockAlign::Center)}
            >
                <DemoToolBar name="style" tools={STYLE_TOOLS.to_vec()} />
            </DockBar>
        </Docking>
    }
}

/// The folders of the page: the one each is in, and its name. The first is the one it starts with.
const PAGE_FOLDERS: [(Option<u64>, &str); 6] = [
    (None, "Home"),
    (Some(0), "Plans"),
    (Some(0), "Photos"),
    (Some(1), "June"),
    (Some(2), "Lisbon"),
    (Some(3), "Trip"),
];
/// The folder the letter speaks of, the letter's own tab, and that of what is open beside the folders.
const LINKED: u64 = 3;
const LETTER: u64 = 100;
const BUDGET: u64 = 101;

fn folder_name(folder: u64) -> &'static str {
    PAGE_FOLDERS[folder as usize].1
}

/// Folders that open over one another in their tab.
#[component]
pub(crate) fn DockPagesPage() -> NodeId {
    let layout = DockingLayout::<u64>::new();
    // Each folder gone into, with the page it opened over.
    let open = create_signal(Vec::<(u64, u64)>::new());
    let go = Callback::new(move |folder: u64| {
        let there =
            folder == 0 || open.with_untracked(|open| open.iter().any(|(id, _)| *id == folder));
        if !there {
            let shown = open.with_untracked(|open| open.last().map_or(0, |(id, _)| *id));
            open.update(|open| open.push((folder, shown)));
        }
        layout.show(&folder);
    });
    view! {
        <Docking layout focus=0u64>
            <DockSplit id="pages" size={SplitSize::Fraction(0.7)}>
                <DockPane id="folders">
                    <DockTab id=0u64 title="Home" icon=beui::icons::ICON_FOLDER>
                        <FolderPage folder=0 go />
                    </DockTab>
                    <ForEach value={open}>|(folder, beneath): (u64, u64)|
                        <DockTab
                            id=folder
                            title={folder_name(folder)}
                            icon=beui::icons::ICON_FOLDER
                            opens_in={DockOpensIn::Over(DockId::of(&beneath))}
                            on_close={move || open.update(|open| open.retain(|(id, _)| *id != folder))}
                        >
                            <FolderPage folder go />
                        </DockTab>
                    </ForEach>
                    <DockTab id=BUDGET title="Budget" icon=beui::icons::ICON_STICKY_NOTE>
                        <Frame padding=PAGE_PADDING>
                            <Text color=TextColor::Muted>
                                "The folders beside this lie in a tab of their own, whose Back closes the one on top."
                            </Text>
                        </Frame>
                    </DockTab>
                </DockPane>
                <DockPane id="letters">
                    <DockTab id=LETTER title="Letter" icon=beui::icons::ICON_STICKY_NOTE>
                        <Frame padding=PAGE_PADDING>
                            <List spacing=SECTION_SPACING>
                                <Text color=TextColor::Muted>
                                    "What a letter links to opens over the folder shown. Back returns to that folder."
                                </Text>
                                <Button
                                    @test_id="pages.link"
                                    label={folder_name(LINKED)}
                                    glyph=beui::icons::ICON_FOLDER
                                    on_click={move || go.call(LINKED)}
                                />
                            </List>
                        </Frame>
                    </DockTab>
                </DockPane>
            </DockSplit>
        </Docking>
    }
}

/// What is in `folder`: a row for each, which goes into it.
#[component]
fn FolderPage(folder: u64, go: Callback<u64>) -> NodeId {
    let within = move |(at, (within, _)): (usize, &(Option<u64>, &str))| {
        (*within == Some(folder)).then_some(at as u64)
    };
    let held: Vec<u64> = PAGE_FOLDERS.iter().enumerate().filter_map(within).collect();
    let empty = held.is_empty();
    view! {
        <Scroll>
            <Frame padding=PAGE_PADDING>
                <List spacing=Space::None>
                    <ForEach value={held}>|held: u64|
                        <ActionRow
                            @test_id={format!("pages.folder.{held}")}
                            label={folder_name(held)}
                            glyph={Some(beui::icons::ICON_FOLDER)}
                            on_click={move || go.call(held)}
                        />
                    </ForEach>
                    {empty.then(|| view! {
                        <Text color=TextColor::Muted>"Nothing is in here."</Text>
                    })}
                </List>
            </Frame>
        </Scroll>
    }
}

#[component]
fn BarsStage(menu: Memo<Vec<MenuNode>>) -> NodeId {
    view! {
        <Frame @test_id="bars.stage" fill=ColorRole::Background>
            <Scroll>
                <Frame padding=PAGE_PADDING align=Align::Center>
                    <List spacing=SECTION_SPACING>
                        <Text color=TextColor::Muted>
                            "This page is a Docking of its own with a bare stage with two tool bars, a side \
                     pane, three status bars of the whole dock and a history bar floating over the \
                     whole dock's right edge. A bar follows its grip as it is dragged: near an edge \
                     the band along it opens, and the bars there move aside for it; let go there it \
                     springs into place; thrown, it floats over the edge it was thrown towards. Drag a bar to float \
                     it over an edge of the stage, to dock it along an edge beside the stage, or \
                     away from the stage to pop it out into a window. Bars \
                     floating over one edge stack, bars docked along one edge share its band side \
                     by side, and a bar dropped between or beside them takes that place. The \
                     grip's menu moves it without dragging, or hides it: a hidden bar takes no \
                     room until the menu below, which an app has as its own, shows it again. \
                     It turns Layers off too. Bars floating over the whole \
                     dock and popped-out bars stay above its floating windows."
                        </Text>
                        <Button
                            @test_id="bars.menu"
                            label="Menu"
                            menu={view! {
                                <MenuNodes nodes={menu} test_prefix="bars.menu" />
                            }}
                        />
                    </List>
                </Frame>
            </Scroll>
        </Frame>
    }
}

const DRAWING_TOOLS: [(&str, Glyph); 6] = [
    ("Select", beui::icons::ICON_MOUSE_POINTER_2),
    ("Hand", beui::icons::ICON_HAND),
    ("Pencil", beui::icons::ICON_PENCIL),
    ("Shape", ICON_SQUARE),
    ("Text", beui::icons::ICON_TYPE),
    ("Eraser", beui::icons::ICON_ERASER),
];

const STATUS_TOOLS: [(&str, Glyph); 1] = [("Grid", beui::icons::ICON_LAYOUT_GRID)];

const PAGE_TOOLS: [(&str, Glyph); 2] = [
    ("Previous page", beui::icons::ICON_CHEVRON_LEFT),
    ("Next page", beui::icons::ICON_CHEVRON_RIGHT),
];

const ZOOM_TOOLS: [(&str, Glyph); 2] = [
    ("Zoom out", beui::icons::ICON_ZOOM_OUT),
    ("Zoom in", beui::icons::ICON_ZOOM_IN),
];

const HISTORY_TOOLS: [(&str, Glyph); 2] = [
    ("Undo", beui::icons::ICON_UNDO_2),
    ("Redo", beui::icons::ICON_REDO_2),
];

const STYLE_TOOLS: [(&str, Glyph); 3] = [
    ("Fill", beui::icons::ICON_PAINT_BUCKET),
    ("Colour", beui::icons::ICON_PALETTE),
    ("Layers", beui::icons::ICON_LAYERS),
];

#[component]
fn DemoToolBar(name: &'static str, tools: Vec<(&'static str, Glyph)>) -> NodeId {
    let grip = match name {
        "tools" => "bars.grip".to_owned(),
        name => format!("bars.{name}.grip"),
    };
    view! {
        <DockBarSurface label="Tools" @test_id={format!("bars.{name}")}>||
            <Frame @test_id={grip}>
                <DockBarGrip />
            </Frame>
            <ForEach value={tools}>|(label, glyph): (&'static str, Glyph)|
                <Button
                    @test_id={format!("bars.tool.{}", label.to_lowercase())}
                    label
                    glyph={Some(glyph)}
                    icon_only=true
                />
            </ForEach>
        </DockBarSurface>
    }
}

const DESK_WINDOWS: [(u64, &str, &str, beui::Pos2); 3] = [
    (1, "Notes", "notes", beui::pos2(24.0, 24.0)),
    (2, "More notes", "notes", beui::pos2(64.0, 260.0)),
    (3, "Sketch", "sketch", beui::pos2(380.0, 60.0)),
];

const DESK_WINDOW_SIZE: beui::Vec2 = beui::Vec2::new(300.0, 200.0);

#[sample]
#[component]
pub(crate) fn WindowManagerPage() -> NodeId {
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    create_effect(move || {
        let area = host.area();
        let middle = (area.min.x + area.width() / 2.0).round();
        let half = |display: u32, name: &str, from: f32, to: f32| DockDisplay {
            display,
            name: name.to_owned(),
            screen: Rect::from_min_max(beui::pos2(from, area.min.y), beui::pos2(to, area.max.y)),
        };
        let halves = vec![
            half(0, "left", area.min.x, middle),
            half(1, "right", middle, area.max.x),
        ];
        untrack(|| host.set_displays(halves));
    });
    let actions = host.window_actions(create_memo(|| false));
    let nodes: Vec<MenuNode> = [
        actions.close,
        actions.hide,
        actions.snap_left,
        actions.snap_right,
        actions.maximize,
        actions.restore,
        actions.fullscreen,
        actions.show_desktop,
        actions.next_area,
        actions.previous_area,
        actions.next_of_group,
        actions.switch_next,
        actions.switch_previous,
    ]
    .into_iter()
    .map(|action| MenuNode::action(&action.detached()))
    .collect();
    let closed = create_signal(Vec::<u64>::new());
    let open = create_memo(move || {
        DESK_WINDOWS
            .iter()
            .map(|window| window.0)
            .filter(|window| !closed.with(|closed| closed.contains(window)))
            .collect::<Vec<u64>>()
    });
    view! {
        <List spacing=Space::None>
            <Frame padding=PAGE_PADDING>
                <List spacing=SECTION_SPACING>
                    <Button
                        @test_id="wm.menu"
                        label="Window"
                        glyph={Some(ICON_APP_WINDOW)}
                        menu={view! {
                            <MenuNodes nodes test_prefix="wm.menu" />
                        }}
                    />
                    <Text color=TextColor::Muted>
                        "Below is a Docking with a DockHost of its own, so it joins no dock around it, split into \
                         two areas side by side the way a desktop's dock spans two displays. The \
                         Window menu holds the dock's window actions, which act on the focused \
                         window: close it, hide it, snap it to half of its area, fill its area, \
                         move it to the other area keeping its place, or switch to the next \
                         window of its group (the two notes). Show desktop hides every window and \
                         brings them back. A tab dropped in the middle of the desk fills it beneath the \
                         windows, and one dropped at its edge splits it; emptied, the desk shows no \
                         bar. A shell binds its own keys to the same actions."
                    </Text>
                </List>
            </Frame>
            <ListItem grow=1.0>
                <DockHost layout=host>
                    <Docking layout>
                        <DockPane
                            id="desk"
                            hide_empty_bar=true
                            empty={move || view! {
                                <Frame @test_id="wm.desk" />
                            }}
                        ></DockPane>
                        <ForEach value={open}>|id: u64| {
                            let (_, title, group, at) = DESK_WINDOWS[id as usize - 1];
                            view! {
                                <DockWindow
                                    id={format!("wm.window.{id}")}
                                    opens={DockWindowOpening::At(Rect::from_min_size(at, DESK_WINDOW_SIZE))}
                                >
                                    <DockPane id={format!("wm.pane.{id}")}>
                                        <DockTab
                                            id
                                            title
                                            icon=ICON_APP_WINDOW
                                            group={Some(group.to_owned())}
                                            may_hide=true
                                            on_close={move || closed.update(|closed| closed.push(id))}
                                        >
                                            <Frame
                                                @test_id={format!("wm.window.{id}")}
                                                padding=PAGE_PADDING
                                            >
                                                <Text>
                                                    {format!("{title}, of the {group} group")}
                                                </Text>
                                            </Frame>
                                        </DockTab>
                                    </DockPane>
                                </DockWindow>
                            }
                        }</ForEach>
                    </Docking>
                </DockHost>
            </ListItem>
        </List>
    }
}
