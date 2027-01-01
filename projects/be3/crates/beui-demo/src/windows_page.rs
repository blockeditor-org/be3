//! The page of windows a program opens beside its main one: activities with cards of their own on
//! a phone, and overlays in the demo's window where the platform opens none.

use super::*;
use beui::icons::{Glyph, ICON_BOOK_OPEN, ICON_FOLDER, ICON_IMAGE, ICON_STAR, ICON_TABLE};
use beui::reactive::current_scope;
use beui::{Align, WindowId, WindowPlacement, WindowReport, opens_windows, top_level_placement};

const OPENED_WINDOW: beui::Vec2 = beui::Vec2::new(360.0, 240.0);
/// How far below the one before it each window that floats in the page's starts.
const FLOATS_BELOW: f32 = 64.0;
/// What the windows are opened as, one after another.
const KINDS: [(&str, Glyph); 5] = [
    ("Notes", ICON_BOOK_OPEN),
    ("Pictures", ICON_IMAGE),
    ("Files", ICON_FOLDER),
    ("Table", ICON_TABLE),
    ("Favourites", ICON_STAR),
];

/// A window the page opened.
#[derive(Clone, Copy, PartialEq)]
struct Opened {
    id: WindowId,
    name: Signal<String>,
    glyph: Glyph,
    /// Where it floats in the page's window, if it is none of its own.
    at: beui::Pos2,
    /// Its own handle, once it is built.
    handle: Signal<Option<WindowHandle>>,
}

#[component]
pub(crate) fn WindowsPage() -> NodeId {
    view! {
        <ScrollPage>
            <Sample
                title="Windows beside this one"
                code={vec![OpenedWindows::SOURCE, OpenedRow::SOURCE, OpenedWindow::SOURCE]}
            >
                <OpenedWindows />
            </Sample>
        </ScrollPage>
    }
}

/// Whether a window the page opens is one of its own, and not a part of the page's.
fn opens_beside() -> Memo<bool> {
    let (opens, top_level) = (opens_windows(), top_level_placement());
    create_memo(move || opens.get() || top_level.get().is_some())
}

#[sample]
#[component]
fn OpenedWindows() -> NodeId {
    let opened = create_signal(Vec::<Opened>::new());
    let count = create_signal(0_usize);
    let beside = opens_beside();
    let scope = current_scope().expect("a page is built in a scope");
    let open = move || {
        let (name, glyph) = KINDS[count.get_untracked() % KINDS.len()];
        count.update(|count| *count += 1);
        let down = FLOATS_BELOW * count.get_untracked() as f32;
        let window = scope.run(|| Opened {
            id: WindowId::next(),
            name: create_signal(format!("{name} {}", count.get_untracked())),
            glyph,
            at: beui::pos2(down, FLOATS_BELOW * 3.0 + down),
            handle: create_signal(None),
        });
        opened.update(|opened| opened.push(window));
    };
    let close = Callback::new(move |id: WindowId| {
        opened.update(|opened| opened.retain(|window| window.id != id));
    });
    let kept = create_memo(move || {
        match beside.get() {
            true => "Each is a window of its own, which the system lists by its name.",
            false => "Nothing here opens windows, so they float in this one.",
        }
        .to_owned()
    });
    view! {
        <List spacing=ROW_SPACING>
            <List direction=Direction::Horizontal spacing=ROW_SPACING>
                <Button @test_id="demo.windows.open" label="Open a window" on_click={open} />
            </List>
            <Text style=TextStyle::CAPTION>{kept}</Text>
            <ForEach value={opened} key={|window: &Opened| window.id}>|window: ReadSignal<Opened>|
                <OpenedRow window={window.get_untracked()} close />
            </ForEach>
            <ForEach value={opened} key={|window: &Opened| window.id}>|window: ReadSignal<Opened>|
                <OpenedWindow window={window.get_untracked()} close />
            </ForEach>
        </List>
    }
}

#[sample]
#[component]
fn OpenedRow(window: Opened, close: Callback<WindowId>) -> NodeId {
    let beside = opens_beside();
    let show = move || {
        if let Some(handle) = window.handle.get_untracked() {
            handle.raise();
        }
    };
    view! {
        <List direction=Direction::Horizontal spacing=ROW_SPACING align=Align::Center>
            <Text>
                <Icon glyph={window.glyph} />
            </Text>
            <ListItem grow=1.0>
                <TextInput value={window.name} label="Name" />
            </ListItem>
            <Show value={beside}>
                <Button label="Show" on_click={show} />
            </Show>
            <Button label="Close" on_click={move || close.call(window.id)} />
        </List>
    }
}

#[sample]
#[component]
fn OpenedWindow(window: Opened, close: Callback<WindowId>) -> NodeId {
    let top_level = top_level_placement();
    let beside = opens_beside();
    let fill = move || match beside.get() {
        true => ColorRole::Background,
        false => ColorRole::Surface,
    };
    let border = move || {
        (!beside.get()).then(|| Border::new(ColorRole::Border).width(Stroke::Hairline))
    };
    let radius = move || match beside.get() {
        true => Radius::None,
        false => Radius::Card,
    };
    view! {
        <Window
            id={window.id}
            size=OPENED_WINDOW
            placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
            at={window.at}
            title={move || Some(window.name.get())}
            icon={Some(window.glyph)}
            on_report={move |report: WindowReport| {
                if let WindowReport::Closed(id) = report {
                    close.call(id);
                }
            }}
        >|handle: WindowHandle| {
            window.handle.set(Some(handle));
            view! {
                <Frame fill={fill} border={border} radius={radius} padding=PAGE_PADDING>
                    <List spacing=SECTION_SPACING>
                        <Text style=TextStyle::TITLE>{window.name}</Text>
                        <TextInput
                            @test_id="demo.windows.name"
                            value={window.name}
                            label="Name"
                        />
                        <Text style=TextStyle::CAPTION>
                            "The page it was opened from has the same name for it."
                        </Text>
                        <List direction=Direction::Horizontal spacing=ROW_SPACING>
                            <Button
                                @test_id="demo.windows.close"
                                label="Close this window"
                                on_click={move || close.call(window.id)}
                            />
                        </List>
                    </List>
                </Frame>
            }
        }</Window>
    }
}
