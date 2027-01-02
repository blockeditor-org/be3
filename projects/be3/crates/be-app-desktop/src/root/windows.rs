use be_sdk_beui::HostWindowId;
use be_sdk_beui::LiveExt;
use be_sdk_beui::beui::dock::{DockWindowPlace, TabId};
use be_sdk_beui::beui::icons::{
    ICON_APP_WINDOW, ICON_ARCHIVE_RESTORE, ICON_CIRCLE_MINUS, ICON_EXTERNAL_LINK, ICON_EYE,
    ICON_EYE_OFF, ICON_MONITOR, ICON_OCTAGON_X, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Direction, Extent, NodeId, Rect};
use be_sdk_beui::desktop::Desktop;
use be_sdk_shell::{END_PROGRAM, Workspace};

use super::picker::PickButton;

const CHIP_SPACING: Space = Space::Xs;
/// The row asks for this much per chip, so a band gives it room as if every title were long; the
/// row then measures the room it got, never its content, so switching to icon-only chips
/// (below `CHIP_LEAST` each) does not shrink what it asks for.
const CHIP_WIDTH: Size = Size::Menu;
const CHIP_LEAST: Size = Size::Custom(2.0 * Size::Xl2.px());
const BELL_FLASH: std::time::Duration = std::time::Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ChipKey {
    Window(TabId, HostWindowId),
    Placeholder(TabId),
    Block(TabId),
}

impl ChipKey {
    fn test_id(self) -> String {
        match self {
            ChipKey::Window(_, id) => format!("desktop.windows.{}", id.0),
            ChipKey::Placeholder(tab) => format!("desktop.windows.placeholder.{}", tab.value()),
            ChipKey::Block(tab) => format!("desktop.windows.block.{}", tab.value()),
        }
    }

    fn tab(self) -> TabId {
        match self {
            ChipKey::Window(tab, _) | ChipKey::Placeholder(tab) | ChipKey::Block(tab) => tab,
        }
    }
}

fn program_chips(workspace: Workspace, tabs: &[TabId]) -> Vec<ChipKey> {
    let mut displays = Vec::new();
    let mut windows = Vec::new();
    let mut waiting = Vec::new();
    for tab in tabs {
        match workspace.program_window(*tab) {
            Some(window) if workspace.is_display(*tab) => {
                displays.push(ChipKey::Window(*tab, window));
            }
            Some(window) => windows.push(ChipKey::Window(*tab, window)),
            None => waiting.push(ChipKey::Placeholder(*tab)),
        }
    }
    displays.into_iter().chain(windows).chain(waiting).collect()
}

#[derive(Clone, Copy)]
pub(crate) struct DeskWindows {
    workspace: Workspace,
    all: Memo<Vec<ChipKey>>,
    displays: Memo<Vec<Rect>>,
}

impl DeskWindows {
    pub(crate) fn new(workspace: Workspace) -> Self {
        let programs = workspace.program_tabs();
        let tabs = workspace.block_tabs();
        let all = create_memo(move || {
            let programs = programs.get();
            program_chips(workspace, &programs)
                .into_iter()
                .chain(tabs.get().into_iter().map(ChipKey::Block))
                .collect()
        });
        let displays = create_memo(move || {
            let shown = Desktop::of(workspace.editor()).displays().get();
            let shown = shown.into_iter().flatten();
            shown.map(|display| display.rect).collect()
        });
        Self {
            workspace,
            all,
            displays,
        }
    }

    pub(crate) fn displays(&self) -> Vec<Rect> {
        self.displays.get()
    }

    fn chips(&self, display: Option<u32>) -> Memo<Vec<ChipKey>> {
        let windows = *self;
        create_memo(move || {
            let chips = windows.all.get();
            let Some(display) = display else {
                return chips;
            };
            chips
                .into_iter()
                .filter(|chip| windows.display_of(*chip) == display)
                .collect()
        })
    }

