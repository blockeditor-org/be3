use crate::components::grid::GridProps;
use crate::reactive::Get;
use crate::reactive::create_effect;
use beui_core::current::with_document;
use beui_core::document::Document;
use beui_types::NodeId;

pub(crate) fn grid(props: GridProps) -> NodeId {
    let GridProps {
        columns,
        column_spacing,
        row_spacing,
        children,
    } = props;
    let grid = with_document(Document::create_grid);
    create_effect(move || {
        let columns = columns.get();
        with_document(|document| document.set_grid_columns(grid, columns));
    });
    create_effect(move || {
        let spacing = (column_spacing.get(), row_spacing.get());
        with_document(|document| document.set_grid_spacing(grid, spacing.0, spacing.1));
    });
    children.mount(grid);
    grid.id()
}
