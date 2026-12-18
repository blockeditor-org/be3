use crate::contract::{Active, Backend};
use crate::reactive::Child;
use crate::reactive::Children;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
use crate::types::Track;
pub use crate::types::tree::GridCell;

/// Cells in shared columns, filled row by row; each row is as tall as its tallest cell.
/// For forms and property panels whose labels share a width: a list of rows is a `List`
/// or a `VirtualList`.
#[component]
pub fn Grid(
    columns: Prop<Vec<Track>>,
    #[prop(default = 0.0)] column_spacing: Prop<f32>,
    #[prop(default = 0.0)] row_spacing: Prop<f32>,
    children: Children<GridCell>,
) -> NodeId {
    Active::grid(GridProps {
        columns,
        column_spacing,
        row_spacing,
        children,
    })
}

/// What a core is handed to build a [`Grid`].
pub(crate) struct GridProps {
    pub(crate) columns: Prop<Vec<Track>>,
    pub(crate) column_spacing: Prop<f32>,
    pub(crate) row_spacing: Prop<f32>,
    pub(crate) children: Children<GridCell>,
}

#[component]
pub fn GridCell(#[prop(default = 1)] span: Prop<usize>, children: Child) -> GridCell {
    GridCell {
        node: children,
        data: span,
    }
}
