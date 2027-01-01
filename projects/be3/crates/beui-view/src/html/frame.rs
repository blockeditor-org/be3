use crate::components::frame::FrameProps;
use crate::reactive::Get;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::ReadSignal;
use crate::reactive::create_binding;
use crate::types::Corners;
use crate::types::Direction;
use crate::types::Extent;
use crate::types::InsetSides;
use crate::types::Sides;
use crate::types::Vec2;
use beui_core_html::css;
use beui_core_html::document::{
    append, create, create_reaching, set_attribute, set_insets, set_slot_style, set_style,
};
use beui_core_html::insets::Role;
use beui_types::insets::FrameInsets;

use super::bind;

/// Sets how long the frame is in its parent: on its slot where it `reaches` past that, which is
/// shorter than the frame by what it takes there.
fn bind_extent(
    frame: NodeId,
    extent: Prop<Extent>,
    direction: Direction,
    reaches: Option<ReadSignal<Sides>>,
) {
    let [size, min, max] = match direction {
        Direction::Horizontal => ["width", "min-width", "max-width"],
        Direction::Vertical => ["height", "min-height", "max-height"],
    };
    let Some(taken) = reaches else {
        return bind(extent, move |extent| {
            let length = css::extent(extent, 0.0);
            set_style(frame, size, length.size);
            set_style(frame, min, length.min);
            set_style(frame, max, length.max);
        });
    };
    create_binding(move || {
        let taken = direction.main(taken.get().amount());
        let length = css::extent(extent.get(), taken);
        set_slot_style(frame, size, length.size);
        set_slot_style(frame, min, length.min);
        set_slot_style(frame, max, length.max);
    });
}

/// How wide a box of the shape `ratio` is at the least height of `height`.
fn shaped_width(height: Extent, ratio: Option<f32>) -> Option<f32> {
    Some(height.min? * ratio.filter(|ratio| *ratio > 0.0)?)
}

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
    // A page draws no effects.
    drop(effect);
    let reaches = !matches!(takes_insets, Prop::Static(InsetSides::NONE));
    let frame = match reaches {
        true => create_reaching("Frame", "div"),
        false => create("Frame", "div"),
    };
    let taken = reaches.then(|| {
        let (taken, take) = beui_core_html::insets::take(frame, on_insets);
        bind(takes_insets, take);
        create_binding(move || {
            let taken = taken.get();
            let margin = (taken != Sides::ZERO).then(|| css::sides(-taken));
            set_style(frame, "margin", margin);
        });
        taken
    });
    // Collapsed, it leaves the layout altogether: no size, and no gap in a list.
    bind(collapsed, move |collapsed| {
        let display = match collapsed {
            true => "none",
            false => "grid",
        };
        set_style(frame, "display", Some(display.to_owned()));
    });
    bind(inert, move |hidden| {
        set_attribute(frame, "inert", hidden.then(String::new));
    });
    set_style(
        frame,
        "grid-template",
        Some("minmax(0, 1fr) / minmax(0, 1fr)".to_owned()),
    );
    if let Some(child) = children {
        append(frame, child);
    }
    // A box of a shape is as wide as its least height asks for, past its place on both sides.
    let shaped = !matches!(aspect_ratio, Prop::Static(None));
    let width = match shaped {
        true => Prop::dynamic(move || {
            let width = width.get();
            match shaped_width(height.get(), aspect_ratio.get()) {
                Some(least) => width.min(width.min.unwrap_or(0.0).max(least)),
                None => width,
            }
        }),
        false => width,
    };
    if shaped && taken.is_none() {
        create_binding(move || {
            let least = shaped_width(height.get(), aspect_ratio.get()).map(css::px);
            let margin = least.map(|least| format!("min(0px, calc((100% - {least}) / 2))"));
            set_style(frame, "margin-inline", margin);
        });
    }
    bind_extent(frame, width, Direction::Horizontal, taken);
    bind_extent(frame, height, Direction::Vertical, taken);
    bind(aspect_ratio, move |ratio| {
        set_style(frame, "aspect-ratio", ratio.map(css::number));
    });
    create_binding(move || {
        let insets = FrameInsets {
            padding: padding.get(),
            takes: takes_insets.get(),
            surface,
            width: width.get(),
            height: height.get(),
        };
        set_insets(frame, Role::Frame(insets));
    });
    bind(padding, move |padding| {
        set_style(
            frame,
            "padding",
            (padding != Sides::ZERO).then(|| css::sides(padding)),
        );
    });
    bind(align, move |align| {
        set_style(
            frame,
            "justify-items",
            Some(css::align(align.horizontal).to_owned()),
        );
        set_style(
            frame,
            "align-items",
            Some(css::align(align.vertical).to_owned()),
        );
    });
    bind(fill, move |fill| {
        set_style(
            frame,
            "background-color",
            (!fill.is_clear()).then(|| css::color(fill)),
        );
    });
    bind(radius, move |radius| {
        set_style(
            frame,
            "border-radius",
            (radius != Corners::ZERO).then(|| css::corners(radius)),
        );
    });
    bind(outline, move |outline| {
        let (line, offset) = outline.map(css::outline).unzip();
        set_style(frame, "outline", line);
        set_style(frame, "outline-offset", offset);
    });
    if !matches!(translate, Prop::Static(Vec2::ZERO)) {
        beui_core_html::measure::set_moves(frame);
    }
    create_binding(move || {
        let (translate, rotate) = (translate.get(), rotate.get());
        let mut transform = Vec::new();
        if translate != Vec2::ZERO {
            transform.push(format!(
                "translate({}, {})",
                css::px(translate.x),
                css::px(translate.y)
            ));
        }
        if rotate != 0.0 {
            transform.push(format!("rotate({}rad)", css::number(rotate)));
        }
        set_style(
            frame,
            "transform",
            (!transform.is_empty()).then(|| transform.join(" ")),
        );
    });
    bind(opacity, move |opacity| {
        set_style(
            frame,
            "opacity",
            (opacity < 1.0).then(|| css::number(opacity.max(0.0))),
        );
    });
    if !matches!(palette, Prop::Static(None)) {
        bind(palette, move |palette| {
            set_attribute(
                frame,
                beui_core_html::colors::PALETTE,
                palette.map(|palette| palette.css_name()),
            );
        });
    }
    bind(fade_edges, move |fade| {
        let mask = css::fade(fade);
        let layers = mask
            .as_ref()
            .map_or(0, |mask| mask.matches("linear-gradient").count());
        set_style(frame, "mask-image", mask.clone());
        set_style(frame, "-webkit-mask-image", mask);
        set_style(
            frame,
            "mask-composite",
            (layers > 1).then(|| "intersect".to_owned()),
        );
    });
    bind(clip, move |clip| {
        set_style(frame, "overflow", clip.then(|| "clip".to_owned()));
    });
    bind(raised, move |raised| {
        set_style(frame, "position", raised.then(|| "relative".to_owned()));
        set_style(frame, "z-index", raised.then(|| "1".to_owned()));
    });
    frame
}
