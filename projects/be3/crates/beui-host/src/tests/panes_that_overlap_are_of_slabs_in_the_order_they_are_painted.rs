use be_lib_ui_types::effect::EffectPane;
use beui_core::effect_slabs::{Piece, stack};

use super::*;

#[test]
fn panes_that_overlap_are_of_slabs_in_the_order_they_are_painted() {
    let across = |from: f32, to: f32| Rect::from_min_max(Pos2::new(from, 0.0), Pos2::new(to, 9.0));
    let slabs = |panes: &[(&[usize], Rect)], placed: &[(&[usize], Rect)]| {
        let mut panes: Vec<Piece> = (panes.iter())
            .map(|(order, own)| Piece {
                own: *own,
                order: order.to_vec(),
                pane: EffectPane {
                    rect: *own,
                    radii: [0.0; 4],
                    fill: [0; 4],
                    params: [].into(),
                },
                slab: (0, 0, 0),
            })
            .collect();
        let placed = placed.iter().map(|(order, rect)| (order.to_vec(), *rect));
        stack(&mut panes, placed.collect());
        panes.iter().map(|piece| piece.slab).collect::<Vec<_>>()
    };
    let pages: [(&[usize], Rect); 2] =
        [(&[0, 0], across(0.0, 40.0)), (&[0, 1], across(40.0, 80.0))];
    assert_eq!(
        slabs(
            &[(&[0, 2], across(30.0, 60.0)), (&[0, 3], across(10.0, 35.0))],
            &pages
        ),
        [(2, 0, 0), (2, 0, 1)],
        "over the first page only, but over what is over the second too"
    );
    assert_eq!(
        slabs(
            &[(&[0, 2], across(0.0, 40.0)), (&[0, 2, 0], across(0.0, 9.0))],
            &[]
        ),
        [(0, 0, 0); 2],
        "what a pane holds is of its slab"
    );
    let line = across(5.5, 4.5);
    assert_eq!(
        slabs(&[(&[0, 2], across(0.0, 40.0)), (&[0, 2, 0], line)], &pages),
        [(1, 0, 0); 2],
        "however thin it is"
    );
    assert_eq!(
        slabs(
            &[(&[0, 2], across(0.0, 9.0)), (&[0, 3], across(9.0, 40.0))],
            &[]
        ),
        [(0, 0, 0); 2],
        "side by side"
    );
}
