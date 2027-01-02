use base_pages::{
    ControlFlowPage, FramesPage, InteractionPage, LayeringPage, ListsPage, PathsPage, TextNodesPage,
};
use beui::Align;
use beui::KeyAt;
use beui::Overflow;
use beui::datetime::{Date, DateTime, HourCycle, Time};
use beui::dock::Docking;
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockDialog, DockDocument, DockDocumentBody,
    DockDocumentTabs, DockDocuments, DockEdge, DockId, DockOpened, DockOpensIn, DockPane, DockSlot,
    DockSplit, DockTab, DockTabControl, DockWindow, DockWindowOpening, DockingLayout, SplitSize,
    TabId, dock_menu, use_dock_tab,
};
use beui::dock_host::styled::{DockDisplay, DockHost, DockHostLayout};
use beui::icons::Glyph;
use beui::icons::{
    ICON_APP_WINDOW, ICON_ARROW_UP_DOWN, ICON_BLOCKS, ICON_BOLD, ICON_BRING_TO_FRONT, ICON_BUG,
    ICON_CALENDAR_DAYS, ICON_CIRCLE_DOT, ICON_CLIPBOARD, ICON_CODE, ICON_COLUMNS_3, ICON_CONTRAST,
    ICON_COPY, ICON_DOWNLOAD, ICON_EXTERNAL_LINK, ICON_FOLDER_TREE, ICON_GRIP_VERTICAL,
    ICON_HEADING, ICON_LAYERS, ICON_LAYOUT_DASHBOARD, ICON_LAYOUT_GRID, ICON_LAYOUT_PANEL_LEFT,
    ICON_LINK, ICON_LIST, ICON_LOCK, ICON_LOG_IN, ICON_MAIL, ICON_MENU, ICON_MOUSE,
    ICON_MOUSE_POINTER_CLICK, ICON_MOVE_VERTICAL, ICON_NETWORK, ICON_PALETTE, ICON_PANEL_BOTTOM,
    ICON_PANELS_TOP_LEFT, ICON_PEN_TOOL, ICON_PENCIL, ICON_PLAY, ICON_POINTER, ICON_ROTATE_CCW,
    ICON_SEND, ICON_SHARE_2, ICON_SLIDERS_HORIZONTAL, ICON_SPLINE, ICON_SPLIT, ICON_SQUARE,
    ICON_STAR, ICON_TEXT_ALIGN_START, ICON_TOGGLE_RIGHT, ICON_TRASH, ICON_TYPE,
};
use beui::reactive::*;
use beui::styled::theme::NARROW_WIDTH;
use beui::styled::*;
use beui::unstyled::{DateTimeParts, SliderScale, narrower_than};
use beui::{
    Color32, Direction, FontId, Image, ImageFit, Key, Modifiers, NodeId, PreferenceLayer,
    PreferenceSource, Rect, ScrollGesture, TextAlign, unstyled,
};
use beui_text_editor_core::{
    EditorCommand, Highlighter, Language, MarkdownCommand, TextBuffer, TextLanguage,
};
use collaboration::CollaborationPage;
use rich_text::RichTextPage;
use sample::{Sample, ScrollPage};
use std::rc::Rc;
use std::sync::Arc;
use styled_pages::AttachedDialog;
use styled_pages::{
    ButtonsPage, CanvasPage, ChoicesPage, ColorsPage, DockBarsPage, DockPagesPage, DockingPage,
    EditorPage, InputsPage, LabelledSwitch, LayoutPage, MenusPage, NestedDocksPage, OverlaysPage,
    PickersPage, ReorderingPage, RowsPage, TextPage, ThemesPage, TreePage, WindowManagerPage,
};
use unstyled_pages::{
    DraggingPage, PopupsPage, PressingPage, ScrollingPage, SelectingPage, ValuesPage,
};
use windows_page::WindowsPage;

mod base_pages;
mod collaboration;
mod rich_text;
mod sample;
mod styled_pages;
mod unstyled_pages;
mod windows_page;

