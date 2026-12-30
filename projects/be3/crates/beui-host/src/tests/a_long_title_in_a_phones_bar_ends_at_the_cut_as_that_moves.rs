use super::*;
use crate::dock::dock_menu;
use be_lib_glass_look::{GlassLook, NAME};
use beui::{BackEdge, BackGesture};
use beui_core::icons::ICON_CHEVRON_DOWN;
use beui_core::painting::{Punches, painting};

const LONG: &str = "A title that takes all of the bar and some more than there is";

#[component]
fn Page(menu: bool) -> NodeId {
    if menu {
        let rename = Action::new("rename", "Rename", || {}).detached();
        dock_menu(create_memo(move || vec![MenuNode::action(&rename)]));
    }
    view! {
        <Frame />
    }
}

/// Follows a slide to its end, in which no text goes past where the bar is cut after it. The first
/// frame in which one reaches that is `painted`.
fn ends_at_the_cut(harness: &mut Harness, painted: Option<&str>) {
    let mut reached = false;
    for _ in 0..100 {
        let output = harness.frame(Vec::new());
        let bar = harness.rect(harness.find("dock.stack"));
        let panes = panes_in(harness.document(), WindowId::MAIN);
        let cuts = panes.iter().filter_map(|pane| {
            let cut = GlassLook::of(&pane.params).is_some_and(|look| look.cut);
            (cut && pane.rect.left() > bar.center().x).then_some(pane.rect.left())
        });
        let shapes = output.main().shapes();
        let texts = shapes.iter().filter_map(|shape| match shape {
            // The title and its arrow: what the menu's button shows is past the cut.
            crate::native::Shape::Text {
                galley,
                clip,
                origin,
                ..
            } if galley.text().len() > 4 || galley.text() == ICON_CHEVRON_DOWN.as_str() => {
                let text = Rect::from_min_size(*origin, galley.size()).intersect(*clip);
                bar.contains(text.center()).then_some(text.right())
            }
            _ => None,
        });
        let cut = cuts.fold(bar.right(), f32::min);
        let text = texts.fold(0.0, f32::max);
        assert!(text <= cut + 0.5, "{text}, {cut}");
        if reached || text <= cut - 1.0 {
            continue;
        }
        reached = true;
        if let Some(name) = painted {
            let dark = Color32::from_gray(24);
            let bar = painting(output.main(), VIEWPORT, 2.0, dark, Punches::Shown);
            beui_paint_snapshot::assert_painting(name, bar.expect("the bar paints"));
        }
    }
    assert!(reached, "the title reaches the cut on its way");
}

/// The first page has neither Back nor a menu, so its title is all of its bar, and the pieces of the
/// page that slides over it come in from both sides.
#[test]
fn a_long_title_in_a_phones_bar_ends_at_the_cut_as_that_moves() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(Vec::<u64>::new());
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title=LONG>
                            <Page menu=false />
                        </DockTab>
                        <ForEach value={open}>|id: u64|
                            <DockTab id title=LONG on_close={move || open.set(Vec::new())}>
                                <Page menu=true />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    harness.settle();
    open.set(vec![2]);
    ends_at_the_cut(&mut harness, Some("a_long_title_as_a_page_slides_over_it"));
    harness.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    ends_at_the_cut(&mut harness, None);
}
