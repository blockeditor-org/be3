//! The page of windows a program opens beside its main one: activities with cards of their own on
//! a phone, and overlays in the demo's window where the platform opens none.

use super::*;
use beui::icons::{Glyph, ICON_BOOK_OPEN, ICON_FOLDER, ICON_IMAGE, ICON_STAR, ICON_TABLE};
use beui::reactive::current_scope;
use beui::{Align, WindowId, WindowPlacement, WindowReport, top_level_placement};

const OPENED_WINDOW: beui::Vec2 = beui::Vec2::new(360.0, 240.0);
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

#[sample]
#[component]
fn OpenedWindows() -> NodeId {
    let opened = create_signal(Vec::<Opened>::new());
    let count = create_signal(0_usize);
    let top_level = top_level_placement();
    let scope = current_scope().expect("a page is built in a scope");
    let open = move || {
        let (name, glyph) = KINDS[count.get_untracked() % KINDS.len()];
        count.update(|count| *count += 1);
        let window = scope.run(|| Opened {
            id: WindowId::next(),
            name: create_signal(format!("{name} {}", count.get_untracked())),
            glyph,
            handle: create_signal(None),
        });
        opened.update(|opened| opened.push(window));
    };
    let close = Callback::new(move |id: WindowId| {
        opened.update(|opened| opened.retain(|window| window.id != id));
    });
    let kept = create_memo(move || {
        match top_level.get() {
        Some(_) => "Each has a card of its own among the recent apps.",
        None => "Nothing here opens windows, so they float in this one.",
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
            <Button label="Show" on_click={show} />
            <Button label="Close" on_click={move || close.call(window.id)} />
        </List>
    }
}

#[sample]
#[component]
fn OpenedWindow(window: Opened, close: Callback<WindowId>) -> NodeId {
    let top_level = top_level_placement();
    view! {
        <Window
            id={window.id}
            size=OPENED_WINDOW
            placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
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
                <Frame fill=ColorRole::Background padding=PAGE_PADDING>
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
                        <Button
                            @test_id="demo.windows.close"
                            label="Close this window"
                            on_click={move || close.call(window.id)}
                        />
                    </List>
                </Frame>
            }
        }</Window>
    }
}
