use super::*;
use beui_view::drag::Carry;

struct Asks(Rc<Board>, Rc<Log>);

impl Drop for Asks {
    fn drop(&mut self) {
        self.1.push(format!("carrying {}", self.0.cancel()));
    }
}

#[test]
fn a_payload_may_ask_the_board_that_forgets_it() {
    let fixture = Fixture::new();
    let board = Rc::new(fixture.board);
    let mut carry = Carry::new(1_u32);
    carry.payload = Rc::new(Asks(Rc::clone(&board), Rc::clone(&fixture.log)));
    board.lift(carry, at_point(pos2(10.0, 10.0)));
    Driver::forget(&*board);
    assert!(!board.carrying());
    assert_eq!(fixture.log.take(), ["carrying false"]);
}