const CATALOG: TabId = TabId::new(1);
const DIALOG_TABS: u64 = 1 << 40;
const DIALOG_SIZE: beui::Vec2 = beui::Vec2::new(460.0, 120.0);
/// A dialog over another is narrower, and so taller: its buttons take a line each.
const NESTED_DIALOG_INSET: beui::Vec2 = beui::Vec2::new(56.0, -40.0);
const PAGE_SHARE: f32 = 0.76;
const SHELL_PADDING: Space = Space::Md;
const TOOLBAR_SPACING: Space = Space::Md;
const CATALOG_PADDING: Space = Space::Xs;
const CATALOG_GROUP_PADDING: Space = Space::Lg;
const PAGE_PADDING: Space = Space::Xl;
const PAGE_SPACING: Space = Space::Xl2;
const SECTION_SPACING: Space = Space::Lg;
const ROW_SPACING: Space = Space::Lg;
const CODE_PADDING: Space = Space::Lg;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Page {
    Docking,
    NestedDocks,
    DockBars,
    DockPages,
    WindowManager,
    Windows,
    Text,
    Buttons,
    Inputs,
    Choices,
    Pickers,
    Menus,
    Overlays,
    Rows,
    Reordering,
    Tree,
    Layout,
    Editor,
    RichText,
    Collaboration,
    Canvas,
    Themes,
    Pressing,
    Values,
    Selecting,
    Popups,
    Dragging,
    Scrolling,
    Frames,
    TextNodes,
    Lists,
    ControlFlow,
    Interaction,
    Layering,
    Colors,
    Paths,
}

const STYLED_PAGES: [Page; 23] = [
    Page::Docking,
    Page::NestedDocks,
    Page::DockBars,
    Page::DockPages,
    Page::WindowManager,
    Page::Windows,
    Page::Text,
    Page::Buttons,
    Page::Inputs,
    Page::Choices,
    Page::Pickers,
    Page::Colors,
    Page::Menus,
    Page::Overlays,
    Page::Rows,
    Page::Reordering,
    Page::Tree,
    Page::Layout,
    Page::Editor,
    Page::RichText,
    Page::Collaboration,
    Page::Canvas,
    Page::Themes,
];

const UNSTYLED_PAGES: [Page; 6] = [
    Page::Pressing,
    Page::Values,
    Page::Selecting,
    Page::Popups,
    Page::Dragging,
    Page::Scrolling,
];

const BASE_PAGES: [Page; 7] = [
    Page::Frames,
    Page::Paths,
    Page::TextNodes,
    Page::Lists,
    Page::ControlFlow,
    Page::Interaction,
    Page::Layering,
];

