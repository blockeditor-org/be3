use super::*;
use crate::geometry::TEXT_INSET;
use crate::root::export::{path_data, stroke_attributes};
use crate::root::grid::world_spacing;
use crate::root::sketch::{Mark, Sketch};
use be_type_infinite_canvas::{BINDING_GAP, CanvasGridSpacing};
use std::fmt::Write as _;

/// What a canvas saves does not say how it is drawn: were any of this another, one saved before
/// would look different though its bytes are the same. So a failure means the change is wrong, not
/// the record. What a kind of thing added since looks like goes at the end. Colours may improve.
#[test]
fn an_old_canvas_looks_as_it_did() {
    let mut looks = String::new();
    let mut tell = |name: &str, what: String| writeln!(looks, "{name}: {what}").unwrap();
    let sizes = CanvasTextSize::TOKENS.map(CanvasTextSize::px);
    tell("text sizes", format!("{sizes:?}"));
    tell("text inset", format!("{TEXT_INSET}"));
    tell("binding gap", format!("{BINDING_GAP}"));
    let spacings = CanvasGridSpacing::ALL.map(world_spacing);
    tell("grid", format!("{spacings:?}"));

    let mut draw = |name: &str, entity: &CanvasEntity| {
        for part in Sketch::of(entity, false).parts {
            let (path, how) = match &part.mark {
                Mark::Fill(path) => (path, "filled".to_owned()),
                Mark::Stroke(path, stroke) => (path, stroke_attributes(stroke).trim().to_owned()),
                Mark::Painted(..) => unreachable!("only a stroke under the pen is painted"),
            };
            tell(name, format!("{how} {}", path_data(path)));
        }
    };
    let center = CanvasPoint::new(60.0, 40.0);
    let shapes = [
        CanvasShape::Rectangle,
        CanvasShape::Ellipse,
        CanvasShape::Diamond,
    ];
    for shape in shapes {
        let mut entity = placed(1, shape, center);
        entity.style.stroke_width = 3.0;
        entity.style.corner_radius = 10.0;
        entity.style.fill = CanvasFill::Hatched;
        entity.style.stroke_style = CanvasStrokeStyle::Dashed;
        draw(&format!("{shape:?} dashed"), &entity);
        entity.style.look = CanvasLook::HandDrawn;
        entity.style.roughness = 1.0;
        entity.style.seed = 7;
        entity.style.stroke_style = CanvasStrokeStyle::Solid;
        draw(&format!("{shape:?} by hand"), &entity);
        entity.style.fill = CanvasFill::Solid;
        entity.style.stroke_style = CanvasStrokeStyle::Dotted;
        draw(&format!("{shape:?} by hand, dotted"), &entity);
    }

    let mut line = CanvasEntity::path(&[CanvasPoint::default(), CanvasPoint::new(100.0, 0.0)]);
    line.style.stroke_width = 3.0;
    line.style.start_arrowhead = CanvasArrowhead::Arrow;
    line.style.end_arrowhead = CanvasArrowhead::Arrow;
    line.style.stroke_style = CanvasStrokeStyle::Dotted;
    draw("arrow dotted", &line);
    line.style.look = CanvasLook::HandDrawn;
    line.style.roughness = 1.0;
    line.style.seed = 7;
    line.style.stroke_style = CanvasStrokeStyle::Solid;
    draw("arrow by hand", &line);

    let along: Vec<CanvasPoint> = (0..8)
        .map(|step| CanvasPoint::new(step as f32 * 12.0, (step % 3) as f32 * 8.0))
        .collect();
    let pressures: [fn(usize) -> f32; 2] = [|_| 0.5, |step| 0.1 + step as f32 * 0.1];
    for (name, pressure) in ["mouse", "pen"].into_iter().zip(pressures) {
        let pressed = (0..along.len()).map(pressure).collect();
        let mut stroke = stroke(Uuid::from_u128(1), &along, pressed);
        stroke.style.stroke_width = 6.0;
        draw(name, &stroke);
    }

    let recorded = include_str!("an_old_canvas_looks_as_it_did.txt");
    for (line, held) in looks.lines().zip(recorded.lines()) {
        assert_eq!(line, held, "a canvas saved before looks different");
    }
    let added: Vec<&str> = looks.lines().skip(recorded.lines().count()).collect();
    assert!(added.is_empty(), "to record:\n{}", added.join("\n"));
    assert_eq!(looks.lines().count(), recorded.lines().count());
}