    /// The display the window is on, the first for one that is on none.
    fn display_of(&self, chip: ChipKey) -> u32 {
        self.place_of(self.tab(chip))
            .and_then(DockWindowPlace::display)
            .unwrap_or(0)
    }

    fn place_of(&self, tab: TabId) -> Option<DockWindowPlace> {
        self.workspace.layout().window_place(&tab)
    }

    /// The display the focused window is on.
    pub(crate) fn focused_display(&self) -> Option<u32> {
        self.place_of(self.workspace.layout().focused()?)?.display()
    }

    fn targets(&self, chip: ChipKey) -> Memo<Vec<u32>> {
        let windows = *self;
        create_memo(move || {
            let count = windows.displays.with(Vec::len) as u32;
            let place = windows.place_of(windows.tab(chip));
            let Some(own) = place.and_then(DockWindowPlace::display) else {
                return Vec::new();
            };
            (0..count).filter(|display| *display != own).collect()
        })
    }

    fn move_to(&self, chip: ChipKey, display: u32) {
        let tab = self.tab(chip);
        if let Some(place) = untrack(|| self.place_of(tab)) {
            let layout = self.workspace.layout();
            layout.place_window(&tab, place.on_display(display));
        }
    }

    fn tab(&self, chip: ChipKey) -> TabId {
        chip.tab()
    }

    fn shown(&self, chip: ChipKey) -> bool {
        match chip {
            ChipKey::Placeholder(_) => true,
            ChipKey::Window(tab, _) | ChipKey::Block(tab) => !self.workspace.is_hidden(tab),
        }
    }

    fn focused(&self, chip: ChipKey) -> bool {
        self.shown(chip) && self.workspace.layout().focused() == Some(self.tab(chip))
    }

    fn choose(&self, chip: ChipKey) {
        if let ChipKey::Placeholder(tab) = chip {
            self.workspace.layout().show(&tab);
            return;
        }
        match untrack(|| self.focused(chip)) {
            true => self.hide(chip),
            false => self.show(chip),
        }
    }

    fn show(&self, chip: ChipKey) {
        self.workspace.show(self.tab(chip));
    }

    fn hide(&self, chip: ChipKey) {
        if !matches!(chip, ChipKey::Placeholder(_)) {
            self.workspace.hide(self.tab(chip));
        }
    }

    fn close(&self, chip: ChipKey) {
        match chip {
            ChipKey::Placeholder(tab) => self.workspace.dismiss(tab),
            ChipKey::Window(tab, _) | ChipKey::Block(tab) => self.workspace.close(tab),
        }
    }
}