const PAGES: [Page; 36] = [
    Page::Docking,
    Page::NestedDocks,
    Page::DockBars,
    Page::DockPages,
    Page::WindowManager,
    Page::Windows,
    Page::Text,
    Page::Buttons,
    Page::Inputs,
    Page::Choices,
    Page::Pickers,
    Page::Colors,
    Page::Menus,
    Page::Overlays,
    Page::Rows,
    Page::Reordering,
    Page::Tree,
    Page::Layout,
    Page::Editor,
    Page::RichText,
    Page::Collaboration,
    Page::Canvas,
    Page::Themes,
    Page::Pressing,
    Page::Values,
    Page::Selecting,
    Page::Popups,
    Page::Dragging,
    Page::Scrolling,
    Page::Frames,
    Page::Paths,
    Page::TextNodes,
    Page::Lists,
    Page::ControlFlow,
    Page::Interaction,
    Page::Layering,
];

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Docking => "Docking",
            Page::NestedDocks => "Nested docks",
            Page::DockBars => "Dock bars",
            Page::DockPages => "Dock pages",
            Page::WindowManager => "Window manager",
            Page::Windows => "Windows",
            Page::Text => "Text",
            Page::Buttons => "Buttons",
            Page::Inputs => "Inputs",
            Page::Choices => "Choices",
            Page::Pickers => "Pickers",
            Page::Colors => "Colors",
            Page::Menus => "Menus",
            Page::Overlays => "Overlays",
            Page::Rows => "Rows",
            Page::Reordering => "Reordering",
            Page::Tree => "Tree",
            Page::Layout => "Layout",
            Page::Editor => "Editor",
            Page::RichText => "Rich text",
            Page::Collaboration => "Collaboration",
            Page::Canvas => "Canvas",
            Page::Themes => "Themes",
            Page::Pressing => "Pressing",
            Page::Values => "Values",
            Page::Selecting => "Selecting",
            Page::Popups => "Popups",
            Page::Dragging => "Dragging",
            Page::Scrolling => "Scrolling",
            Page::Frames => "Frames",
            Page::Paths => "Paths",
            Page::TextNodes => "Text nodes",
            Page::Lists => "Lists and grids",
            Page::ControlFlow => "Control flow",
            Page::Interaction => "Interaction",
            Page::Layering => "Layering",
        }
    }

    fn icon(self) -> Glyph {
        match self {
            Page::Docking => ICON_LAYOUT_PANEL_LEFT,
            Page::NestedDocks => ICON_PANELS_TOP_LEFT,
            Page::DockBars => ICON_PANEL_BOTTOM,
            Page::DockPages => ICON_FOLDER_TREE,
            Page::WindowManager => ICON_APP_WINDOW,
            Page::Windows => ICON_COPY,
            Page::Text => ICON_TYPE,
            Page::Buttons => ICON_MOUSE_POINTER_CLICK,
            Page::Inputs => ICON_TOGGLE_RIGHT,
            Page::Choices => ICON_CIRCLE_DOT,
            Page::Pickers => ICON_CALENDAR_DAYS,
            Page::Colors => ICON_PALETTE,
            Page::Menus => ICON_MENU,
            Page::Overlays => ICON_LAYERS,
            Page::Rows => ICON_LIST,
            Page::Reordering => ICON_MOVE_VERTICAL,
            Page::Tree => ICON_NETWORK,
            Page::Layout => ICON_LAYOUT_DASHBOARD,
            Page::Editor => ICON_TEXT_ALIGN_START,
            Page::RichText => ICON_BOLD,
            Page::Collaboration => ICON_SHARE_2,
            Page::Canvas => ICON_PEN_TOOL,
            Page::Themes => ICON_CONTRAST,
            Page::Pressing => ICON_POINTER,
            Page::Values => ICON_SLIDERS_HORIZONTAL,
            Page::Selecting => ICON_LOG_IN,
            Page::Popups => ICON_EXTERNAL_LINK,
            Page::Dragging => ICON_GRIP_VERTICAL,
            Page::Scrolling => ICON_ARROW_UP_DOWN,
            Page::Frames => ICON_SQUARE,
            Page::Paths => ICON_SPLINE,
            Page::TextNodes => ICON_HEADING,
            Page::Lists => ICON_COLUMNS_3,
            Page::ControlFlow => ICON_SPLIT,
            Page::Interaction => ICON_MOUSE,
            Page::Layering => ICON_BRING_TO_FRONT,
        }
    }

    fn summary(self) -> &'static str {
        match self {
            Page::Docking => "Tabs, splits, windows and groups",
            Page::NestedDocks => "A dock in a tab joins the dock around it",
            Page::DockBars => "A tool bar on any edge of its pane, or in a window",
            Page::DockPages => "Folders gone into and back from in one tab",
            Page::WindowManager => "Floating windows hidden, snapped and moved between displays",
            Page::Windows => "Windows of their own, opened, named and closed",
            Page::Text => "Text styles, sizes, colour roles, icons in text, links",
            Page::Buttons => "Buttons, icon buttons, tooltips",
            Page::Inputs => "Fields, switches, sliders, progress",
            Page::Choices => "Radio groups, selects, segments, tiles",
            Page::Pickers => "Dates and times",
            Page::Colors => "Color inputs, pickers, wheels and swatches",
            Page::Menus => "Context, menu and split buttons",
            Page::Overlays => "Popovers, dialogs, sheets",
            Page::Rows => "Virtual lists of thousands of rows",
            Page::Reordering => "Lists whose items are dragged into a new order",
            Page::Tree => "An expandable, keyboard-driven tree",
            Page::Layout => "Cards, disclosures, stacks, scrolls, pictures",
            Page::Editor => "A markdown text area",
            Page::RichText => "Formatted text, alone and shared live",
            Page::Collaboration => "Two editors over a simulated network",
            Page::Canvas => "A pannable, zoomable stage",
            Page::Themes => "The built-in themes",
            Page::Pressing => "Pressables, buttons, toggles and rows",
            Page::Values => "Sliders, text and number inputs, colors",
            Page::Selecting => "Choices, disclosures, trees, text menus",
            Page::Popups => "Popovers, tooltips, menus, sheets, dates",
            Page::Dragging => "Carries and drop sites",
            Page::Scrolling => "Scroll areas and scrollbars",
            Page::Frames => "Fills, outlines, padding, sizes",
            Page::Paths => "Curves, joins, caps, dashes",
            Page::TextNodes => "Styles, wrapping and spans",
            Page::Lists => "Direction, spacing, tracks",
            Page::ControlFlow => "Show, ForEach and Dynamic",
            Page::Interaction => "Hover, press, focus and keys",
            Page::Layering => "Layers and overlays",
        }
    }
}

