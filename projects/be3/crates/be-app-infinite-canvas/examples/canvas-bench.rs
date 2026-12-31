use std::time::{Duration, Instant};

use be_app_infinite_canvas::root::CanvasRoot;
use be_sdk_beui::beui::{
    Input, Key, Modifiers, Pen, PenPhase, PointerButton, Pos2, Rect, Vec2, native::FramePerformance,
};
use be_sdk_beui::{BlockInfo, BlockParent};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_infinite_canvas::CanvasContent;
use be_type_infinite_canvas::{
    Canvas, CanvasColor, CanvasEntity, CanvasFill, CanvasPoint, CanvasSample, CanvasShape,
    CanvasTransform,
};
use uuid::Uuid;

const SHAPES: usize = 10_000;
const FEW: usize = 100;
const COLUMNS: usize = 100;
const SPACING: Vec2 = Vec2::new(80.0, 60.0);
const FRAMES: usize = 240;
/// How many frames are in a row and in a column where a canvas is of frames.
const FRAMES_ACROSS: usize = 10;
const FRAME_SIZE: Vec2 = Vec2::new(320.0, 200.0);
const WARMUP: usize = 20;
const STROKES: usize = 8;
const NOTES: usize = 300;
const CARDS: usize = 150;
/// How many shapes a frame of all of them shows whole, as far as the canvas zooms out.
const MOST_FRAMED: usize = 1_000;
const STROKE_MOVES: usize = 60;
const LONG_STROKE_MOVES: usize = 2000;
const LONG_STROKE_ENDS: usize = 200;
const MOST_FRAMES_TO_INK: usize = 8;

fn shape(index: usize) -> CanvasEntity {
    let (row, column) = (index / COLUMNS, index % COLUMNS);
    let center = CanvasPoint::new(column as f32 * SPACING.x, row as f32 * SPACING.y);
    let world = |x: f32, y: f32| CanvasPoint::new(center.x + x * 60.0, center.y + y * 40.0);
    let wave: Vec<CanvasPoint> = (0..12)
        .map(|step| {
            let along = step as f32 / 11.0;
            world(along - 0.5, (along * 9.0).sin() * 0.5)
        })
        .collect();
    let transform = CanvasTransform::new(center, CanvasPoint::new(60.0, 40.0), 0.0);
    let mut entity = match index % 4 {
        0 => CanvasEntity::new(CanvasShape::Rectangle, transform),
        1 => CanvasEntity::new(CanvasShape::Ellipse, transform),
        2 => CanvasEntity::path(&[world(-0.5, 0.5), world(0.0, -0.5), world(0.5, 0.5)]),
        _ => {
            let pressure = |at: &CanvasPoint| 0.5 + (at.y - center.y) / 80.0;
            let samples = wave.iter().map(|at| CanvasSample::new(*at, pressure(at)));
            CanvasEntity::pen(&samples.collect::<Vec<_>>(), 1.0)
        }
    };
    entity = entity.with_id(Uuid::from_u128(index as u128 + 1));
    entity.style.seed = index as u32;
    if index % 4 < 2 {
        entity.style.fill = CanvasFill::Solid;
        entity.style.fill_color = CanvasColor::Rgba {
            red: 40,
            green: 90 + (column % 8 * 20) as u8,
            blue: 160,
            alpha: 255,
        };
    }
    entity
}

fn open(count: usize) -> BeuiTest<CanvasRoot> {
    open_with((0..count).map(shape))
}

fn open_with(entities: impl IntoIterator<Item = CanvasEntity>) -> BeuiTest<CanvasRoot> {
    let mut test = BeuiTest::<CanvasRoot>::editing(Uuid::new_v4())
        .timed()
        .in_viewport();
    let canvas = Canvas::with_entities(entities);
    test.hold(None, CanvasContent::new(&canvas));
    test.store().keep_history::<CanvasContent>(None);
    test.run();
    test.settle();
    test
}

