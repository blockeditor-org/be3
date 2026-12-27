use super::*;
use beui_view::primitives::*;
use beui_view::reactive::*;

const PAGE: Color32 = Color32::from_rgb(14, 17, 23);
const LINE: f32 = 16.0;

/// A page of text that fades at both edges, with a see-through selection over lines 2 to 5, and
/// the line `edited` with a mark that `mark` shows. The page is a frame of `radius` over its own
/// colour: rounded, the fades aren't over what is known to be one colour, and take a layer.
fn page(edited: usize, radius: f32) -> (Document, Signal<bool>) {
    let held = Rc::new(std::cell::Cell::new(None));
    let document = build({
        let held = held.clone();
        move || {
            let mark = create_signal(false);
            held.set(Some(mark));
            view! {
                <Root clear_color={PAGE}>
                    <Frame fill=PAGE radius>
                        <PlainScroll @test_id="page" fade=12.0>
                            <ForEach value={(0..12).collect::<Vec<usize>>()}>|line: usize| {
                                let selected = match (2..6).contains(&line) {
                                    true => Color32::from_rgba_unmultiplied(70, 130, 255, 90),
                                    false => Color32::TRANSPARENT,
                                };
                                let text = Prop::dynamic(move || match line == edited && mark.get() {
                                    true => format!("{line} mg_"),
                                    false => format!("{line} kxqy"),
                                });
                                view! {
                                    <Frame height=LINE radius=0.0 fill={selected}>
                                        <Text color={Color32::WHITE}>{text}</Text>
                                    </Frame>
                                }
                            }</ForEach>
                        </PlainScroll>
                    </Frame>
                </Root>
            }
        }
    });
    (document, held.get().expect("the page is built"))
}

/// Scrolled by steps, each copying what stays and painting only what came in and what lies on the
/// ramps, and then edited on one line, between the ramps or on one, a page of text shows what it
/// shows drawn whole: nothing keeps the strength it had on a ramp it moved off, or onto.
#[test]
fn a_text_scrolled_and_edited_under_its_fades_is_the_page_drawn_whole() {
    let whole = everything();
    for (edited, radius, layered) in [(5, 3.0, false), (4, 3.0, true), (4, 0.0, false)] {
        let (mut document, mark) = page(edited, radius);
        let scroll = document.find_test_id("page").expect("the page is built");
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let mut step = |document: &mut Document| {
            let mut moved = None;
            let layers = layers(|| {
                moved = target.draw_moving(&context, PAGE, |painter| {
                    document.show(painter.ctx(), whole)
                });
            });
            (target.read(), moved.is_some(), layers)
        };
        let same = |shown: Capture, offset: f32, marked: bool| {
            let (mut fresh, mark) = page(edited, radius);
            mark.set(marked);
            let scroll = fresh.find_test_id("page").expect("the page is built");
            let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
            let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
            let mut show = |fresh: &mut Document| {
                target.draw_in(
                    &context,
                    PAGE,
                    |_| Repaint::Everything,
                    |painter| fresh.show(painter.ctx(), whole),
                );
            };
            show(&mut fresh);
            fresh.set_scroll_offset(scroll, offset);
            show(&mut fresh);
            assert!(
                shown.pixels == target.read().pixels,
                "scrolled to {offset}, line {edited} marked: {marked}"
            );
        };
        let (shown, ..) = step(&mut document);
        same(shown, 0.0, false);
        let mut moves = 0;
        for offset in [2.0, 5.0, 9.0, 16.0, 27.0, 40.0, 58.0, 71.0, 66.0, 64.0] {
            document.set_scroll_offset(scroll, offset);
            let (shown, moved, _) = step(&mut document);
            moves += usize::from(moved);
            same(shown, offset, false);
        }
        assert!(moves > 5, "a scroll copies what stays: {moves}");

        // The surface's next texture still lacks what the last scroll drew on the ramps, which is
        // painted with the first edit and not again with those after.
        for marked in [true, false] {
            mark.set(marked);
            let (shown, ..) = step(&mut document);
            same(shown, 64.0, marked);
        }
        mark.set(true);
        let (shown, _, layers) = step(&mut document);
        assert_eq!(layers > 0, layered, "line {edited} edited");
        same(shown, 64.0, true);
    }
}