#[derive(Clone, Copy)]
struct Today(Date);

#[derive(Clone, Copy)]
struct DemoWindow {
    title: Signal<String>,
    clear_color: Signal<ColorRole>,
}

impl DemoWindow {
    fn provide() -> Self {
        let window = Self {
            title: create_signal("beui demo".to_owned()),
            clear_color: create_signal(ColorRole::Background),
        };
        provide_context(window);
        window
    }
}

#[component]
pub fn DemoRoot(today: Date) -> Root {
    provide_context(Today(today));
    let window = DemoWindow::provide();
    view! {
        <Root title={window.title} clear_color={window.clear_color}>
            <Demo />
        </Root>
    }
}

pub fn page_titles() -> impl Iterator<Item = &'static str> {
    PAGES.into_iter().map(Page::title)
}

#[component]
pub fn Demo() -> NodeId {
    view! {
        <Container>|_|
            <DemoShell />
        </Container>
    }
}

#[cfg(test)]
#[component]
fn LoneRoot(today: Date, page: Page) -> Root {
    provide_context(Today(today));
    let window = DemoWindow::provide();
    view! {
        <Root title={window.title} clear_color={window.clear_color}>
            <Container>|_|
                <LonePage page />
            </Container>
        </Root>
    }
}

#[cfg(test)]
#[component]
fn LonePage(page: Page) -> NodeId {
    view! {
        <DockHost>
            <PageView page />
        </DockHost>
    }
}

#[derive(Clone, Copy)]
struct DragModifier {
    held: Signal<Option<Modifiers>>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct DemoDialog {
    id: TabId,
    parent: TabId,
    modal: bool,
    depth: u8,
}

impl DemoDialog {
    fn size(self) -> beui::Vec2 {
        DIALOG_SIZE - NESTED_DIALOG_INSET * f32::from(self.depth)
    }

    fn title(self) -> &'static str {
        match self.modal {
            true => "Modal dialog",
            false => "Dialog",
        }
    }
}

#[derive(Clone, Copy)]
struct DemoDialogs {
    open: Signal<Vec<DemoDialog>>,
    next: StoredCell<u64>,
}

impl DemoDialogs {
    fn new() -> Self {
        let open = create_signal(Vec::new());
        Self {
            open,
            next: StoredCell::new(DIALOG_TABS),
        }
    }

    fn open(&self, parent: TabId, modal: bool) {
        let id = TabId::new(self.next.replace(self.next.get() + 1));
        self.open.update(|open| {
            let depth = open
                .iter()
                .find(|dialog| dialog.id == parent)
                .map_or(0, |dialog| dialog.depth + 1);
            open.push(DemoDialog {
                id,
                parent,
                modal,
                depth,
            });
        });
    }

