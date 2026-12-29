use crate::components::frame::FrameProps;
use crate::native::reactive::bind_prop;
use crate::reactive::Get;
use crate::reactive::Prop;
use crate::reactive::create_binding;
use beui_core::base::frame::FrameStyle;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::{InsetSides, NodeId, Vec2};

pub(crate) fn frame(props: FrameProps) -> NodeId {
    let FrameProps {
        width,
        height,
        aspect_ratio,
        padding,
        align,
        fill,
        effect,
        radius,
        outline,
        translate,
        rotate,
        opacity,
        palette,
        fade_edges,
        clip,
        raised,
        collapsed,
        inert,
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
    bind_prop(frame, width, Document::set_frame_width);
    bind_prop(frame, height, Document::set_frame_height);
    bind_prop(frame, aspect_ratio, Document::set_frame_aspect_ratio);
    bind_prop(frame, padding, Document::set_frame_padding);
    bind_prop(frame, align, Document::set_frame_align);
    if !matches!(translate, Prop::Static(Vec2::ZERO)) {
        bind_prop(frame, translate, Document::set_frame_translate);
    }
    bind_prop(frame, rotate, Document::set_frame_rotate);
    bind_prop(frame, opacity, Document::set_frame_opacity);
    bind_prop(frame, fade_edges, Document::set_frame_fade_edges);
    bind_prop(frame, clip, Document::set_frame_clip);
    bind_prop(frame, collapsed, Document::set_frame_collapsed);
    bind_prop(frame, inert, Document::set_frame_inert);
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
            effect: effect.get(),
            radius: radius.get(),
            outline: outline.get(),
        };
        let palette = palette.get();
        with_document(|document| {
            document.set_frame_style(frame, style);
            document.set_frame_palette(frame, palette);
        });
    });
    frame.id()
}
