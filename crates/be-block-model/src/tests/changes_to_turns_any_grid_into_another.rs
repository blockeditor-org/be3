use super::*;

fn grid(cases: &mut Cases) -> Grid<[u8; 2]> {
    let bounds = Bounds::new(
        cases.below(5) as i32 - 2,
        cases.below(5) as i32 - 2,
        cases.below(4) as u32,
        cases.below(4) as u32,
    );
    let mut grid = Grid::new(bounds);
    for (x, y) in bounds.points() {
        if cases.chance(2) {
            grid.set(x, y, [cases.below(3) as u8, cases.below(3) as u8]);
        }
    }
    grid
}

/// Any document whose grid holds any other cells, in the same bounds or others, reads as
/// holding them once the changes `changes_to` gives are applied.
#[test]
fn changes_to_turns_any_grid_into_another() {
    let mut cases = Cases(0xd1b5_4a32_d192_ed03);
    for _ in 0..300 {
        let document = Document::new(&Everything {
            pixels: grid(&mut cases),
            ..Everything::default()
        });
        let pixels = match cases.chance(3) {
            true => {
                let mut same = document.root().pixels;
                for (x, y) in same.bounds().points() {
                    if cases.chance(3) {
                        same.set(x, y, [cases.below(3) as u8, 9]);
                    }
                }
                same
            }
            false => grid(&mut cases),
        };
        let wanted = Document::new(&Everything {
            pixels,
            ..Everything::default()
        });
        assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
    }
}
