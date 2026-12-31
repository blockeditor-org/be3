use super::*;

/// The two of a field that changed its cells between builds are compared like any others.
#[test]
fn a_grid_whose_cells_are_of_another_size_counts_as_blank() {
    fn cells<T: crate::Cell>(value: T) -> crate::Cells {
        let mut grid = Grid::new(Bounds::new(0, 0, 2, 1));
        grid.set(1, 0, value);
        match crate::field::Field::write(&grid, ObjectId::ROOT, 0, &mut Vec::new()) {
            crate::Value::Grid(cells) => cells,
            _ => unreachable!("a grid is written as one"),
        }
    }
    let (one, four) = (cells([7_u8]), cells([1_u8, 2, 3, 4]));
    let unlike: Vec<_> = one.unlike(&four).collect();
    assert_eq!(unlike, [(1, 0, &[7][..], &[0][..])]);
    let unlike: Vec<_> = four.unlike(&one).collect();
    assert_eq!(unlike, [(1, 0, &[1, 2, 3, 4][..], &[0; 4][..])]);
}
