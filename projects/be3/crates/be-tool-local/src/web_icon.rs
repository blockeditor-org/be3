use beui_paint_format::{
    Cap, Content, Fade, Frame, Join, PathCommand, PathShape, PathStroke, PathStyle, Primitive,
};

/// The dark page's background and text (`web_page`).
const BACKGROUND: [u8; 4] = [0x0e, 0x11, 0x17, 0xff];
const LINES: [u8; 4] = [0xe6, 0xeb, 0xf3, 0xff];

/// The side of Lucide's icons.
const UNITS: f32 = 24.0;

/// How much of the icon's side the drawing takes: all of it is in the middle circle, 80% across,
/// that a system cutting the icon to a shape of its own leaves.
const DRAWN: f32 = 0.6;

pub fn main(args: Vec<String>) -> std::process::ExitCode {
    let usage = "usage: web-icon SIDE OUTPUT.png";
    let [side, output] = &args[..] else {
        panic!("{usage}");
    };
    let side = side.parse().expect(usage);
    let pixels = icon(side).expect("draw the icon");
    let rgba = pixels.rgba.into_iter().flatten().collect();
    let image = image::RgbaImage::from_raw(side, side, rgba).expect("one colour a pixel");
    image.save(output).expect("write the icon");
    std::process::ExitCode::SUCCESS
}

/// Lucide's "blocks" on a filled square, to whose edges it is opaque: a system rounds it itself.
fn icon(side: u32) -> Result<beui_paint_format::Pixels, String> {
    let frame = Frame {
        size: [side, side],
        pixels_per_point: 1.0,
        background: BACKGROUND,
        primitives: vec![Primitive {
            clip: [0.0, 0.0, side as f32, side as f32],
            fade: Fade::default(),
            rounds: Vec::new(),
            content: Content::Path(blocks(side as f32)),
        }],
    };
    beui_paint_raster::rasterize(&frame, BACKGROUND, |_| None)
}

fn blocks(side: f32) -> PathShape {
    let unit = side * DRAWN / UNITS;
    let at = |[x, y]: [f32; 2]| [x, y].map(|along| (along - UNITS / 2.0).mul_add(unit, side / 2.0));
    let mut commands = Vec::new();
    // A line through `corners`, each rounded by its radius.
    let mut line = |from: [f32; 2], corners: &[([f32; 2], f32)], to: [f32; 2]| {
        commands.push(PathCommand::MoveTo(at(from)));
        let mut last = from;
        for (index, &(corner, radius)) in corners.iter().enumerate() {
            let next = corners.get(index + 1).map_or(to, |(next, _)| *next);
            let toward = |end: [f32; 2], share: f32| {
                let away = [end[0] - corner[0], end[1] - corner[1]];
                let length = away[0].hypot(away[1]);
                [0, 1].map(|axis| corner[axis] + away[axis] / length * radius * share)
            };
            // A quarter of a circle.
            let bend = 1.0 - 0.552_284_7;
            commands.push(PathCommand::LineTo(at(toward(last, 1.0))));
            commands.push(PathCommand::CubicTo(
                at(toward(last, bend)),
                at(toward(next, bend)),
                at(toward(next, 1.0)),
            ));
            last = corner;
        }
        commands.push(PathCommand::LineTo(at(to)));
    };
    line(
        [10.0, 22.0],
        &[
            ([10.0, 6.0], 1.0),
            ([2.0, 6.0], 2.0),
            ([2.0, 22.0], 2.0),
            ([18.0, 22.0], 2.0),
            ([18.0, 14.0], 1.0),
        ],
        [2.0, 14.0],
    );
    line(
        [18.0, 2.0],
        &[
            ([22.0, 2.0], 1.0),
            ([22.0, 10.0], 1.0),
            ([14.0, 10.0], 1.0),
            ([14.0, 2.0], 1.0),
        ],
        [18.0, 2.0],
    );
    PathShape {
        commands,
        style: PathStyle::Stroke(PathStroke {
            width: 2.0 * unit,
            join: Join::Round,
            miter_limit: 4.0,
            cap: Cap::Round,
            dashes: Vec::new(),
            dash_offset: 0.0,
        }),
        color: LINES,
        seamed: false,
    }
}