    fn close(&self, id: TabId) {
        self.open.update(|open| {
            let mut closing = vec![id];
            while let Some(child) = open
                .iter()
                .find(|dialog| closing.contains(&dialog.parent) && !closing.contains(&dialog.id))
            {
                closing.push(child.id);
            }
            open.retain(|dialog| !closing.contains(&dialog.id));
        });
    }

    fn close_from(&self, parent: TabId) {
        let hanging: Vec<TabId> = self.open.with_untracked(|open| {
            open.iter()
                .filter(|dialog| dialog.parent == parent)
                .map(|dialog| dialog.id)
                .collect()
        });
        for id in hanging {
            self.close(id);
        }
    }
}

/// The page `link` names in its fragment, as `#menus` or `#text-nodes`.
fn linked_page(link: &str) -> Option<Page> {
    let (_, name) = link.split_once('#')?;
    let named = |page: &Page| page.title().to_lowercase().replace(' ', "-") == name;
    PAGES.into_iter().find(named)
}

#[derive(Clone, Copy)]
struct Pages {
    layout: DockingLayout<TabId>,
    host: DockHostLayout,
    documents: DockDocuments<TabId, Page, Page>,
    dialogs: DemoDialogs,
}

#[cfg(test)]
thread_local! {
    static SHOWN_PAGES: std::cell::Cell<Option<Pages>> = const { std::cell::Cell::new(None) };
}

impl Pages {
    fn new(dialogs: DemoDialogs) -> Self {
        let layout = DockingLayout::new();
        let documents = DockDocuments::new(
            layout,
            |slot: DockSlot| TabId::new(CATALOG.value() + slot.value()),
            |page: &Page| *page,
        );
        documents.open(Page::Docking, true);
        let pages = Self {
            layout,
            host: DockHostLayout::new(),
            documents,
            dialogs,
        };
        #[cfg(test)]
        SHOWN_PAGES.with(|shown| shown.set(Some(pages)));
        pages
    }

    fn open(&self, page: Page, beside: bool) {
        if let DockOpened::Replaced(slot, _) = self.documents.open(page, beside) {
            self.dialogs.close_from(self.documents.key(slot));
        }
    }

    fn close(&self, document: DockDocument<TabId, Page, Page>) {
        self.dialogs.close_from(document.key());
        document.close();
    }

    fn reset(&self) {
        self.documents.clear();
        self.layout.reset();
        self.documents.open(Page::Docking, true);
    }

    fn active(&self) -> Option<Page> {
        let slot = self.documents.shown()?;
        Some(self.documents.content(slot)?.get())
    }

    #[cfg(test)]
    fn tab_of(page: Page) -> Option<TabId> {
        let pages = SHOWN_PAGES.with(std::cell::Cell::get)?;
        let slot = untrack(|| pages.documents.find(&page))?;
        Some(pages.documents.key(slot))
    }
}

#[sample]
fn switch_tabs_with_alt_q(layout: DockHostLayout) {
    let modifiers = held_modifiers();
    let next = Chord::key(Key::Q).alt();
    for (id, label, backwards, chord) in [
        (
            "demo.switch.next",
            "Switch to the tab shown before",
            false,
            next,
        ),
        (
            "demo.switch.previous",
            "Switch to the tab shown longest ago",
            true,
            next.shift(),
        ),
    ] {
        Action::new(id, label, move || {
            match layout.switching() {
                true => layout.step_switch(backwards),
                false => layout.begin_switch(backwards),
            }
            if !modifiers.get_untracked().alt {
                layout.commit_switch();
            }
        })
        .glyph(ICON_BRING_TO_FRONT)
        .shortcut(chord)
        .at(KeyAt::Window)
        .register();
    }
    create_effect(move || {
        if !modifiers.get().alt && untrack(|| layout.switching()) {
            untrack(|| layout.commit_switch());
        }
    });
}