/// A canvas of many frames.
fn open_frames() -> (BeuiTest<CanvasRoot>, Vec2) {
    let apart = FRAME_SIZE * 1.25;
    let frames = (0..FRAMES_ACROSS * FRAMES_ACROSS).map(|index| {
        let (row, column) = (index / FRAMES_ACROSS, index % FRAMES_ACROSS);
        let center = CanvasPoint::new(column as f32 * apart.x, row as f32 * apart.y);
        let size = CanvasPoint::new(FRAME_SIZE.x, FRAME_SIZE.y);
        CanvasEntity::new(CanvasShape::Frame, CanvasTransform::new(center, size, 0.0))
            .with_id(Uuid::from_u128(index as u128 + 1))
    });
    (open_with(frames), apart * FRAMES_ACROSS as f32)
}

/// What the process holds.
fn resident() -> u64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: Option<u64> = statm
        .split_whitespace()
        .nth(1)
        .and_then(|pages| pages.parse().ok());
    pages.unwrap_or_default() * 4096
}

/// Where the memory of an open canvas goes, and where the time of opening and closing it does.
fn stages(count: usize) {
    let mut held = resident();
    let mut started = Instant::now();
    let mut stage = |name: &str| {
        let (now, took) = (resident(), started.elapsed());
        be_tool_bench::time(&format!("{count}-shapes.{name}"), took);
        println!(
            "{name:<10} {count:>6} shapes {took:>9.2?} {:>8} bytes a shape",
            (now as i64 - held as i64) / count as i64
        );
        (held, started) = (resident(), Instant::now());
    };
    let canvas = Canvas::with_entities((0..count).map(shape));
    stage("model");
    let content = CanvasContent::new(&canvas);
    stage("content");
    drop(canvas);
    stage("drop-model");
    let mut test = BeuiTest::<CanvasRoot>::editing(Uuid::new_v4())
        .timed()
        .in_viewport();
    stage("empty");
    test.hold(None, content);
    stage("hold");
    test.store().keep_history::<CanvasContent>(None);
    test.run();
    stage("run");
    test.settle();
    stage("settle");
    drop(test);
    stage("close");
}

fn world_size(count: usize) -> Vec2 {
    let rows = count.div_ceil(COLUMNS);
    Vec2::new(
        COLUMNS.min(count) as f32 * SPACING.x,
        rows as f32 * SPACING.y,
    )
}

#[derive(Clone, Copy)]
struct Frame {
    wall: Duration,
    latest: FramePerformance,
}

fn frame(test: &mut BeuiTest<CanvasRoot>, events: Vec<Input>) -> Frame {
    let started = Instant::now();
    test.step(events);
    let wall = started.elapsed();
    Frame {
        wall,
        latest: test.document().performance().latest(),
    }
}

fn percentile<T: Copy + Ord>(mut values: Vec<T>, share: f64) -> T {
    values.sort();
    values[((values.len() - 1) as f64 * share).round() as usize]
}

fn report(name: &str, metric: &str, frames: &[Frame]) {
    let wall = |share| percentile(frames.iter().map(|frame| frame.wall).collect(), share);
    be_tool_bench::time(&format!("{metric}.p50"), wall(0.5));
    let median = |pick: fn(&Frame) -> Duration| percentile(frames.iter().map(pick).collect(), 0.5);
    let most = |pick: fn(&FramePerformance) -> usize| {
        frames
            .iter()
            .map(|frame| pick(&frame.latest))
            .max()
            .unwrap_or(0)
    };
    println!(
        "{name:<22} wall p50 {:>8.2?} p90 {:>8.2?} max {:>8.2?}  [layout {:>7.2?} paint {:>7.2?} interact {:>7.2?} accessibility {:>7.2?}]  most measured {:>5} placed {:>5} painted {:>5} described {:>5} walked {:>5}",
        wall(0.5),
        wall(0.9),
        wall(1.0),
        median(|frame| frame.latest.timings.layout),
        median(|frame| frame.latest.timings.paint),
        median(|frame| frame.latest.timings.interaction),
        median(|frame| frame.latest.timings.accessibility),
        most(|latest| latest.work.measured),
        most(|latest| latest.work.placed),
        most(|latest| latest.work.painted_nodes),
        most(|latest| latest.work.described_nodes),
        most(|latest| latest.work.walked_nodes),
    );
}

