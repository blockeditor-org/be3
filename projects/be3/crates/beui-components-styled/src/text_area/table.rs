use beui_components_unstyled::TextLineHandle;
use beui_text_editor_core::TableRow;
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Color, Extent, Sides};

use super::RULE_WIDTH;
use crate::theme::use_theme;

#[component]
pub(super) fn TableFill(line: TextLineHandle) -> NodeId {
    let fill = use_theme().surface;
    let left = line.left;
    let table = line.table;
    let span = create_memo(move || {
        let table = table.get()?;
        let first = table.edges.first()?.0;
        let last = table.edges.last()?.0;
        Some((
            left.get() + first,
            last - first,
            table.row == TableRow::Header,
        ))
    });
    let padding =
        create_memo(move || Sides::new(span.get().map_or(0.0, |span| span.0), 0.0, 0.0, 0.0));
    let width = create_memo(move || Extent::px(span.get().map_or(0.0, |span| span.1)));
    let color = create_memo(move || match span.get().is_some_and(|span| span.2) {
        true => fill.get(),
        false => Color::TRANSPARENT,
    });
    view! {
        <Frame padding align={Align2::new(Align::Start, Align::Stretch)}>
            <Frame width fill=color />
        </Frame>
    }
}

#[component]
pub(super) fn TableLines(line: TextLineHandle) -> NodeId {
    let color = use_theme().border;
    let left = line.left;
    let table = line.table;
    let edges = create_memo(move || {
        let left = left.get();
        table.get().map_or_else(Vec::new, |table| {
            table
                .edges
                .iter()
                .filter(|(_, drawn)| *drawn)
                .map(|(edge, _)| (left + edge).to_bits())
                .collect::<Vec<u32>>()
        })
    });
    let span = create_memo(move || {
        let table = table.get()?;
        let first = table.edges.first()?.0;
        let last = table.edges.last()?.0;
        Some((
            left.get() + first,
            last - first + RULE_WIDTH,
            table.row == TableRow::Header,
        ))
    });
    let padding =
        create_memo(move || Sides::new(span.get().map_or(0.0, |span| span.0), 0.0, 0.0, 0.0));
    let width = create_memo(move || Extent::px(span.get().map_or(0.0, |span| span.1)));
    let top = create_memo(move || match span.get().is_some_and(|span| span.2) {
        true => color.get(),
        false => Color::TRANSPARENT,
    });
    let bottom = create_memo(move || match span.get() {
        Some(_) => color.get(),
        None => Color::TRANSPARENT,
    });
    view! {
        <Layers>
            <Layers>
                <ForEach value={edges}>|edge: u32|
                    <Frame
                        padding={Sides::new(f32::from_bits(edge), 0.0, 0.0, 0.0)}
                        align={Align2::new(Align::Start, Align::Stretch)}
                    >
                        <Frame width={Extent::px(RULE_WIDTH)} fill=color />
                    </Frame>
                </ForEach>
            </Layers>
            <Frame padding align={Align2::new(Align::Start, Align::Start)}>
                <Frame width height={Extent::px(RULE_WIDTH)} fill=top />
            </Frame>
            <Frame padding align={Align2::new(Align::Start, Align::End)}>
                <Frame width height={Extent::px(RULE_WIDTH)} fill=bottom />
            </Frame>
        </Layers>
    }
}