/// What the page's tab shows in place of its title: its `DockTab`'s `notice`.
#[derive(Clone, Copy)]
pub(crate) struct PageNotice(pub(crate) Signal<Option<String>>);

#[sample]
#[component]
fn DemoShell() -> NodeId {
    let dialogs = DemoDialogs::new();
    let pages = Pages::new(dialogs);
    let active = create_memo(move || pages.active());
    let layout = pages.layout;
    let host = pages.host;
    switch_tabs_with_alt_q(host);
    on_opened(move |opened| {
        for with in opened.with {
            if let OpenedWith::Link(link) = with
                && let Some(page) = linked_page(&link)
            {
                pages.open(page, false);
            }
        }
    });
    let drag_modifier = create_signal(None);
    provide_context(DragModifier {
        held: drag_modifier,
    });
    provide_context(dialogs);
    let attached = dialogs.open;
    view! {
        <List spacing=Space::None>
            <Frame padding=SHELL_PADDING>
                <DemoToolbar pages />
            </Frame>
            <Separator />
            <ListItem grow=1.0>
                <DockHost layout=host drag_modifier>
                    <Docking layout>
                        <DockSplit id="shell" size={SplitSize::Fraction(1.0 - PAGE_SHARE)}>
                            <DockPane id="catalog" locked=true>
                                <DockTab id=CATALOG title="Components" icon=ICON_BLOCKS>
                                    <CatalogPanel pages active={active} />
                                </DockTab>
                            </DockPane>
                            <DockPane
                                id="pages"
                                empty={move || view! {
                                    <EmptyPanel />
                                }}
                            >
                                <DockDocumentTabs
                                    documents={pages.documents}
                                >|document: DockDocument<TabId, Page, Page>| {
                                    let page = document.content();
                                    let notice = create_signal(None);
                                    view! {
                                        <DockTab
                                            id={document.key()}
                                            title={move || page.get().title().to_owned()}
                                            icon={move || page.get().icon().to_owned()}
                                            notice
                                            may_fullscreen={move || page.get() == Page::Docking}
                                            on_close={move || pages.close(document)}
                                        >
                                            <DockDocumentBody document>|page: ReadSignal<Page>| {
                                                provide_context(PageNotice(notice));
                                                view! {
                                                    <Container>|_|
                                                        <PageView page={page.get_untracked()} />
                                                    </Container>
                                                }
                                            }</DockDocumentBody>
                                        </DockTab>
                                    }
                                }</DockDocumentTabs>
                            </DockPane>
                        </DockSplit>
                        <ForEach value={attached}>|dialog: DemoDialog|
                            <DockDialog
                                id={dialog.id}
                                parent={dialog.parent}
                                modal={dialog.modal}
                                title={dialog.title()}
                                icon=ICON_EXTERNAL_LINK
                                size={dialog.size()}
                                on_close={move || dialogs.close(dialog.id)}
                            >
                                <AttachedDialog modal={dialog.modal} />
                            </DockDialog>
                        </ForEach>
                    </Docking>
                </DockHost>
            </ListItem>
        </List>
    }
}