fn shown(test: &BeuiTest<CanvasRoot>) -> Pos2 {
    test.rect_of("infinite-canvas.canvas").center()
}

fn camera(test: &mut BeuiTest<CanvasRoot>, shown: Pos2, center: Pos2, scale: f32) {
    let content = test
        .intrinsic_size()
        .unwrap_or_default()
        .max(test.rect().size());
    let size = content * scale;
    test.set_view(
        Rect::from_center_size(shown - center.to_vec2() * scale, size),
        scale,
    );
}

fn pan(mut test: BeuiTest<CanvasRoot>, world: Vec2, scale: f32) -> Vec<Frame> {
    let shown = shown(&test);
    let start = Pos2::new(world.x * 0.25, world.y * 0.25);
    camera(&mut test, shown, start, scale);
    test.run();
    let reach = world * 0.5;
    (0..WARMUP + FRAMES)
        .map(|index| {
            let along = index as f32 / (WARMUP + FRAMES) as f32;
            let angle = along * std::f32::consts::TAU;
            camera(
                &mut test,
                shown,
                start + Vec2::new(reach.x * along, reach.y * 0.2 * angle.sin()),
                scale,
            );
            frame(&mut test, Vec::new())
        })
        .skip(WARMUP)
        .collect()
}

fn zoom(mut test: BeuiTest<CanvasRoot>, world: Vec2) -> Vec<Frame> {
    let shown = shown(&test);
    let center = Pos2::new(world.x * 0.5, world.y * 0.5);
    let fit = (test.rect().width() / world.x).min(test.rect().height() / world.y);
    camera(&mut test, shown, center, fit);
    test.run();
    (0..WARMUP + FRAMES)
        .map(|index| {
            let along = index as f32 / (WARMUP + FRAMES) as f32;
            let scale = fit * 8.0f32.powf(0.5 - 0.5 * (along * std::f32::consts::TAU).cos());
            camera(&mut test, shown, center, scale);
            frame(&mut test, Vec::new())
        })
        .skip(WARMUP)
        .collect()
}

fn pen(phase: PenPhase, pos: Pos2, pressure: f32) -> Input {
    Input::Pen {
        phase,
        pos,
        pen: Pen {
            pressure,
            ..Pen::default()
        },
    }
}

fn inked(test: &BeuiTest<CanvasRoot>, at: Pos2) -> bool {
    test.drawn()
        .and_then(|output| output.damaged())
        .is_some_and(|damage| {
            damage
                .rects()
                .iter()
                .any(|rect| rect.expand(1.0).contains(at))
        })
}

#[inline(never)]
fn lift(test: &mut BeuiTest<CanvasRoot>, at: Pos2) -> Frame {
    frame(
        test,
        vec![pen(PenPhase::Up(PointerButton::Primary), at, 0.0)],
    )
}

struct Ink {
    moves: Vec<Frame>,
    frames_to_ink: Vec<usize>,
    lifts: Vec<Frame>,
}

fn ink(count: usize) -> Ink {
    let mut test = open(count);
    let shown = shown(&test);
    let world = world_size(count);
    camera(
        &mut test,
        shown,
        Pos2::new(world.x * 0.5, world.y * 0.5),
        1.0,
    );
    test.run();
    test.click("infinite-canvas.dock.tool.Pen");
    test.run();
    test.settle();
    let canvas = test.rect_of("infinite-canvas.canvas");
    let mut ink = Ink {
        moves: Vec::new(),
        frames_to_ink: Vec::new(),
        lifts: Vec::new(),
    };
    for stroke in 0..STROKES {
        camera(
            &mut test,
            shown,
            Pos2::new(world.x * 0.5, world.y * 0.5),
            1.0,
        );
        test.run();
        test.settle();
        let from = canvas.center() + Vec2::new(-150.0, (stroke as f32 - 4.0) * 25.0);
        let at = |step: usize| {
            let along = step as f32 / STROKE_MOVES as f32;
            from + Vec2::new(300.0 * along, 20.0 * (along * 12.0).sin())
        };
        frame(&mut test, vec![pen(PenPhase::Move, from, 0.0)]);
        for step in 0..=STROKE_MOVES {
            let phase = match step {
                0 => PenPhase::Down(PointerButton::Primary),
                _ => PenPhase::Move,
            };
            let delivered = frame(&mut test, vec![pen(phase, at(step), 0.6)]);
            let mut waited = 0;
            while !inked(&test, at(step)) && waited < MOST_FRAMES_TO_INK {
                frame(&mut test, Vec::new());
                waited += 1;
            }
            ink.moves.push(delivered);
            ink.frames_to_ink.push(waited);
        }
        ink.lifts.push(lift(&mut test, at(STROKE_MOVES)));
        test.run();
        test.settle();
    }
    ink
}

