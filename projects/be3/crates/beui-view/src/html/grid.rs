use crate::components::grid::GridProps;
use crate::reactive::Get;
use crate::reactive::NodeId;
use crate::reactive::create_binding;
use beui_core_html::css;
use beui_core_html::document::{create, set_insets, set_style};
use beui_core_html::insets::Role;
use beui_core_html::tree::{GridKind, host};

pub(crate) fn grid(props: GridProps) -> NodeId {
    let GridProps {
        columns,
        column_spacing,
        row_spacing,
        children,
    } = props;
    let grid = create("Grid", "div");
    set_style(grid, "display", Some("grid".to_owned()));
    set_style(grid, "align-content", Some("start".to_owned()));
    create_binding(move || {
        let columns = columns.get();
        set_style(grid, "grid-template-columns", Some(css::tracks(&columns)));
        set_insets(grid, Role::Grid(columns.len().max(1)));
    });
    create_binding(move || {
        let (column, row) = (column_spacing.get(), row_spacing.get());
        set_style(grid, "column-gap", (column != 0.0).then(|| css::px(column)));
        set_style(grid, "row-gap", (row != 0.0).then(|| css::px(row)));
    });
    children.mount(host::<GridKind>(grid));
    grid
}