#[component]
fn PageView(page: Page) -> NodeId {
    match page {
        Page::Docking => view! {
            <DockingPage />
        },
        Page::NestedDocks => view! {
            <NestedDocksPage />
        },
        Page::DockBars => view! {
            <DockBarsPage />
        },
        Page::DockPages => view! {
            <DockPagesPage />
        },
        Page::WindowManager => view! {
            <WindowManagerPage />
        },
        Page::Windows => view! {
            <WindowsPage />
        },
        Page::Text => view! {
            <TextPage />
        },
        Page::Buttons => view! {
            <ButtonsPage />
        },
        Page::Inputs => view! {
            <InputsPage />
        },
        Page::Choices => view! {
            <ChoicesPage />
        },
        Page::Pickers => view! {
            <PickersPage />
        },
        Page::Colors => view! {
            <ColorsPage />
        },
        Page::Menus => view! {
            <MenusPage />
        },
        Page::Overlays => view! {
            <OverlaysPage />
        },
        Page::Rows => view! {
            <RowsPage />
        },
        Page::Reordering => view! {
            <ReorderingPage />
        },
        Page::Tree => view! {
            <TreePage />
        },
        Page::Layout => view! {
            <LayoutPage />
        },
        Page::Editor => view! {
            <EditorPage />
        },
        Page::RichText => view! {
            <RichTextPage />
        },
        Page::Collaboration => view! {
            <CollaborationPage />
        },
        Page::Canvas => view! {
            <CanvasPage />
        },
        Page::Themes => view! {
            <ThemesPage />
        },
        Page::Pressing => view! {
            <PressingPage />
        },
        Page::Values => view! {
            <ValuesPage />
        },
        Page::Selecting => view! {
            <SelectingPage />
        },
        Page::Popups => view! {
            <PopupsPage />
        },
        Page::Dragging => view! {
            <DraggingPage />
        },
        Page::Scrolling => view! {
            <ScrollingPage />
        },
        Page::Frames => view! {
            <FramesPage />
        },
        Page::Paths => view! {
            <PathsPage />
        },
        Page::TextNodes => view! {
            <TextNodesPage />
        },
        Page::Lists => view! {
            <ListsPage />
        },
        Page::ControlFlow => view! {
            <ControlFlowPage />
        },
        Page::Interaction => view! {
            <InteractionPage />
        },
        Page::Layering => view! {
            <LayeringPage />
        },
    }
}

/// The demo's top bar. Its theme choice is a select where there is room and, on a narrow
/// window, a submenu under More beside the bar's other actions, and a labelled action is an icon
/// there, so the bar fits a phone-wide window.
#[component]
fn DemoToolbar(pages: Pages) -> NodeId {
    let program_layer = use_preference_layer(PreferenceSource::Program);
    let theme = create_memo(move || program_layer.get().theme);
    let choose = move |theme: Option<ThemeKind>| {
        program_layer.set(PreferenceLayer {
            theme,
            ..program_layer.get_untracked()
        });
    };
    let selected_theme = create_memo(move || Some(theme.get()));
    let narrow = narrower_than(NARROW_WIDTH);
    let inspector = Action::new("demo.inspector", "Open the inspector", beui::open_inspector)
        .glyph(ICON_BUG)
        .enabled(beui::can_open_inspector())
        .pin(Pin::Icon)
        .detached();
    let reset = Action::new("demo.reset", "Reset layout", move || pages.reset())
        .glyph(ICON_ROTATE_CCW)
        .pin(Pin::Label)
        .detached();
    let theme_choice = move |id: String, label: &'static str, kind: Option<ThemeKind>| {
        Action::new(id, label, move || choose(kind))
            .radio(create_memo(move || theme.get() == kind))
            .detached()
    };
    let themes: Vec<Action> =
        std::iter::once(theme_choice("demo.theme.system".to_owned(), "System", None))
            .chain(ThemeKind::ALL.iter().map(|kind| {
                theme_choice(
                    format!("demo.theme.{}", kind.name().to_lowercase()),
                    kind.name(),
                    Some(*kind),
                )
            }))
            .collect();
    let menu = move || {
        let narrow = narrow.get();
        let mut menu = vec![MenuNode::action(&inspector), MenuNode::action(&reset)];
        if narrow {
            menu.push(MenuNode::Separator);
            menu.push(MenuNode::submenu(
                "demo.theme",
                "Theme",
                ICON_CONTRAST,
                themes.iter().map(MenuNode::action).collect(),
            ));
        }
        menu
    };
    let room = move || match narrow.get() {
        true => ToolbarRoom::Narrow,
        false => ToolbarRoom::Wide,
    };
    view! {
        <Toolbar
            @test_id={"demo.toolbar"}
            spacing=TOOLBAR_SPACING
            actions={menu}
            room
            test_prefix={"demo.bar".to_owned()}
        >||
            <Text style=TextStyle::TITLE>"beui"</Text>
            <Show value={move || !narrow.get()}>
                <Text style=TextStyle::CAPTION>"retained mode ui"</Text>
            </Show>
            <Spacer />
            <Show value={move || !narrow.get()}>
                <Select
                    @test_id={"demo.theme"}
                    label="Theme"
                    options={view! {
                        <ChoiceItem value=None label="System" />
                        <ForEach value={ThemeKind::ALL.to_vec()}>|kind: ThemeKind|
                            <ChoiceItem value={Some(kind)} label={kind.name()} />
                        </ForEach>
                    }}
                    selected={Binding::new(selected_theme, move |theme: Option<Option<ThemeKind>>| {
                        choose(theme.flatten());
                    })}
                />
            </Show>
        </Toolbar>
    }
}

