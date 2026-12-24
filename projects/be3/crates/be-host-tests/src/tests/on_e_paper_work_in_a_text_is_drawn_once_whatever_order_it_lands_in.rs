use super::*;

#[test]
fn on_e_paper_work_in_a_text_is_drawn_once_whatever_order_it_lands_in() {
    on_e_paper_in_the_orders_of(1..=3, work_in_a_text);
}
