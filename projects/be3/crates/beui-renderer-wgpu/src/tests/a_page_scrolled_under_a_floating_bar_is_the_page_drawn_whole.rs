use super::picture::*;
use super::*;
use beui_types::{Align, Align2, Corners, Direction, Outline};
use beui_view::reactive::{Draw, Painter};

const GLASS: &str = "glass";
const LINES: usize = 60;
const TOOLS: usize = 12;
const BAR: Color32 = Color32::from_rgb(40, 46, 58);

#[derive(Clone, Copy)]
struct Page {
    /// How much of the page's scroll bar shows, and of the bar's own.
    shown: [Signal<f32>; 2],
    held: Signal<Option<usize>>,
    edited: Signal<(usize, usize)>,
}

/// A thumb as the styled scroll bar's is: it fades by its colour, and is gone once that is clear.
#[component]
fn Thumb(scroll: ScrollHandle, shown: Signal<f32>) -> NodeId {
    let direction = scroll.direction.clone();
    let draw = Prop::dynamic(move || {
        let (position, shown, direction) =
            (scroll.position.get(), shown.get(), scroll.direction.get());
        Rc::new(move |painter: &Painter, rect: Rect| {
            let part = |at: f32| at / position.content.max(1.0) * direction.main(rect.size());
            let start = part(position.clamped());
            let thumb = Rect::from_min_size(
                rect.min + direction.axes(start, 0.0),
                direction.axes(
                    part(position.viewport),
                    direction.across().main(rect.size()),
                ),
            );
            let color = Color32::from_rgba_unmultiplied(150, 160, 180, (shown * 200.0) as u8);
            painter.rect_filled(painter.pixel_grid().snap_rect(thumb), 2.0, color);
        }) as Draw
    });
    let across = direction.clone().map(Direction::across);
    let opacity = Prop::dynamic(move || if shown.get() > 0.0 { 1.0 } else { 0.0 });
    view! {
        <List direction={across} spacing=0.0>
            <ListItem grow=1.0>
                <Frame />
            </ListItem>
            <ListItem length=5.0>
                <Frame opacity>
                    <Drawing draw />
                </Frame>
            </ListItem>
        </List>
    }
}

/// A list that scrolls, with a [`Thumb`] over its far edge.
#[component]
fn BarredScroll(
    direction: Direction,
    fade: f32,
    shown: Signal<f32>,
    children: Children<ListItem>,
) -> NodeId {
    let content = view! {
        <List direction spacing=0.0>{children}</List>
    };
    view! {
        <Scroll direction>|scroll: ScrollHandle| {
            let position = scroll.position;
            let edges = move || {
                let position = position.get();
                let before = position.offset.clamp(0.0, fade);
                let after = (position.max_offset() - position.offset).clamp(0.0, fade);
                match direction {
                    Direction::Horizontal => Sides::ZERO.left(before).right(after),
                    Direction::Vertical => Sides::ZERO.top(before).bottom(after),
                }
            };
            view! {
                <Layers>
                    <Frame fade_edges={edges}>
                        <ScrollViewport>{content}</ScrollViewport>
                    </Frame>
                    <Thumb scroll shown />
                </Layers>
            }
        }</Scroll>
    }
}

/// A page of text and, over its lower edge, a bar with round ends that cuts its tools, which
/// scroll, to them.
fn page(fade: f32, radius: f32, height: f32) -> (Document, Page) {
    let held = Rc::new(std::cell::Cell::new(None));
    let document = build({
        let kept = held.clone();
        move || {
            let page = Page {
                shown: [create_signal(1.0), create_signal(1.0)],
                held: create_signal(None),
                edited: create_signal((0, 0)),
            };
            kept.set(Some(page));
            let [page_bar, own_bar] = page.shown;
            let glass = |part: EffectPart| Some(Effect { name: GLASS, part });
            let line = Outline::new(Color32::from_rgb(90, 100, 120), 1.0);
            view! {
                <Root clear_color={PAGE}>
                    <Layers>
                        <BarredScroll
                            @test_id="page"
                            direction=Direction::Vertical
                            fade
                            shown={page_bar}
                        >
                            <ForEach value={(0..LINES).collect::<Vec<usize>>()}>|row: usize| {
                                let text = Prop::dynamic(move || match page.edited.get() {
                                    (edited, times) if edited == row => format!("{row} kxqy mg_ {times}"),
                                    _ => format!("{row} The quick Åjy|_"),
                                });
                                view! {
                                    <Frame height=19.7>
                                        <Text>{text}</Text>
                                    </Frame>
                                }
                            }</ForEach>
                        </BarredScroll>
                        <Frame
                            align={Align2::new(Align::Stretch, Align::End)}
                            padding={Sides { left: 8.3, top: 0.0, right: 8.3, bottom: 11.4 }}
                        >
                            <Frame
                                height
                                radius={Corners::all(radius)}
                                clip=true
                                fill=BAR
                                effect={glass(EffectPart::Gap)}
                                outline={Some(line)}
                            >
                                <BarredScroll
                                    @test_id="tools"
                                    direction=Direction::Horizontal
                                    fade=0.0
                                    shown={own_bar}
                                >
                                    <ForEach
                                        value={(0..TOOLS).collect::<Vec<usize>>()}
                                    >|tool: usize| {
                                        let fill = Prop::dynamic(move || {
                                            match page.held.get() == Some(tool) {
                                                true => Color32::from_rgb(70, 130, 255),
                                                false => BAR,
                                            }
                                        });
                                        let effect = Prop::dynamic(move || {
                                            glass(EffectPart::Pane {
                                                params: Rc::new([u8::from(page.held.get() == Some(tool))]),
                                                reach: Sides::ZERO,
                                                edge: false,
                                            })
                                        });
                                        view! {
                                            <Frame width=43.0 padding={Sides::ZERO.right(1.0)}>
                                                <Frame fill effect>
                                                    <Text>{format!("Åg{tool}")}</Text>
                                                </Frame>
                                            </Frame>
                                        }
                                    }</ForEach>
                                </BarredScroll>
                            </Frame>
                        </Frame>
                    </Layers>
                </Root>
            }
        }
    });
    (document, held.get().expect("the page is built"))
}

