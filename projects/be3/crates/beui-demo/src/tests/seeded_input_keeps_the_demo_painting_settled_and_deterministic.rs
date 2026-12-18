use super::*;
use beui::input::{
    BackEdge, BackGesture, Input as Raw, Key, Keystroke, Modifiers, PointerButton, ScrollDelta,
    TouchId, TouchPhase,
};

/// Which seeds a run tries and how many inputs each: a few, within a test's time, unless
/// `BEUI_FUZZ_SEEDS` and `BEUI_FUZZ_STEPS` ask for more when it is compiled (a long run by
/// hand: beui-demo's BUCK sets them from `-c beui.fuzz_seeds=N -c beui.fuzz_steps=M`), or
/// `BEUI_FUZZ_SEED` (`-c beui.fuzz_seed=N`) names the one seed to replay.
fn budget() -> (std::ops::RangeInclusive<u64>, usize) {
    let read = |value: Option<&str>| value.and_then(|value| value.parse::<u64>().ok());
    let steps = read(option_env!("BEUI_FUZZ_STEPS")).unwrap_or(80) as usize;
    match read(option_env!("BEUI_FUZZ_SEED")) {
        Some(seed) => (seed..=seed, steps),
        None => (1..=read(option_env!("BEUI_FUZZ_SEEDS")).unwrap_or(2), steps),
    }
}