#[inline(never)]
fn long_move(test: &mut BeuiTest<CanvasRoot>, at: Pos2) -> Frame {
    frame(test, vec![pen(PenPhase::Move, at, 0.6)])
}

fn long_ink(count: usize) -> (Vec<Frame>, Vec<Frame>) {
    let mut test = open(count);
    let shown = shown(&test);
    let world = world_size(count);
    camera(
        &mut test,
        shown,
        Pos2::new(world.x * 0.5, world.y * 0.5),
        1.0,
    );
    test.run();
    test.click("infinite-canvas.dock.tool.Pen");
    test.run();
    test.settle();
    let canvas = test.rect_of("infinite-canvas.canvas");
    let from = canvas.center() - Vec2::new(200.0, 0.0);
    let at = |step: usize| {
        let along = step as f32 / LONG_STROKE_MOVES as f32;
        from + Vec2::new(400.0 * along, 150.0 * (along * 40.0).sin())
    };
    frame(&mut test, vec![pen(PenPhase::Move, from, 0.0)]);
    frame(
        &mut test,
        vec![pen(PenPhase::Down(PointerButton::Primary), from, 0.6)],
    );
    let moves: Vec<Frame> = (1..=LONG_STROKE_MOVES)
        .map(|step| long_move(&mut test, at(step)))
        .collect();
    lift(&mut test, at(LONG_STROKE_MOVES));
    (
        moves[..LONG_STROKE_ENDS].to_vec(),
        moves[moves.len() - LONG_STROKE_ENDS..].to_vec(),
    )
}

fn button(pos: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    }
}

fn drag(count: usize) -> Vec<Frame> {
    let mut test = open(count);
    let shown = shown(&test);
    let rows = count.div_ceil(COLUMNS);
    let index = rows / 2 * COLUMNS + 48;
    let held = shape(index).transform().center;
    let canvas = test.rect_of("infinite-canvas.canvas");
    let from = canvas.center();
    let at = |along: f32| from + Vec2::new(200.0 * along, 40.0 * (along * 6.0).sin());
    let mut moves = Vec::new();
    for _ in 0..STROKES {
        camera(&mut test, shown, Pos2::new(held.x, held.y), 1.0);
        test.run();
        test.settle();
        for (start, end) in [(0.0, 1.0), (1.0, 0.0)] {
            let grabbed = at(start);
            frame(
                &mut test,
                vec![Input::PointerMoved(grabbed), button(grabbed, true)],
            );
            for step in 1..=STROKE_MOVES {
                let along = step as f32 / STROKE_MOVES as f32;
                let pointer = at(start + (end - start) * along);
                moves.push(frame(&mut test, vec![Input::PointerMoved(pointer)]));
            }
            frame(&mut test, vec![button(at(end), false)]);
            let moved = Canvas::entities(&test.content::<CanvasContent>(None))
                .into_iter()
                .find(|entity| entity.id == shape(index).id)
                .map(|entity| entity.transform().center);
            let expected = at(end) - at(0.0);
            assert!(
                moved.is_some_and(|moved| (moved.x - held.x - expected.x).abs() < 0.5
                    && (moved.y - held.y - expected.y).abs() < 0.5),
                "the drag moves the shape {held:?} by {expected:?}, but it is at {moved:?}"
            );
        }
    }
    moves
}