/// Its scroll bars fade as it goes, the bar's own over the bar's tools, and a tool is held now and
/// then. The bar is cut to its round ends, of glass, which is a hole in the page, or filled.
#[test]
fn a_page_scrolled_under_a_floating_bar_is_the_page_drawn_whole() {
    let mut wrong = Vec::new();
    let mut moves = 0;
    let screen = vec2(PIXELS.0 as f32, PIXELS.1 as f32) / SCALE;
    let mut picture = Picture::new();
    for (seed, fade, radius, height, glass) in [
        (1, 0.0, 24.0, 48.0, true),
        (2, 0.0, 24.0, 48.0, false),
        (3, 13.0, 22.6, 45.3, true),
        (4, 13.0, 22.6, 45.3, false),
        (5, 0.0, 0.0, 48.0, true),
    ] {
        let mut random = Random(0x9e37_79b9 * seed);
        let (mut document, page) = page(fade, radius, height);
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        context.set_pixels_per_point(SCALE);
        context
            .windows()
            .set_hosted_effect(WindowId::MAIN, glass.then_some(GLASS));
        let scrolls = ["page", "tools"].map(|id| document.find_test_id(id).expect("it is built"));
        let mut offsets = [0.0_f32; 2];
        picture.frames = 0;
        let ramps = [0.0, screen.y - fade].map(|start| {
            let [start, end] = [start, start + fade].map(|edge| edge * SCALE);
            start.floor() as usize..end.ceil() as usize
        });
        let ramps = if fade > 0.0 { &ramps[..] } else { &[] };
        for step in 0..40 {
            let mut done = Vec::new();
            for shown in page.shown {
                let left = shown.get_untracked();
                shown.set(if left > 0.3 { left - 0.3 } else { 0.0 });
            }
            for _ in 0..random.below(3) {
                match random.below(8) {
                    0..=3 => {
                        let by = random.below(1200) as f32 / 10.0 - 60.0;
                        offsets[0] = (offsets[0] + by).clamp(0.0, 900.0);
                        document.set_scroll_offset(scrolls[0], offsets[0]);
                        page.shown[0].set(1.0);
                        done.push(format!("page to {}", offsets[0]));
                    }
                    4 | 5 => {
                        let by = random.below(1200) as f32 / 10.0 - 60.0;
                        offsets[1] = (offsets[1] + by).clamp(0.0, 300.0);
                        document.set_scroll_offset(scrolls[1], offsets[1]);
                        page.shown[1].set(1.0);
                        done.push(format!("tools to {}", offsets[1]));
                    }
                    6 => {
                        let tool = random.below(TOOLS + 4);
                        page.held.set((tool < TOOLS).then_some(tool));
                        done.push(format!("held {tool}"));
                    }
                    _ => {
                        let row = (offsets[0] / 19.7) as usize + random.below(12);
                        page.edited.set((row, step));
                        done.push(format!("edited {row}"));
                    }
                }
            }
            let output = context.run(|context| {
                document.show(context, Rect::from_min_size(Pos2::ZERO, screen));
            });
            if output.main().damaged().is_none() {
                continue;
            }
            moves += usize::from(picture.draw(output.main()));
            if let Some(differing) = differing(&picture.read(), ramps) {
                wrong.push(format!(
                    "page {seed}, step {step} ({}): {differing}",
                    done.join(", ")
                ));
            }
        }
    }
    assert!(moves > 25, "scrolls copy what stays: {moves}");
    assert!(
        wrong.is_empty(),
        "{} frames:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