/// Drives the whole demo with input drawn from `seed`, as a person at a window gives it:
/// pointer moves, presses and drags, clicks on whatever shows a test id, scrolls, keys with
/// modifiers, text, touches, back gestures, focus changes, jumps of the frame clock and
/// window sizes. Every frame paints again from scratch to check the retained painting and its
/// damage (`beui_devtools::PaintVerifier`) and fails a layout that does not settle; the same seed run twice
/// draws the same frames, and leaves no more reactive values alive the second time.
#[test]
fn seeded_input_keeps_the_demo_painting_settled_and_deterministic() {
    beui_core::paint_tools::install_paint_tools(Some(std::rc::Rc::new(
        beui_devtools::PaintVerifier::new(),
    )));
    // A panic in a frame aborts the wasm test, so it says which frame of which seed and run.
    let reported: std::sync::Arc<dyn Fn(&std::panic::PanicHookInfo<'_>) + Send + Sync> =
        std::sync::Arc::from(std::panic::take_hook());
    let reporting = std::sync::Arc::clone(&reported);
    std::panic::set_hook(Box::new(move |panic| {
        let (seed, run, frame) = AT.get();
        if run > 0 {
            eprintln!("in frame {frame} of seed {seed}'s run {run}");
        }
        reporting(panic);
    }));
    let (seeds, steps) = budget();
    for seed in seeds {
        let first = run(seed, 1, steps);
        let live = beui::reactive::live_values();
        let second = run(seed, 2, steps);
        AT.set((seed, 0, 0));
        assert_eq!(
            beui::reactive::live_values(),
            live,
            "seed {seed} left reactive values alive after its document was dropped"
        );
        assert_eq!(
            first.len(),
            second.len(),
            "seed {seed} drew a different number of frames"
        );
        for (index, (frame, second)) in first.iter().zip(&second).enumerate() {
            // A window's id is unique in the process, so the second run's windows have other
            // ids, and a page that shows one (an overlay's properties) draws other text there:
            // its damage, and the next frame's where it is painted over, can differ too.
            let ids_shown = [index.checked_sub(1), Some(index)]
                .into_iter()
                .flatten()
                .any(|shown| {
                    first[shown]
                        .shapes
                        .iter()
                        .any(|shape| window_id(shape).is_some())
                });
            if let Some(differs) = frame.differs(second, ids_shown) {
                panic!("seed {seed}'s frame {index} differs between two runs in {differs}");
            }
        }
    }
    drop(std::panic::take_hook());
    std::panic::set_hook(Box::new(move |panic| reported(panic)));
}

const SIZES: [Vec2; 4] = [
    Vec2::new(1100.0, 800.0),
    Vec2::new(390.0, 800.0),
    Vec2::new(640.0, 360.0),
    Vec2::new(160.0, 120.0),
];
const KEYS: [Key; 24] = [
    Key::Tab,
    Key::Enter,
    Key::Escape,
    Key::Space,
    Key::Backspace,
    Key::Delete,
    Key::ArrowDown,
    Key::ArrowUp,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Home,
    Key::End,
    Key::PageDown,
    Key::PageUp,
    Key::A,
    Key::C,
    Key::V,
    Key::X,
    Key::Z,
    Key::K,
    Key::P,
    Key::F,
    Key::F11,
    Key::BrowserBack,
];
const TEXT: [&str; 8] = ["a", "Z", "7", " ", "é", "日本", "👍🏽", "\u{301}"];
const BUTTONS: [PointerButton; 3] = [
    PointerButton::Primary,
    PointerButton::Secondary,
    PointerButton::Middle,
];

/// What a frame showed, as two runs of one seed compare it.
struct Traced {
    damage: Vec<beui::Rect>,
    moved: Option<(beui::Rect, Vec2)>,
    shapes: Vec<beui::native::Shape>,
    repaint: bool,
    repaint_after: std::time::Duration,
    test_ids: Vec<(String, beui::Rect, bool)>,
}

impl Traced {
    /// What differs from `other`, the same frame of another run, if anything.
    /// `ids_shown` lets the damage differ where window ids were shown.
    fn differs(&self, other: &Self, ids_shown: bool) -> Option<String> {
        if self.shapes.len() != other.shapes.len() {
            return Some(format!(
                "how many shapes it paints: {} and {}",
                self.shapes.len(),
                other.shapes.len()
            ));
        }
        for (index, (shape, other)) in self.shapes.iter().zip(&other.shapes).enumerate() {
            if shape.same_look(other)
                || same_across_runs(shape, other)
                || same_but_window_ids(shape, other)
            {
                continue;
            }
            return Some(format!(
                "shape {index} of {}: {} and {}",
                self.shapes.len(),
                describe(shape),
                describe(other)
            ));
        }
        if self.damage != other.damage && !ids_shown {
            return Some(format!(
                "its damage: {:?} and {:?}",
                self.damage, other.damage
            ));
        }
        if self.moved != other.moved {
            return Some(format!("its move: {:?} and {:?}", self.moved, other.moved));
        }
        if (self.repaint, self.repaint_after) != (other.repaint, other.repaint_after) {
            return Some("when it asks to be painted again".to_owned());
        }
        if self.test_ids != other.test_ids {
            return Some(format!(
                "its test ids: {:?} and {:?}",
                self.test_ids, other.test_ids
            ));
        }
        None
    }
}

/// Where `shape` paints and what, enough to find it on the page.
fn describe(shape: &beui::native::Shape) -> String {
    use beui::native::Shape;
    match shape {
        Shape::Rect { rect, color, .. } => format!("a rect {rect:?} in {color:?}"),
        Shape::Text {
            origin,
            galley,
            color,
            ..
        } => format!("{:?} at {origin:?} in {color:?}", galley.text()),
        Shape::Image { rect, .. } => format!("an image {rect:?}"),
        Shape::Line { from, to, .. } => format!("a line from {from:?} to {to:?}"),
        Shape::Punch { rect, .. } => format!("a punch {rect:?}"),
        Shape::Drawing { rect, .. } => format!("a drawing {rect:?}"),
        Shape::Path { offset, .. } => format!("a path at {offset:?}"),
    }
}

/// Whether `shape` and `other`, which `same_look` tells apart, look the same all the same.
/// Images and drawings are told apart by identity: an image's id is unique in the process and a
/// drawing is the one it shares, so the second run's are new ones. Two images look the same with
/// the same pixels; two drawings, drawn by the same seed, at the same place and revision.
fn same_across_runs(shape: &beui::native::Shape, other: &beui::native::Shape) -> bool {
    use beui::native::Shape;
    if let (
        Shape::Drawing {
            rect,
            drawing,
            clip,
        },
        Shape::Drawing {
            rect: other_rect,
            drawing: other_drawing,
            clip: other_clip,
        },
    ) = (shape, other)
    {
        return (rect, clip, drawing.identity().1)
            == (other_rect, other_clip, other_drawing.identity().1);
    }
    let image = |shape: &Shape| match shape {
        Shape::Image {
            rect,
            source,
            image,
            tint,
            corner_radius,
            smooth,
            rotation,
            clip,
        } => Some((
            (
                *rect,
                *source,
                *tint,
                *corner_radius,
                *smooth,
                *rotation,
                *clip,
            ),
            image.clone(),
        )),
        _ => None,
    };
    match (image(shape), image(other)) {
        (Some((placed, image)), Some((other_placed, other_image))) => {
            placed == other_placed
                && (image.width(), image.height()) == (other_image.width(), other_image.height())
                && image.pixels() == other_image.pixels()
        }
        _ => false,
    }
}

/// Whether `shape` and `other` draw the same text alike but for the number of a window's id in
/// it (`WindowId(3)` against `WindowId(17)`): a window's id is unique in the process, so the
/// second run's windows have other ids.
fn same_but_window_ids(shape: &beui::native::Shape, other: &beui::native::Shape) -> bool {
    use beui::native::Shape;
    let masked = |text: &str| -> String {
        text.chars()
            .map(|character| match character.is_ascii_digit() {
                true => '#',
                false => character,
            })
            .collect()
    };
    match (shape, other) {
        (
            Shape::Text {
                origin,
                galley,
                scale,
                color,
                rotation,
                clip,
            },
            Shape::Text {
                origin: other_origin,
                galley: other_galley,
                scale: other_scale,
                color: other_color,
                rotation: other_rotation,
                clip: other_clip,
            },
        ) => {
            window_id(shape).is_some()
                && window_id(other).is_some()
                && masked(galley.text()) == masked(other_galley.text())
                && galley.font() == other_galley.font()
                && (origin, scale, color, rotation, clip)
                    == (
                        other_origin,
                        other_scale,
                        other_color,
                        other_rotation,
                        other_clip,
                    )
        }
        _ => false,
    }
}

/// The text `shape` draws when it shows a window's id.
fn window_id(shape: &beui::native::Shape) -> Option<&str> {
    match shape {
        beui::native::Shape::Text { galley, .. } if galley.text().starts_with("WindowId(") => {
            Some(galley.text())
        }
        _ => None,
    }
}

fn trace(output: &beui::native::FrameOutput) -> Traced {
    let main = output.main();
    let mut test_ids: Vec<(String, beui::Rect, bool)> = output
        .test_ids()
        .iter()
        .flat_map(|(name, shown)| {
            shown
                .iter()
                .map(move |at| (name.to_owned(), at.rect, at.visible))
        })
        .collect();
    test_ids.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.min.y.total_cmp(&b.1.min.y)));
    Traced {
        damage: main.damage.rects().to_vec(),
        moved: main.moved.map(|moved| (moved.from, moved.by)),
        shapes: main.shapes(),
        repaint: output.repaint,
        repaint_after: output.repaint_after,
        test_ids,
    }
}

