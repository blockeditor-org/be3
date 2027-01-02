use std::time::Duration;

use be_lib_window_system::{app::SafeArea, window::WindowSize};
use beui::{Vec2, native::Context, vec2};
use beui_host::native::SkrifaFonts;
use beui_host::native::testing::{Gui, Showing, Snapshots, Stepped};

use super::*;
use be_wasm_stack_api::{
    ApartRow, Arrives, AttachedRow, Attaching, Compared, Comparing, Detaching, Fetched, LackingRow,
    Leaves, Lies, NotCarried, OthersRow, SharedBy, SharedIn, There,
};

fn painting_of(name: &str, document: beui::native::Document) {
    painted(name, document, vec2(1100.0, 720.0), NO_BARS);
}

fn painted(name: &str, document: beui::native::Document, size: Vec2, bars: SafeArea) {
    let window = WindowSize { size, scale: 1.0 };
    let context = Context::new(SkrifaFonts::default());
    let mut stepped = Stepped::new(context, Showing(document), window, None);
    stepped.safe_area = bars;
    for _ in 0..2 {
        stepped.advance(Duration::from_millis(300));
        stepped.frame(Vec::new());
    }
    stepped.advance(Duration::from_secs(1));
    stepped.frame(Vec::new());
    stepped.snapshot(name);
}

/// The rooms the pages are laid out in: a phone's, between its status and its gesture bar, a
/// tablet's and a wide window's.
const ROOMS: [(&str, Vec2, SafeArea); 3] = [
    ("phone", vec2(390.0, 844.0), PHONE_BARS),
    ("tablet", vec2(820.0, 1180.0), NO_BARS),
    ("wide", vec2(1360.0, 850.0), NO_BARS),
];
const NO_BARS: SafeArea = SafeArea {
    left: 0.0,
    top: 0.0,
    right: 0.0,
    bottom: 0.0,
    keyboard: 0.0,
};
const PHONE_BARS: SafeArea = SafeArea {
    top: 48.0,
    bottom: 34.0,
    ..NO_BARS
};

/// Paintings of the page `build` makes, in each of `ROOMS`, in the light theme and on e-paper.
fn paintings_of(name: &str, build: impl Fn() -> NodeId + Clone + 'static) {
    paintings_in(
        name,
        &[("light", Theme::LIGHT), ("e_paper", Theme::EPAPER)],
        build,
    );
}

/// Paintings of the page `build` makes, in each of `ROOMS` and each of `looks`.
fn paintings_in(name: &str, looks: &[(&str, Theme)], build: impl Fn() -> NodeId + Clone + 'static) {
    for (look, theme) in looks.iter().cloned() {
        for (room, size, bars) in ROOMS {
            let document = page_in(theme.clone(), build.clone());
            painted(&format!("{name}_{room}_{look}"), document, size, bars);
        }
    }
}

/// A painting of the page `build` makes on a phone.
fn painted_page(name: &str, build: impl Fn() -> NodeId + 'static) {
    let (_, size, bars) = ROOMS[0];
    painted(name, page_in(Theme::LIGHT, build), size, bars);
}

fn page_in(theme: Theme, build: impl Fn() -> NodeId + 'static) -> beui::native::Document {
    beui_host::native::build(move || {
        view! {
            <beui::styled::Root>
                <ThemeProvider theme={theme}>
                    <Layers>
                        <Frame fill_insets=true fill=ColorRole::Background />
                        {build()}
                    </Layers>
                </ThemeProvider>
            </beui::styled::Root>
        }
    })
}

fn none<T: Clone + PartialEq + 'static>() -> Memo<Option<T>> {
    create_memo(|| None)
}

/// The ways in, with what waits and why it could not be asked about.
fn ways(waits: Memo<Option<String>>, unread: Memo<Option<String>>) -> Ways {
    Ways {
        kept_in_browser: create_memo(|| false),
        opens_browser: true,
        waits,
        unread,
        error: none(),
        on_device: Callback::new(|()| {}),
        on_sign_in: Callback::new(|()| {}),
        on_link: Callback::new(|()| {}),
        on_link_again: Callback::new(|()| {}),
    }
}

fn said(words: &str) -> Memo<String> {
    let words = words.to_owned();
    create_memo(move || words.clone())
}

mod a_link_that_waits_for_an_account_says_so;
mod a_link_whose_server_is_not_reached_is_tried_again;
mod a_new_account_writes_down_its_recovery_words;
mod a_person_signs_in_with_a_code_shown_here;
mod an_account_in_a_company_says_its_administrators_can_read_it;
mod another_device_or_the_words_unlock_an_account;
mod how_far_a_detach_is_shows_until_it_is_done;
mod the_account_to_attach_to_is_chosen;
mod the_first_launch_offers_the_ways_in;
mod three_of_the_words_are_asked_back;
mod what_attaching_adds_is_told_by_group;
mod what_detaching_means_is_told_first;
mod what_stops_an_attach_is_told;

/// What the page of `attaching` shows, with `refused` edits kept back.
fn attach_page(
    attaching: Attaching,
    refused: usize,
    beside: Vec<AccountRow>,
) -> impl Fn() -> NodeId + Clone + 'static {
    move || {
        let (attaching, beside) = (attaching.clone(), beside.clone());
        view! {
            <AttachPage
                to={create_memo(|| "ada@example.com".to_owned())}
                attaching={create_memo(move || attaching.clone())}
                refused={create_memo(move || refused)}
                on_refused={|| {}}
                on_add={|| {}}
                on_again={|| {}}
                beside={create_memo(move || beside.clone())}
                on_move={|_: String| {}}
                on_switch={|| {}}
                on_cancel={|| {}}
            />
        }
    }
}

/// What the page of `detaching` shows, with `free` bytes left here.
fn detach_page(detaching: Detaching, free: u64) -> impl Fn() -> NodeId + Clone + 'static {
    move || {
        let detaching = detaching.clone();
        view! {
            <DetachPage
                of={create_memo(|| "ada@example.com".to_owned())}
                detaching={create_memo(move || detaching.clone())}
                free={create_memo(move || Some(free))}
                kept_in_browser={create_memo(|| false)}
                on_detach={|| {}}
                on_again={|| {}}
                on_cancel={|| {}}
            />
        }
    }
}

/// An account of this device being attached, as far as `comparing` says.
fn from_laptop(comparing: Comparing) -> Attaching {
    Attaching {
        from: "Laptop".to_owned(),
        comparing,
        busy: false,
        error: None,
    }
}

fn row(name: &str, arrives: Arrives, blocks: u64, bytes: u64) -> AttachedRow {
    AttachedRow {
        name: Some(name.to_owned()),
        arrives,
        shared: None,
        there: None,
        blocks,
        bytes,
    }
}