/// Drags a frame with `count` shapes in view, which it holds or which lie beside it.
fn drag_frame(count: usize, held: bool) -> Vec<Frame> {
    let columns = (count as f32).sqrt().ceil() as usize;
    let world = SPACING * columns as f32;
    // The view is told from the first frame's middle.
    let (size, up) = match held {
        true => (world + SPACING * 2.0, 0.0),
        false => (world * 0.4, world.y * 0.75),
    };
    let transform = CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(size.x, size.y),
        0.0,
    );
    let frame_of = CanvasEntity::new(CanvasShape::Frame, transform);
    let shapes = (0..count).map(|index| {
        let mut shape = shape(index);
        shape.center_at(CanvasPoint::new(
            (index % columns) as f32 * SPACING.x - (world.x - SPACING.x) * 0.5,
            (index / columns) as f32 * SPACING.y - (world.y - SPACING.y) * 0.5 - up,
        ));
        if held {
            shape.name_holder(frame_of.id);
        }
        shape
    });
    let mut test = open_with(std::iter::once(frame_of.clone()).chain(shapes));
    let shown = shown(&test);
    let scale = test.rect().width() * 0.4 / world.x;
    let mut moves = Vec::new();
    for _ in 0..STROKES {
        for way in [1.0, -1.0] {
            camera(&mut test, shown, Pos2::ZERO, scale);
            test.run();
            test.settle();
            let shows = |test: &BeuiTest<CanvasRoot>| {
                test.rect_of(&format!("infinite-canvas.entity.{}", frame_of.id))
            };
            let was = shows(&test);
            // Its right edge, between the handles it has once it is selected.
            let from = was.right_bottom() - Vec2::new(2.0, was.height() * 0.2);
            let at = |along: f32| from + Vec2::new(60.0 * along, 20.0 * (along * 6.0).sin()) * way;
            frame(
                &mut test,
                vec![Input::PointerMoved(from), button(from, true)],
            );
            for step in 1..=STROKE_MOVES {
                let pointer = at(step as f32 / STROKE_MOVES as f32);
                moves.push(frame(&mut test, vec![Input::PointerMoved(pointer)]));
            }
            frame(&mut test, vec![button(at(1.0), false)]);
            let moved = shows(&test).min - was.min;
            assert!(
                (moved - (at(1.0) - from)).length() < 1.0,
                "the drag moves the frame by {:?}, not {moved:?}",
                at(1.0) - from
            );
        }
    }
    moves
}

/// Drags `NOTES` shapes with words in them at once, all in view.
fn drag_notes() -> Vec<Frame> {
    const ACROSS: usize = 20;
    let apart = Vec2::new(180.0, 120.0);
    let world = apart * Vec2::new(ACROSS as f32, (NOTES / ACROSS) as f32);
    let notes = (0..NOTES).map(|index| {
        let (row, column) = ((index / ACROSS) as f32, (index % ACROSS) as f32);
        let center = CanvasPoint::new((column + 0.5) * apart.x, (row + 0.5) * apart.y);
        let transform = CanvasTransform::new(center, CanvasPoint::new(160.0, 100.0), 0.0);
        let mut note = CanvasEntity::new(CanvasShape::Rectangle, transform)
            .with_id(Uuid::from_u128(index as u128 + 1));
        let words = format!("Note {index}: buy milk, bread and some of the good cheese");
        note.text = words.as_str().into();
        note
    });
    let mut test = open_with(notes);
    let (shown, room) = (shown(&test), test.rect_of("infinite-canvas.canvas"));
    let scale = (room.width() / world.x).min(room.height() / world.y) * 0.8;
    camera(&mut test, shown, Pos2::ZERO + world * 0.5, scale);
    test.run();
    test.click(shown);
    test.key(Key::A, Modifiers::CTRL);
    test.settle();
    let first = format!("infinite-canvas.entity.{}", Uuid::from_u128(1));
    let was = test.rect_of(&first);
    let mut moves = Vec::new();
    for way in [1.0, -1.0].repeat(STROKES / 2) {
        let from = was.center() + Vec2::new(60.0, 20.0) * (1.0 - way) / 2.0;
        let events = vec![Input::PointerMoved(from), button(from, true)];
        frame(&mut test, events);
        let to =
            |step: usize| from + Vec2::new(60.0, 20.0) * way * step as f32 / STROKE_MOVES as f32;
        for step in 1..=STROKE_MOVES {
            moves.push(frame(&mut test, vec![Input::PointerMoved(to(step))]));
        }
        frame(&mut test, vec![button(to(STROKE_MOVES), false)]);
        let moved = test.rect_of(&first).center() - was.center();
        let expected = to(STROKE_MOVES) - was.center();
        let size = test.rect_of(&first).size();
        assert!(
            (moved - expected).length() < 1.0 && (size - was.size()).length() < 0.1,
            "every note moves by {expected:?}, not {moved:?}"
        );
    }
    moves
}

