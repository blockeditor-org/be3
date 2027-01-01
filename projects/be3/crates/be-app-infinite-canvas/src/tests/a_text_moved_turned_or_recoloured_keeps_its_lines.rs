use super::*;
use crate::root::text::WrittenText;
use be_sdk_beui::beui::native::wrap_painter;
use be_sdk_beui::beui::{CanvasView, Pos2};
use be_type_infinite_canvas::CanvasColor;
use std::rc::Rc;

#[test]
fn a_text_moved_turned_or_recoloured_keeps_its_lines() {
    let mut note = card();
    note.text = "More words than fit on one line of it, so that there are some".into();
    let words = WrittenText::default();
    let context = be_sdk_beui::context();
    let lines = |note: &CanvasEntity| {
        let mut lines = Vec::new();
        context.run(|context| {
            let painter = wrap_painter(&context.painter());
            let camera = CanvasView::from_corner(Pos2::ZERO, 1.0);
            let (written, _) = words.lines(&painter, note, camera);
            lines = written.into_iter().map(|line| line.layout).collect();
        });
        lines
    };
    let laid = lines(&note);
    assert!(!laid.is_empty());
    let kept = |lines: Vec<Rc<_>>| {
        lines.len() == laid.len()
            && lines
                .iter()
                .zip(&laid)
                .all(|(now, was)| Rc::ptr_eq(now, was))
    };
    note.center_at(CanvasPoint::new(1234.567, -76.543));
    note.turn_to(0.7);
    note.style.opacity = 0.5;
    note.style.stroke_color = CanvasColor::Rgba {
        red: 250,
        green: 0,
        blue: 0,
        alpha: 255,
    };
    assert!(kept(lines(&note)));
    note.set_size(CanvasPoint::new(90.0, 80.0));
    assert!(!kept(lines(&note)), "a narrower one wraps anew");

    let long = vec!["A line"; 1000].join("\n");
    note.text = long.as_str().into();
    let few = lines(&note).len();
    assert!((1..10).contains(&few), "{few} lines in a small box");
    note.set_size(CanvasPoint::new(90.0, 160.0));
    assert!(lines(&note).len() > few, "a higher one shows more of them");
}