#[component]
pub(crate) fn WindowChips(
    windows: DeskWindows,
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    display: Option<u32>,
) -> NodeId {
    let chips = windows.chips(display);
    let vertical = create_memo(move || direction.get() == Direction::Vertical);
    let workspace = windows.workspace;
    let kept = workspace.placeholders();
    let launches = workspace.launchable();
    let restoring = display.is_none_or(|display| display == 0);
    let editor = workspace.editor();
    let picks = super::picker::picks(editor);
    let nothing = create_memo(move || match picks.get() {
        true => "Nothing shown".to_owned(),
        false => "No windows".to_owned(),
    });
    let waiting = create_memo(move || restoring && launches.get() && !kept.with(Vec::is_empty));
    let widest = CHIP_WIDTH.px();
    let least = CHIP_LEAST.px();
    let spacing = CHIP_SPACING.px();
    let count = create_memo(move || chips.with(Vec::len));
    let listed = create_memo(move || count.get() > 0);
    let empty = create_memo(move || !listed.get() && !waiting.get() && !vertical.get());
    let gaps = move || spacing * count.get().saturating_sub(1) as f32;
    let wanted = create_memo(move || match vertical.get() {
        true => Extent::INTRINSIC,
        false => Extent::at_most(widest * count.get() as f32 + gaps()),
    });
    let row = NodeRef::new();
    let room = create_signal(None::<f32>);
    let compact = create_memo(move || {
        let Some(room) = room.get() else {
            return false;
        };
        let count = count.get();
        count > 0 && (room - gaps()) / (count as f32) < least
    });
    let icons = create_memo(move || vertical.get() || compact.get());
    let chip_grow = create_memo(move || match icons.get() {
        true => 0.0,
        false => 1.0,
    });
    let chip_max = create_memo(move || match icons.get() {
        true => f32::INFINITY,
        false => widest,
    });
    let chips_row = view! {
        <List @node_ref=&row direction align=Align::Center spacing=CHIP_SPACING>
            <ForEach value={chips}>|chip: ChipKey|
                <ListItem grow=chip_grow max=chip_max>
                    <WindowChip windows chip icons count />
                </ListItem>
            </ForEach>
        </List>
    };
    let measured = measure(row.get());
    create_effect(move || {
        let width = measured.with(|measured| measured.map(|measured| measured.width()));
        room.set(width);
    });
    view! {
        <List direction align=Align::Center spacing=CHIP_SPACING @test_id={"desktop.windows"}>
            <Show value={waiting}>
                <RestoreChip workspace vertical />
            </Show>
            <Show value={listed}>
                <ListItem shrink=1.0>
                    <Scroll direction fit=true>
                        <ListItem shrink=1.0>
                            <Layers>
                                <Frame width={wanted} />
                                {chips_row}
                            </Layers>
                        </ListItem>
                    </Scroll>
                </ListItem>
            </Show>
            <Show value={empty}>
                <Frame
                    width={Length::Size(CHIP_WIDTH)}
                    align=Align::Center
                    @test_id={"desktop.windows.none"}
                >
                    <Text size=TextSize::Detail color=TextColor::Muted>{nothing}</Text>
                </Frame>
            </Show>
            <Show value={picks}>
                <PickButton editor />
            </Show>
        </List>
    }
}

#[component]
fn RestoreChip(workspace: Workspace, vertical: Memo<bool>) -> NodeId {
    let keys = workspace.placeholders();
    view! {
        <Button
            label={move || match (vertical.get(), keys.with(Vec::len)) {
                (false, count) => format!("Restore {count}"),
                (true, 1) => "Restore the window from last time".to_owned(),
                (true, count) => format!("Restore the {count} windows from last time"),
            }}
            glyph=ICON_ARCHIVE_RESTORE
            icon_only={vertical}
            role=ButtonRole::Primary
            @test_id={"desktop.windows.restore"}
            on_click={move || workspace.open_placeholders()}
        />
    }
}

fn bell_flash(rung: Memo<u64>) -> ReadSignal<bool> {
    let ringing = create_signal(false);
    let quiet = create_timer(move || {
        ringing.set(false);
        None
    });
    let heard = StoredCell::new(rung.get_untracked());
    create_effect(move || {
        let count = rung.get();
        if count > heard.get() {
            untrack(|| {
                ringing.set(true);
                quiet.start(BELL_FLASH);
            });
        }
        heard.set(count);
    });
    ringing.read_only()
}