#[component]
fn CatalogPanel(pages: Pages, active: Memo<Option<Page>>) -> NodeId {
    view! {
        <Scroll>
            <Frame padding=CATALOG_PADDING>
                <List spacing=Space::None>
                    <CatalogGroup
                        title="Styled"
                        summary="Components painted with the theme"
                        listed={STYLED_PAGES.to_vec()}
                        pages
                        active={active}
                    />
                    <CatalogGroup
                        title="Unstyled"
                        summary="Behaviour only: you paint them"
                        listed={UNSTYLED_PAGES.to_vec()}
                        pages
                        active={active}
                    />
                    <CatalogGroup
                        title="Base"
                        summary="The nodes everything is built from"
                        listed={BASE_PAGES.to_vec()}
                        pages
                        active
                    />
                </List>
            </Frame>
        </Scroll>
    }
}

#[component]
fn CatalogGroup(
    title: &'static str,
    summary: &'static str,
    listed: Vec<Page>,
    pages: Pages,
    active: Memo<Option<Page>>,
) -> NodeId {
    view! {
        <List spacing=Space::None>
            <Frame padding=CATALOG_GROUP_PADDING>
                <List spacing=Space::Xs2>
                    <Text style=TextStyle::HEADING>{title}</Text>
                    <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{summary}</Text>
                </List>
            </Frame>
            <Collection
                label={title}
                item={|page: Page| CollectionItem {
                    label: page.title().to_owned(),
                    description: page.summary().to_owned(),
                    ..CollectionItem::default()
                }}
                current={active}
                on_open={move |open: CollectionOpen<Page>| pages.open(open.key, open.beside)}
            >||
                <CollectionList
                    keys={listed}
                    entry_test_id={|page: Page| format!("demo.catalog.{}", page.title())}
                    leading={|row: CollectionEntryHandle<Page>| {
                        Children::from([into_segment(view! {
                            <Text align=TextAlign::Center>
                                <Icon glyph={move || row.key.get().icon()} />
                            </Text>
                        })])
                    }}
                >|row: CollectionEntryHandle<Page>|
                    <List spacing=Space::None>
                        <Text>{create_memo(move || row.key.get().title().to_owned())}</Text>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>
                            {create_memo(move || row.key.get().summary().to_owned())}
                        </Text>
                    </List>
                </CollectionList>
            </Collection>
        </List>
    }
}

#[component]
fn EmptyPanel() -> NodeId {
    view! {
        <Frame padding=PAGE_PADDING>
            <List spacing=Space::Xs align=Align::Center>
                <Text style=TextStyle::HEADING>"Nothing open"</Text>
                <Text style=TextStyle::CAPTION>"Open a page from Components to get started."</Text>
            </List>
        </Frame>
    }
}

/// The demo on Android, which its activity calls in the library.
#[cfg(target_os = "android")]
// unsafe(ffi)
#[unsafe(no_mangle)]
fn android_main(_: beui_host_window::AndroidApp) {
    let options = beui_host_window::RunOptions::default();
    let run = beui_host_window::run(options, || {
        view! {
            <DemoRoot today={beui::clock::today()} />
        }
    });
    let stopped = beui_host_window::block_on(run);
    std::process::exit(match stopped {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("The demo stopped: {error}");
            1
        }
    });
}

#[cfg(test)]
mod tests;
