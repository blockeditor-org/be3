use super::*;

/// Every face of frosted glass shows what is behind it softened: its edges are no clearer than its
/// middle, and of no other colour, where all there is behind is one.
#[test]
fn a_frosted_edge_is_as_frosted_as_the_face_beside_it() {
    let behind = [70, 110, 60, 255];
    let bar = pane(40.0, 20.0, 176.0, 40.0, frosted());
    let drawn = bench().drawn(|_, _| behind, &[slab(vec![bar])]);
    let face = at(&drawn, 128, 40);
    // Between the light along its upper edge and its lower side, which is not as bright.
    for y in 23..=61 {
        let edge = at(&drawn, 128, y);
        for (edge, face) in edge.into_iter().zip(face) {
            assert!(edge.abs_diff(face) < 40, "at {y}: {edge} by {face}");
        }
        assert!(edge[1] > edge[2], "at {y} it is still green: {edge:?}");
    }
}
