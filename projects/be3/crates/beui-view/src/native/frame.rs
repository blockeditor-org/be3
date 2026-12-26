use crate::components::frame::FrameProps;
use crate::reactive::Get;
use crate::reactive::Prop;
use crate::reactive::create_binding;
use beui_core::base::frame::FrameNode;
use beui_core::base::frame::FrameStyle;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_core::node::NodeOf;
use beui_types::{InsetSides, NodeId, Vec2};

fn bind<T: Clone + 'static>(
    frame: NodeOf<FrameNode>,
    prop: Prop<T>,
    set: fn(&mut Document, NodeOf<FrameNode>, T),
) {
    match prop {
        Prop::Static(value) => with_document(|document| set(document, frame, value)),
        Prop::Dynamic(read) => {
            create_binding(move || {
                let value = read.get();
                with_document(|document| set(document, frame, value));
            });
        }
    }
}

pub(crate) fn frame(props: FrameProps) -> NodeId {
    let FrameProps {
        width,
        height,
        aspect_ratio,
        padding,
        align,
        fill,
        glass,
        behind,
        radius,
        outline,
        translate,
        rotate,
        opacity,
        fade_edges,
        raised,
        collapsed,
        accessibility_hidden,
        takes_insets,
        on_insets,
        surface,
        children,
    } = props;
    let frame = with_document(|document| {
        let frame = document.create_frame();
        document.set_frame_child(frame, children);
        document.set_frame_surface(frame, surface);
        frame
    });
    bind(frame, width, Document::set_frame_width);
    bind(frame, height, Document::set_frame_height);
    bind(frame, aspect_ratio, Document::set_frame_aspect_ratio);
    bind(frame, padding, Document::set_frame_padding);
    bind(frame, align, Document::set_frame_align);
    if !matches!(translate, Prop::Static(Vec2::ZERO)) {
        bind(frame, translate, Document::set_frame_translate);
    }
    bind(frame, rotate, Document::set_frame_rotate);
    bind(frame, opacity, Document::set_frame_opacity);
    bind(frame, fade_edges, Document::set_frame_fade_edges);
    bind(frame, collapsed, Document::set_frame_collapsed);
    bind(
        frame,
        accessibility_hidden,
        Document::set_frame_accessibility_hidden,
    );
    if !matches!(raised, Prop::Static(false)) {
        create_binding(move || {
            let raised = raised.get();
            with_document(|document| document.set_raised(frame.id(), raised));
        });
    }
    if !matches!(takes_insets, Prop::Static(InsetSides::NONE)) {
        create_binding(move || {
            let takes = takes_insets.get();
            with_document(|document| document.set_frame_takes_insets(frame, takes, on_insets));
        });
    }
    create_binding(move || {
        let style = FrameStyle {
            fill: fill.get(),
            glass: glass.get(),
            behind: behind.get(),
            radius: radius.get(),
            outline: outline.get(),
        };
        with_document(|document| document.set_frame_style(frame, style));
    });
    frame.id()
}