#[component]
fn WindowChip(
    windows: DeskWindows,
    chip: ChipKey,
    icons: Memo<bool>,
    count: Memo<usize>,
) -> NodeId {
    let workspace = windows.workspace;
    let tab = chip.tab();
    let waiting = matches!(chip, ChipKey::Placeholder(_));
    let title = workspace.tab_title(tab);
    let display = match chip {
        ChipKey::Window(tab, _) => untrack(|| workspace.is_display(tab)),
        ChipKey::Placeholder(_) | ChipKey::Block(_) => false,
    };
    let tab_glyph = workspace.tab_glyph(tab);
    let image = workspace.tab_picture(tab);
    let shown = create_memo(move || windows.shown(chip));
    let focused = create_memo(move || windows.focused(chip));
    let openable = workspace.placeholder_openable(tab);
    let ringing = bell_flash(workspace.tab_rung(tab));
    let editor = workspace.editor();
    let picks = super::picker::picks(editor);
    let unresponsive = workspace.tab_unresponsive(tab);
    let status = create_memo(move || {
        match (waiting, shown.get()) {
            (true, _) if picks.get() => "Not shown",
            (true, _) => "Not running",
            (false, _) if unresponsive.get() => "Not responding",
            (false, false) => "Hidden",
            (false, true) => "",
        }
        .to_owned()
    });
    let face = NodeRef::new();
    create_effect(move || {
        if focused.get() {
            untrack(|| face.get().reveal());
        }
    });
    create_effect(move || {
        count.track();
        icons.track();
        if focused.get_untracked() {
            untrack(|| face.get().keep_in_view());
        }
    });
    let prefix = chip.test_id();
    let close_id = format!("{prefix}.close");
    let visibility_id = format!("{prefix}.visibility");
    let end_id = format!("{prefix}.end-program");
    let open_id = format!("{prefix}.open");
    let dismiss_id = format!("{prefix}.dismiss");
    let targets = windows.targets(chip);
    let display_prefix = prefix.clone();
    let unpick_id = format!("{prefix}.unpick");
    view! {
        <ContextMenu
            items={view! {
                {match waiting {
                    true => view! {
                        <>
                            <MenuItem
                                label="Open"
                                glyph=ICON_EXTERNAL_LINK
                                disabled={move || !openable.get()}
                                @test_id={open_id}
                                on_click={move || workspace.open_placeholder(tab)}
                            />
                            <MenuItem
                                label="Dismiss"
                                glyph=ICON_X
                                @test_id={dismiss_id}
                                on_click={move || windows.close(chip)}
                            />
                        </>
                    },
                    false => view! {
                        <>
                            <MenuItem
                                label={move || match shown.get() {
                                    true => "Hide".to_owned(),
                                    false => "Show".to_owned(),
                                }}
                                glyph={move || match shown.get() {
                                    true => Some(ICON_EYE_OFF),
                                    false => Some(ICON_EYE),
                                }}
                                @test_id={visibility_id}
                                on_click={move || match shown.get_untracked() {
                                    true => windows.hide(chip),
                                    false => windows.show(chip),
                                }}
                            />
                        </>
                    },
                }}
                <ForEach value={targets}>|target: u32|
                    <MenuItem
                        label={format!("Move to display {}", target + 1)}
                        glyph=ICON_MONITOR
                        @test_id={format!("{display_prefix}.display.{target}")}
                        on_click={move || windows.move_to(chip, target)}
                    />
                </ForEach>
                {match chip {
                    ChipKey::Window(_, window) => Some(view! {
                        <Show value={picks}>
                            <MenuItem
                                label="Stop showing"
                                glyph=ICON_CIRCLE_MINUS
                                @test_id={unpick_id.clone()}
                                on_click={move || super::picker::unpick(editor, window)}
                            />
                        </Show>
                    }),
                    ChipKey::Placeholder(_) | ChipKey::Block(_) => None,
                }}
                {(!(waiting || display)).then(|| view! {
                    <MenuItem
                        label="Close"
                        glyph=ICON_X
                        @test_id={close_id}
                        on_click={move || windows.close(chip)}
                    />
                })}
                <Show value={unresponsive}>
                    <MenuItem
                        label=END_PROGRAM
                        glyph=ICON_OCTAGON_X
                        danger=true
                        @test_id={end_id.clone()}
                        on_click={move || workspace.ask_to_end_program(tab)}
                    />
                </Show>
            }}
        >
            <Button
                label={title}
                glyph={move || tab_glyph.get().or(Some(ICON_APP_WINDOW))}
                icon_only={icons}
                toggled={focused}
                status
                role={move || match ringing.get() {
                    true => ButtonRole::Primary,
                    false => ButtonRole::Secondary,
                }}
                image
                placeholder={move || !ringing.get() && (waiting || !shown.get())}
                @node_ref=&face
                @test_id={prefix.clone()}
                on_click={move || windows.choose(chip)}
            />
        </ContextMenu>
    }
}
