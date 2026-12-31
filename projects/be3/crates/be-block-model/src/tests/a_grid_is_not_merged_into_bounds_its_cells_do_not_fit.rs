use super::*;

/// Theirs is of smaller cells, as another build has the field: its bounds would make ours larger than
/// a grid may be.
#[test]
fn a_grid_is_not_merged_into_bounds_its_cells_do_not_fit() {
    fn cells<T: crate::Cell>(bounds: Bounds) -> crate::Cells {
        let grid = Grid::<T>::new(bounds);
        match crate::field::Field::write(&grid, ObjectId::ROOT, 0, &mut Vec::new()) {
            crate::Value::Grid(cells) => cells,
            _ => unreachable!("a grid is written as one"),
        }
    }
    let held = Bounds::new(0, 0, 2, 2);
    let (base, ours) = (cells::<[u8; 4]>(held), cells::<[u8; 4]>(held));
    let theirs = cells::<[u8; 1]>(Bounds::new(0, 0, 8000, 8000));
    let mut conflicts = crate::merge::Conflicts::default();
    let merged = crate::Cells::merge(&base, &ours, &theirs, &mut conflicts);
    assert_eq!((merged, conflicts.count), (ours, 1));
}
