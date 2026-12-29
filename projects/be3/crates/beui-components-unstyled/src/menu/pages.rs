use beui_view::measure::measure;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Extent, vec2};

use super::{Focus, MenuContentRoot, MenuPage, Opened, set_focus};
use crate::back_slide::{BackSlideApi, PageMove};
use crate::sheet::sheet_pages;

/// What the `slide` of a [`MenuContent`] builds a `BackSlide` of.
pub struct MenuPages {
    pub api: ComponentRef<BackSlideApi>,
    /// The list the page was opened from, behind it.
    pub list: BuildFn<NodeId>,
    pub page: NodeId,
    pub on_back: Callback<()>,
    pub on_slide: Callback<Option<PageMove>>,
}

/// A menu's list, or the page opened from it, which slides in over it and back out. While it does,
/// they are together as high as lies between the two, by how much of the list the page covers. The
/// list is kept beneath a page, so it comes back as it was, and each is scrolled in the sheet around
/// them as it was: while they slide the sheet is at its top, and they are shifted instead.
#[component]
pub(super) fn SlidingPages(
    state: MenuContentRoot,
    content: BuildFn<NodeId>,
    slide: RenderFn<MenuPages, NodeId>,
) -> NodeId {
    let moves = state.moves;
    let (list_height, page_height) = (create_signal(0.0_f32), create_signal(0.0_f32));
    let (list_past, page_past) = (create_signal(0.0_f32), create_signal(0.0_f32));
    let sheet = sheet_pages();
    let room = move || sheet.map_or(f32::INFINITY, |sheet| sheet.room.get());
    let take = move || sheet.map_or(0.0, |sheet| sheet.take.call(()));
    // Scrolls the sheet to where the one that stays was, as far as it still goes.
    let give = move |past: Signal<f32>, height: Signal<f32>| {
        if let Some(sheet) = sheet {
            untrack(|| {
                let most = (height.get() - room()).max(0.0);
                sheet.give.call(past.get().min(most));
            });
        }
        past.set(0.0);
    };
    let height = create_memo(move || match moves.get() {
        None => Extent::INTRINSIC,
        Some(moves) => {
            let list = list_height.get().min(room());
            // Not laid out yet, it covers nothing either.
            let page = Some(page_height.get().min(room())).filter(|page| *page > 0.0);
            Extent::px(list + (page.unwrap_or(list) - list) * moves.cover)
        }
    });
    let list = BuildFn::new(move || {
        view! {
            <List spacing=0.0>
                <Frame translate={move || vec2(0.0, -list_past.get())}>
                    <Kept>||
                        <Measured height=list_height content />
                    </Kept>
                </Frame>
            </List>
        }
    });
    // A page that went without sliding, as the menu opened again, gave nothing back.
    create_effect(move || {
        if state.page.with(Option::is_none) {
            list_past.set(0.0);
        }
    });
    view! {
        <Frame height clip={move || moves.with(Option::is_some)}>
            <List spacing=0.0>
                <KeepAlive>
                    <Dynamic
                        value={state.page}
                        fallback={move || list.call()}
                    >|opened: Opened| {
                        // One opened over a page that slides out finds the list shifted already.
                        let over = moves.with_untracked(Option::is_some);
                        let arriving = StoredCell::new(true);
                        let api = state.slide;
                        let stays = create_signal(true);
                        let leave = Callback::new(move |()| {
                            api.get().go_back();
                        });
                        on_cleanup(move || {
                            moves.set(None);
                            page_height.set(0.0);
                            page_past.set(0.0);
                        });
                        create_effect(move || {
                            if !over {
                                list_past.set(take());
                            }
                            api.get().arrive();
                            arriving.set(false);
                        });
                        let page = {
                            let opened = opened.clone();
                            BuildFn::new(move || view! {
                                <MenuPage
                                    state
                                    opened={opened.clone()}
                                    stays
                                    leave
                                    content
                                    slide={slide}
                                />
                            })
                        };
                        let shown = opened.clone();
                        slide.call(MenuPages {
                            api,
                            list,
                            page: view! {
                                <List spacing=0.0>
                                    <Frame translate={move || vec2(0.0, -page_past.get())}>
                                        <Measured height=page_height content=page />
                                    </Frame>
                                </List>
                            },
                            on_back: Callback::new(move |()| state.close(&shown)),
                            on_slide: Callback::new(move |moving: Option<PageMove>| {
                                let shown = state.is_open(&opened);
                                if !shown && state.page.with_untracked(Option::is_some) {
                                    return;
                                }
                                // The keyboard goes with what the person goes to: to the list, whose
                                // rows the sheet may be too low to show yet.
                                if let Some(PageMove { leaving, .. }) = moving {
                                    if leaving && stays.get_untracked() && state.active.get_untracked() {
                                        set_focus(state, Focus::Root);
                                    }
                                    stays.set(!leaving);
                                }
                                let moved = moves.with_untracked(Option::is_some);
                                match (moved, moving.is_some()) {
                                    (false, true) if !arriving.get() => page_past.set(take()),
                                    (true, false) if shown => give(page_past, page_height),
                                    (true, false) => give(list_past, list_height),
                                    _ => {}
                                }
                                moves.set(moving);
                            }),
                        })
                    }</Dynamic>
                </KeepAlive>
            </List>
        </Frame>
    }
}

/// What `content` builds, whose height, as an item of a list, it writes, and leaves as it was while
/// that is not laid out.
#[component]
fn Measured(height: Signal<f32>, content: BuildFn<NodeId>) -> NodeId {
    let node = content.call();
    let measured = measure(node);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            untrack(|| height.set(measured.height()));
        }
    });
    node
}