/// A board of `CARDS` cards with a shape over each, all in view and all shown by their apps, and the
/// size of it.
fn open_cards() -> (BeuiTest<CanvasRoot>, Vec2) {
    const ACROSS: usize = 15;
    let apart = Vec2::new(200.0, 150.0);
    let entities = (0..CARDS * 2).map(|index| {
        let (row, column) = (index / 2 / ACROSS, index / 2 % ACROSS);
        let center = CanvasPoint::new(column as f32 * apart.x, row as f32 * apart.y);
        let (shape, size) = match index % 2 {
            0 => (CanvasShape::Block, CanvasPoint::new(160.0, 120.0)),
            _ => (CanvasShape::Ellipse, CanvasPoint::new(60.0, 40.0)),
        };
        let mut entity = CanvasEntity::new(shape, CanvasTransform::new(center, size, 0.0))
            .with_id(Uuid::from_u128(index as u128 + 1));
        entity.block = (index % 2 == 0).then(|| Uuid::from_u128(1000 + index as u128));
        entity
    });
    let mut test = open_with(entities);
    for card in 0..CARDS {
        let block = Uuid::from_u128(1000 + card as u128 * 2);
        let info = BlockInfo::new(block, Uuid::from_u128(77), BlockParent::Root);
        test.store().add_block(info);
    }
    let world = apart * Vec2::new(ACROSS as f32, CARDS.div_ceil(ACROSS) as f32);
    let shown = shown(&test);
    let scale = (test.rect().width() / world.x).min(test.rect().height() / world.y) * 0.8;
    camera(&mut test, shown, Pos2::ZERO + (world - apart) * 0.5, scale);
    test.run();
    test.settle();
    test.available_children();
    test.run();
    test.settle();
    assert_eq!(test.children().len(), CARDS, "each card's block is shown");
    (test, world)
}

/// Pans the board to and fro, zooms out of it and back, and drags one of its cards.
fn cards() -> [Vec<Frame>; 3] {
    let (mut test, world) = open_cards();
    let shown = shown(&test);
    let middle = Pos2::ZERO + (world - Vec2::new(200.0, 150.0)) * 0.5;
    let scale = (test.rect().width() / world.x).min(test.rect().height() / world.y) * 0.8;
    let mut moved = |by: Vec2, zoom: f32| {
        camera(&mut test, shown, middle + by, scale * zoom);
        frame(&mut test, Vec::new())
    };
    let turn = |step: usize| (step as f32 / 60.0 * std::f32::consts::TAU).sin();
    let pan = (0..FRAMES).map(|step| moved(Vec2::new(100.0 * turn(step), 0.0), 1.0));
    let pan = pan.collect();
    let zoom = (0..FRAMES).map(|step| moved(Vec2::ZERO, 1.0 + 0.1 * turn(step)));
    let zoom = zoom.collect();
    camera(&mut test, shown, middle, scale);
    test.run();
    test.settle();
    let card = format!("infinite-canvas.entity.{}", Uuid::from_u128(1));
    let was = test.rect_of(&card);
    let from = was.min + was.size() * 0.2;
    let events = vec![Input::PointerMoved(from), button(from, true)];
    frame(&mut test, events);
    let to = |step: usize| from + Vec2::new(60.0, 40.0) * step as f32 / STROKE_MOVES as f32;
    let drag = (1..=STROKE_MOVES)
        .map(|step| frame(&mut test, vec![Input::PointerMoved(to(step))]))
        .collect();
    assert!(
        (test.rect_of(&card).min - was.min - Vec2::new(60.0, 40.0)).length() < 1.0,
        "the card is dragged"
    );
    [pan, zoom, drag]
}

