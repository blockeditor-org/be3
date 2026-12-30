use beui_view::escape::beui_html::elements as html;
use beui_view::escape::{Escape, html_escape};
use beui_view::reactive::*;
use beui_view::types::Color;

use crate::theme::use_theme;

/// Has the browser draw the bars of the scrolls in `children` in the theme's colours.
#[component]
pub(crate) fn BarColors(children: Child) -> NodeId {
    let thumb = use_theme().scroll_thumb;
    let bars = move || {
        let (thumb, track) = (
            Escape::color(thumb.get()),
            Escape::color(Color::TRANSPARENT),
        );
        Some(format!("{thumb} {track}"))
    };
    let styles = vec![("scrollbar-color", Prop::dynamic(bars))];
    view! {
        <Styled styles>{children}</Styled>
    }
}

/// The colours of the browser's own field in `children`.
#[component]
pub(crate) fn FieldColors(children: Child) -> NodeId {
    let theme = use_theme();
    let colors = [
        ("color", theme.text),
        ("caret-color", theme.accent),
        ("--beui-placeholder", theme.text_muted),
        ("--beui-selection", theme.selection),
    ];
    let styles: Vec<_> = colors
        .into_iter()
        .map(|(property, color)| {
            let color = Prop::dynamic(move || Some(Escape::color(color.get())));
            (property, color)
        })
        .collect();
    view! {
        <Styled styles>{children}</Styled>
    }
}

#[component]
fn Styled(styles: Vec<(&'static str, Prop<Option<String>>)>, children: Child) -> NodeId {
    html_escape(move |escape| {
        escape.style("display", "grid".to_owned());
        escape.style(
            "grid-template",
            "minmax(0, 1fr) / minmax(0, 1fr)".to_owned(),
        );
        for (property, value) in styles {
            escape.style(property, value);
        }
        let children = escape.embed(children);
        view! {
            <html::Div>{children}</html::Div>
        }
    })
}
