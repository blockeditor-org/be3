use std::ops::Range;

use super::*;
use beui_core::frame_output::WindowOutput;
use beui_types::{Align, Align2, CaretHandle, Direction, TextCaret, TextMark};
use beui_view::primitives::*;
use beui_view::reactive::*;

const PAGE: Color32 = Color32::from_rgb(14, 17, 23);
/// A phone's.
const SCALE: f32 = 2.625;
const PIXELS: (u32, u32) = (420, 640);
const LINES: usize = 60;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Selected {
    from: (usize, usize),
    to: (usize, usize),
}

#[derive(Clone, Copy)]
struct Page {
    selected: Signal<Option<Selected>>,
    edited: Signal<(usize, usize)>,
    titled: Signal<usize>,
    popup: Signal<Option<(f32, f32)>>,
}

/// A header over a page of text, whose selection has a handle at each end.
fn page(header: f32, line: f32, fade: f32, see_through: bool, floats: bool) -> (Document, Page) {
    let held = Rc::new(std::cell::Cell::new(None));
    let document = build({
        let held = held.clone();
        move || {
            let page = Page {
                selected: create_signal(None),
                edited: create_signal((0, 0)),
                titled: create_signal(0),
                popup: create_signal(None),
            };
            held.set(Some(page));
            let bar = match see_through {
                true => Color32::from_rgba_unmultiplied(60, 70, 90, 120),
                false => Color32::from_rgb(40, 46, 58),
            };
            let bar_view = move || {
                view! {
                    <Frame height=header fill=bar>
                        <Text>{Prop::dynamic(move || format!("Title {}", page.titled.get()))}</Text>
                    </Frame>
                }
            };
            let scrolled = move || {
                view! {
                    <PlainScroll @test_id="page" fade>
                        <ForEach value={(0..LINES).collect::<Vec<usize>>()}>|row: usize| {
                            let text = Prop::dynamic(move || {
                                let (edited, times) = page.edited.get();
                                match row == edited {
                                    true => format!("{row} kxqy mg_ {times}"),
                                    false => format!("{row} The quick Åjy|_"),
                                }
                            });
                            let part = create_memo(move || {
                                let selected = page.selected.get()?;
                                (selected.from.0..=selected.to.0).contains(&row).then(|| (
                                    (selected.from.0 == row).then_some(selected.from.1),
                                    (selected.to.0 == row).then_some(selected.to.1),
                                ))
                            });
                            let marks = Prop::dynamic(move || {
                                let marked = part.get().map(|(from, to)| {
                                    let fill = Color32::from_rgba_unmultiplied(70, 130, 255, 90);
                                    TextMark::new(from.unwrap_or(0)..to.unwrap_or(9), fill)
                                });
                                marked.into_iter().collect::<Vec<_>>()
                            });
                            let carets = Prop::dynamic(move || {
                                let (from, to) = part.get().unwrap_or_default();
                                let end = |at: Option<usize>, handle| Some(TextCaret {
                                    handle: Some(handle),
                                    ..TextCaret::new(at?, Color32::from_rgb(90, 150, 255), 0.0)
                                });
                                [end(from, CaretHandle::Start), end(to, CaretHandle::End)]
                                    .into_iter()
                                    .flatten()
                                    .collect::<Vec<_>>()
                            });
                            view! {
                                <Frame height=line>
                                    <Text marks carets>{text}</Text>
                                </Frame>
                            }
                        }</ForEach>
                    </PlainScroll>
                }
            };
            let popped = move || {
                view! {
                    <Show value={move || page.popup.get().is_some()}>||
                        <Frame
                            translate={move || page.popup.get().map_or(Vec2::ZERO, |(x, y)| vec2(x, y))}
                            align={Align2::new(Align::Start, Align::Start)}
                        >
                            <Frame
                                width=90.0
                                height=31.0
                                radius=9.5
                                fill={Color32::from_rgb(120, 40, 60)}
                            >
                                <Text>"Copy"</Text>
                            </Frame>
                        </Frame>
                    </Show>
                }
            };
            if floats {
                return view! {
                    <Root clear_color={PAGE}>
                        <Layers>
                            {scrolled()}
                            <Frame align={Align2::new(Align::Stretch, Align::Start)}>
                                {bar_view()}
                            </Frame>
                            {popped()}
                        </Layers>
                    </Root>
                };
            }
            view! {
                <Root clear_color={PAGE}>
                    <Layers>
                        <List direction=Direction::Vertical spacing=0.0>
                            <ListItem>{bar_view()}</ListItem>
                            <ListItem grow=1.0>{scrolled()}</ListItem>
                        </List>
                        {popped()}
                    </Layers>
                </Root>
            }
        }
    });
    (document, held.get().expect("the page is built"))
}

/// A device, and a picture on it drawn as a guest draws a surface: on two textures in turn, each
/// frame painting only what changed.
struct Picture {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    whole: Renderer,
    textures: [wgpu::Texture; 3],
    changed: Option<Vec<[u32; 4]>>,
    frames: usize,
}

