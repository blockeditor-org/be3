use super::*;
use beui_view::drag::{Carry, CarryScrolls};

#[test]
fn a_carry_that_scrolls_only_lists_scrolls_where_one_takes_it() {
    let fixture = Fixture::new();
    let (page, tabs) = (rect(0.0, 0.0, 200.0, 200.0), rect(200.0, 0.0, 200.0, 200.0));
    fixture.scroller("page", page, 1);
    fixture.scroller("tabs", tabs, 1);
    let of_the_page = fixture.node(rect(0.0, 0.0, 200.0, 400.0), 2);
    let of_the_tabs = fixture.node(tabs, 2);
    let Fixture {
        board, log, scope, ..
    } = fixture;
    let board = Rc::new(board);
    scope.run(|| {
        board.add_list(of_the_page, Rc::new(|payload| payload.is::<String>()));
        board.add_list(of_the_tabs, Rc::new(|payload| payload.is::<u32>()));
    });
    board.lift(
        Carry::new(1_u32).scrolls(CarryScrolls::Lists),
        at_point(pos2(100.0, 100.0)),
    );
    let order = |_| (vec![1], WindowId::MAIN);
    Driver::track(&*board, at_point(pos2(100.0, 190.0)), &order);
    assert_eq!(
        log.take(),
        Vec::<String>::new(),
        "the page's list takes others"
    );
    Driver::track(&*board, at_point(pos2(300.0, 190.0)), &order);
    assert_eq!(log.take().len(), 1, "the tabs scroll to where it may land");
}