fn main() {
    let only = std::env::args().nth(1);
    let wanted = |name: &str| only.as_deref().is_none_or(|only| name.contains(only));
    let counts: Vec<usize> = match std::env::args().nth(2).and_then(|count| count.parse().ok()) {
        Some(count) => vec![count],
        None => vec![FEW, SHAPES],
    };
    if wanted("frames") {
        for scale in [1.0, 0.25] {
            let (test, world) = open_frames();
            report(
                &format!("pan frames at {scale}"),
                &format!("frames.pan-at-{scale}"),
                &pan(test, world, scale),
            );
        }
        let (test, world) = open_frames();
        report("zoom frames", "frames.zoom", &zoom(test, world));
    }
    if wanted("notes") {
        report("drag notes", "notes.drag", &drag_notes());
    }
    if wanted("cards") {
        for (name, frames) in ["pan", "zoom", "drag"].into_iter().zip(cards()) {
            report(&format!("{name} cards"), &format!("cards.{name}"), &frames);
        }
    }
    for count in counts {
        if wanted("open") {
            let started = Instant::now();
            drop(open(count));
            let took = started.elapsed();
            be_tool_bench::time(&format!("{count}-shapes.open"), took);
            println!("open {count:>6} shapes        {took:>8.2?}");
        }
        if wanted("stages") {
            stages(count);
        }
        if wanted("pan") {
            report(
                &format!("pan {count} at 1"),
                &format!("{count}-shapes.pan-at-1"),
                &pan(open(count), world_size(count), 1.0),
            );
            report(
                &format!("pan {count} at 0.1"),
                &format!("{count}-shapes.pan-at-0.1"),
                &pan(open(count), world_size(count), 0.1),
            );
        }
        if wanted("zoom") {
            report(
                &format!("zoom {count}"),
                &format!("{count}-shapes.zoom"),
                &zoom(open(count), world_size(count)),
            );
        }
        if wanted("long") {
            let (first, last) = long_ink(count);
            report(
                &format!("long ink first {count}"),
                &format!("{count}-shapes.long-ink-first"),
                &first,
            );
            report(
                &format!("long ink last {count}"),
                &format!("{count}-shapes.long-ink-last"),
                &last,
            );
        }
        if wanted("drag") {
            report(
                &format!("drag {count}"),
                &format!("{count}-shapes.drag"),
                &drag(count),
            );
        }
        if wanted("frame") {
            let count = count.min(MOST_FRAMED);
            for (name, held) in [("frame-of", true), ("frame-beside", false)] {
                report(
                    &format!("drag {name} {count}"),
                    &format!("{count}-shapes.drag-{name}"),
                    &drag_frame(count, held),
                );
            }
        }
        if wanted("ink") {
            let ink = ink(count);
            report(
                &format!("ink move {count}"),
                &format!("{count}-shapes.pen-move"),
                &ink.moves,
            );
            report(
                &format!("ink lift {count}"),
                &format!("{count}-shapes.pen-lift"),
                &ink.lifts,
            );
            let late = ink
                .frames_to_ink
                .iter()
                .filter(|waited| **waited > 0)
                .count();
            let worst = ink.frames_to_ink.iter().max().copied().unwrap_or(0);
            be_tool_bench::count(&format!("{count}-shapes.frames-to-ink"), worst as u64);
            println!(
                "ink {count:>6} shapes        {} samples, {late} needed a later frame, worst {} frames after delivery",
                ink.frames_to_ink.len(),
                worst,
            );
        }
    }
}