impl Picture {
    fn new() -> Self {
        let Target {
            device,
            queue,
            renderer,
            ..
        } = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let whole = Renderer::new(renderer.resources());
        let textures = std::array::from_fn(|_| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("beui test picture"),
                size: wgpu::Extent3d {
                    width: PIXELS.0,
                    height: PIXELS.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        Self {
            device,
            queue,
            renderer,
            whole,
            textures,
            changed: None,
            frames: 0,
        }
    }

    /// Draws a frame, and answers whether it copied what a scroll moved.
    fn draw(&mut self, output: &WindowOutput) -> bool {
        let screen = vec2(PIXELS.0 as f32, PIXELS.1 as f32);
        let everything = Repaint::Region {
            region: Rect::from_min_size(Pos2::ZERO, screen / SCALE).into(),
            background: PAGE,
        };
        let [shown, next, whole] = &self.textures;
        let lacks = self.changed.take().unwrap_or_default();
        let behind = (self.frames >= 2).then_some(crate::Behind {
            shown,
            lacks: &lacks,
        });
        let (repaint, moved) = output.repaint_moving(PAGE);
        let repaint = match (behind, repaint) {
            (Some(_), Repaint::Region { .. }) => repaint,
            _ => everything,
        };
        let moved = moved.filter(|_| behind.is_some());
        self.changed = self.renderer.draw_onto(
            &self.device,
            &self.queue,
            output,
            (screen, SCALE),
            repaint,
            next,
            behind,
            moved,
        );
        self.whole.draw_onto(
            &self.device,
            &self.queue,
            output,
            (screen, SCALE),
            everything,
            whole,
            None,
            None,
        );
        self.textures.swap(0, 1);
        self.frames += 1;
        moved.is_some()
    }

    /// The pixels the picture shows, and those of the last frame drawn whole.
    fn read(&self) -> [Vec<u8>; 2] {
        [0, 2].map(|at| {
            let texture = &self.textures[at];
            let alpha = be_lib_texture_readback::Alpha::Kept;
            let read = be_lib_texture_readback::read(&self.device, &self.queue, texture, alpha);
            read.expect("the picture is read").rgba
        })
    }
}

/// Numbers that look random, the same on each run.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % end
    }
}

/// Where the pictures differ: how many pixels, by how much at most, and the first and last row.
/// Text on a fade's ramp, in the rows `ramps`, rounds up to two steps apart by what of the ramp is
/// painted with it; everything else is the same.
fn differing([shown, whole]: &[Vec<u8>; 2], ramps: &[Range<usize>]) -> Option<String> {
    let row = PIXELS.0 as usize * 4;
    let apart = |at: usize| shown[at].abs_diff(whole[at]);
    let wrong: Vec<usize> = (0..whole.len())
        .filter(|at| {
            let on_ramp = ramps.iter().any(|rows| rows.contains(&(at / row)));
            apart(*at) > if on_ramp { 2 } else { 0 }
        })
        .collect();
    let (first, last) = (wrong.first()?, wrong.last()?);
    let most = wrong.iter().map(|at| apart(*at)).max()?;
    let left = wrong.iter().map(|at| at % row / 4).min()?;
    let right = wrong.iter().map(|at| at % row / 4).max()?;
    Some(format!(
        "{} bytes by up to {most}, rows {} to {}, columns {left} to {right}",
        wrong.len(),
        first / row,
        last / row
    ))
}

#[test]
fn a_text_scrolled_under_a_header_with_its_handles_shown_is_the_page_drawn_whole() {
    let mut wrong = Vec::new();
    let mut moves = 0;
    let screen = vec2(PIXELS.0 as f32, PIXELS.1 as f32) / SCALE;
    let mut picture = Picture::new();
    for (seed, header, line, fade, see_through, floats) in [
        (1, 48.0, 20.0, 0.0, false, false),
        (2, 45.3, 19.7, 0.0, false, false),
        (3, 44.0, 21.0, 0.0, true, false),
        (4, 45.3, 19.7, 13.0, false, false),
        (5, 52.0, 20.0, 12.0, true, false),
        (6, 52.0, 20.0, 0.0, true, true),
        (7, 45.3, 19.7, 0.0, false, true),
        (8, 45.3, 19.7, 11.0, true, true),
    ] {
        let mut random = Random(0x9e37_79b9 * seed);
        let (mut document, page) = page(header, line, fade, see_through, floats);
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        context.set_pixels_per_point(SCALE);
        let scroll = document.find_test_id("page").expect("the page is built");
        let mut offset = 0.0_f32;
        picture.frames = 0;
        let top = if floats { 0.0 } else { header };
        let ramps = [top, screen.y - fade].map(|start| {
            let [start, end] = [start, start + fade].map(|edge| edge * SCALE);
            start.floor() as usize..end.ceil() as usize
        });
        let ramps = if fade > 0.0 { &ramps[..] } else { &[] };
        for step in 0..25 {
            let mut done = Vec::new();
            for _ in 0..1 + random.below(2) {
                match random.below(9) {
                    0..=3 => {
                        let by = random.below(2400) as f32 / 10.0 - 120.0;
                        offset = (offset + by).clamp(0.0, 900.0);
                        document.set_scroll_offset(scroll, offset);
                        done.push(format!("scrolled to {offset}"));
                    }
                    4 | 5 => {
                        let from = (offset / line) as usize + random.below(12);
                        let rows = random.below(4);
                        let ends = [random.below(5), 5 + random.below(4)];
                        let selected = Selected {
                            from: (from, ends[0]),
                            to: ((from + rows).min(LINES - 1), ends[1]),
                        };
                        let selected = (from < LINES).then_some(selected);
                        page.selected.set(selected);
                        done.push(format!("selected {selected:?}"));
                    }
                    6 => {
                        let row = (offset / line) as usize + random.below(12);
                        page.edited.set((row, step));
                        done.push(format!("edited {row}"));
                    }
                    7 => {
                        let at = (
                            random.below(700) as f32 / 10.0,
                            random.below(900) as f32 / 10.0,
                        );
                        let at = (random.below(3) > 0).then_some(at);
                        page.popup.set(at);
                        done.push(format!("popup {at:?}"));
                    }
                    _ => {
                        page.titled.set(step);
                        done.push("titled".to_owned());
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
