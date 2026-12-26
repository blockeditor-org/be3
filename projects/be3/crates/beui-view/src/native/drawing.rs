use crate::components::drawing::DrawingProps;
use std::rc::Rc;

use crate::painter::Painter;
use crate::reactive::Get;
use crate::reactive::create_effect;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

pub(crate) fn drawing(props: DrawingProps) -> NodeId {
    let DrawingProps { draw, size } = props;
    let drawing = with_document(Document::create_drawing);
    create_effect(move || {
        let draw = draw.get();
        let draw: beui_core::base::drawing::Draw =
            Rc::new(move |painter, rect| draw(&Painter::of(painter), rect));
        with_document(|document| document.set_drawing(drawing, draw));
    });
    create_effect(move || {
        let size = size.get();
        with_document(|document| document.set_drawing_size(drawing, size));
    });
    drawing.id()
}
