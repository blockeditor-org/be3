use super::*;

#[test]
fn on_e_paper_work_on_a_canvas_is_drawn_once_whatever_order_it_lands_in() {
    on_e_paper_in_the_orders_of(1..=3, work_on_a_canvas);
}