thread_local! {
    /// The seed, run and frame being drawn: run 0 between runs.
    static AT: std::cell::Cell<(u64, u32, usize)> = const { std::cell::Cell::new((0, 0, 0)) };
}

/// The frames a run of the inputs `seed` draws.
fn run(seed: u64, run: u32, steps: usize) -> Vec<Traced> {
    let mut input = Seeded(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut test = demo(SIZES[0]);
    let mut traced = Vec::new();
    let mut size = SIZES[0];
    let mut pointer = pos2(0.0, 0.0);
    let mut targets: Vec<beui::Rect> = Vec::new();
    let mut frame = |test: &mut DocumentTest, inputs: Vec<Raw>, targets: &mut Vec<beui::Rect>| {
        AT.set((seed, run, traced.len()));
        let output = test.frame(inputs);
        let shown = trace(&output);
        *targets = shown
            .test_ids
            .iter()
            .filter(|(_, rect, visible)| *visible && rect.is_positive())
            .map(|(_, rect, _)| *rect)
            .collect();
        traced.push(shown);
    };
    frame(&mut test, Vec::new(), &mut targets);
    for _ in 0..steps {
        let inputs = match input.below(16) {
            0 | 1 => {
                pointer = input.pos(size);
                vec![Raw::PointerMoved(pointer)]
            }
            2 => vec![Raw::PointerButton {
                pos: pointer,
                button: BUTTONS[input.below(BUTTONS.len())],
                pressed: input.below(2) == 0,
            }],
            3..=5 if !targets.is_empty() => {
                pointer = targets[input.below(targets.len())].center();
                let button = match input.below(8) {
                    0 => PointerButton::Secondary,
                    _ => PointerButton::Primary,
                };
                frame(&mut test, vec![Raw::PointerMoved(pointer)], &mut targets);
                for pressed in [true, false] {
                    frame(
                        &mut test,
                        vec![Raw::PointerButton {
                            pos: pointer,
                            button,
                            pressed,
                        }],
                        &mut targets,
                    );
                }
                Vec::new()
            }
            6 => {
                let to = input.pos(size);
                frame(
                    &mut test,
                    vec![Raw::PointerButton {
                        pos: pointer,
                        button: PointerButton::Primary,
                        pressed: true,
                    }],
                    &mut targets,
                );
                for step in 1..=4 {
                    let at = pointer + (to - pointer) * (step as f32 / 4.0);
                    frame(&mut test, vec![Raw::PointerMoved(at)], &mut targets);
                }
                pointer = to;
                vec![Raw::PointerButton {
                    pos: pointer,
                    button: PointerButton::Primary,
                    pressed: false,
                }]
            }
            7 => {
                let delta = Vec2::new(input.signed() * 4.0, input.signed() * 4.0);
                let mut inputs = vec![Raw::Scroll(ScrollDelta::Pixels(delta))];
                if input.below(2) == 0 {
                    inputs.push(Raw::ScrollEnded);
                }
                inputs
            }
            8 | 9 => {
                let key = KEYS[input.below(KEYS.len())];
                let modifiers = input.modifiers();
                let press = |pressed| {
                    Raw::Key(Keystroke {
                        key: Some(key),
                        pressed,
                        ..Default::default()
                    })
                };
                vec![
                    Raw::Modifiers(modifiers),
                    press(true),
                    press(false),
                    Raw::Modifiers(Modifiers::NONE),
                ]
            }
            10 => vec![Raw::Text(TEXT[input.below(TEXT.len())].to_owned())],
            11 => vec![Raw::Touch {
                id: TouchId {
                    device: 1,
                    finger: input.below(2) as u64,
                },
                phase: match input.below(4) {
                    0 => TouchPhase::Start,
                    1 => TouchPhase::Move,
                    2 => TouchPhase::End,
                    _ => TouchPhase::Cancel,
                },
                pos: input.pos(size),
                force: None,
            }],
            12 => vec![match input.below(7) {
                0 => Raw::PointerLeft,
                1 => Raw::Focus(input.below(2) == 0),
                2 => Raw::Back(BackGesture::Started {
                    edge: BackEdge::Left,
                }),
                3 => Raw::Back(BackGesture::Progressed(input.below(256) as f32 / 255.0)),
                4 => Raw::Back(BackGesture::Invoked),
                5 => Raw::Back(BackGesture::Cancelled),
                _ => Raw::Zoom(1.0 + input.signed() / 256.0),
            }],
            13 => {
                // A jump of the frame clock: timers and animations that came due run.
                let by = match input.below(4) {
                    0 => std::time::Duration::from_secs(60),
                    _ => std::time::Duration::from_micros(16_667) * input.below(256) as u32,
                };
                test.advance(by);
                Vec::new()
            }
            14 => {
                size = SIZES[input.below(SIZES.len())];
                test.resize(size);
                Vec::new()
            }
            _ => Vec::new(),
        };
        frame(&mut test, inputs, &mut targets);
    }
    traced
}

/// A seeded stream of choices (xorshift64): the same seed gives the same input every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn signed(&mut self) -> f32 {
        f32::from(self.next() as u8 as i8)
    }

    fn pos(&mut self, size: Vec2) -> Pos2 {
        let x = self.below(1001) as f32 / 1000.0;
        let y = self.below(1001) as f32 / 1000.0;
        pos2(x * size.x, y * size.y)
    }

    fn modifiers(&mut self) -> Modifiers {
        let bits = self.next();
        Modifiers {
            alt: bits & 1 != 0,
            ctrl: bits & 2 != 0,
            shift: bits & 4 != 0,
            logo: false,
        }
    }
}
