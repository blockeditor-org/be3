//! What stands below the columns of a grid, one figure worked out from all its rows each.

use std::fmt::Display;

use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::Direction;

use super::head::HeadButton;
use super::{GridKey, Sheet};

/// What stands below a column.
#[derive(Clone, Debug, PartialEq)]
pub struct GridTotal {
    /// What is worked out, such as a sum.
    pub name: String,
    /// Whether it is what one expects there, so that its name need not be shown.
    pub is_usual: bool,
    pub text: String,
    /// Why it comes to nothing.
    pub wrong: Option<String>,
}

/// What a grid has below its columns.
pub struct GridTotals<C: 'static> {
    /// Whether anything stands there.
    pub shown: Memo<bool>,
    pub of: Func<C, Option<GridTotal>>,
}

impl<C> Clone for GridTotals<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for GridTotals<C> {}

/// What the face of what stands below a column is drawn from.
pub struct GridTotalHandle {
    pub test_id: String,
    pub total: Memo<Option<GridTotal>>,
    pub width: Memo<f32>,
}

/// The totals, a row at the foot of what shows of the grid. A press on one asks for its menu.
#[component]
pub(super) fn Totals<R, C>(sheet: Sheet<R, C>) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let cells = view! {
        <List direction=Direction::Horizontal spacing={sheet.metrics.line}>
            {sheet.face.corner.call()}
            <ForEach value={sheet.selection.columns}>|column: C|
                <Total sheet column />
            </ForEach>
        </List>
    };
    sheet.face.row.call(cells)
}

#[component]
fn Total<R, C>(sheet: Sheet<R, C>, column: C) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let totals = sheet.source.totals;
    let total = create_memo(move || totals.and_then(|totals| totals.of.call(column)));
    let label = create_memo(move || {
        let name = sheet.source.column.call(column).name;
        total.with(|total| match total {
            Some(total) => format!("{} of {name}: {}", total.name, total.text),
            None => format!("Total of {name}"),
        })
    });
    let width = create_memo(move || {
        let place = sheet.selection.column_at(column);
        let width = place.map_or(0.0, |place| sheet.width(place));
        (width - sheet.metrics.line).max(0.0)
    });
    let button = NodeRef::new();
    create_effect(move || {
        if sheet.total_menu.get() == Some(column) {
            sheet.total_at.set(Some(button));
        }
    });
    view! {
        <HeadButton
            @node_ref=&button
            @test_id={sheet.part(format_args!("total-menu.{column}"))}
            label
            description={move || total.with(|total| total.as_ref()?.wrong.clone())}
            on_click={move || sheet.total_menu.set(Some(column))}
        >
            {sheet.face.total.call(GridTotalHandle {
                test_id: sheet.part(format_args!("total.{column}")),
                total,
                width,
            })}
        </HeadButton>
    }
}
