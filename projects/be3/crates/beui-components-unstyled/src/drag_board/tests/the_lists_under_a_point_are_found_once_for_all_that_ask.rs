use super::*;

/// Every bar of a dock asks at each move whether another holds the pointer.
#[test]
fn the_lists_under_a_point_are_found_once_for_all_that_ask() {
    let fixture = Fixture::new();
    let board = Rc::new(fixture.board);
    let lists: Vec<NodeRef> = {
        let flat = &fixture.flat;
        (0..20_u32)
            .map(|at| {
                let node = NodeId::new(at + 1, 0);
                let row = rect(0.0, at as f32 * 30.0, 100.0, 30.0);
                flat.rects.borrow_mut().insert(node, (row, 0));
                fixture.scope.run(|| {
                    let list = NodeRef::new();
                    list.fill(node);
                    board.add_list(list, Rc::new(|_| true));
                    list
                })
            })
            .collect()
    };
    let asked = |pos: Pos2| -> Vec<usize> {
        let point = at_point(pos);
        let over = |list: &NodeRef| board.over_another_list(*list, point);
        let free = lists.iter().enumerate().filter(|(_, list)| !over(list));
        free.map(|(at, _)| at).collect()
    };
    assert_eq!(asked(pos2(10.0, 100.0)), [3], "only the one under it");
    assert_eq!(fixture.flat.looks.replace(0), 20);
    assert_eq!(asked(pos2(10.0, 130.0)), [4], "at the next point");
    assert_eq!(fixture.flat.looks.replace(0), 20);
    assert_eq!(asked(pos2(500.0, 0.0)).len(), 20, "over none");
}
