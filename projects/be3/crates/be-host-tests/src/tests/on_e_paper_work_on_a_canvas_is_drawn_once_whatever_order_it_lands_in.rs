use super::*;

/// Each seed's schedule steps the apps and hands on what they send in an order of its own.
#[test]
fn on_e_paper_work_on_a_canvas_is_drawn_once_whatever_order_it_lands_in() {
    for seed in 1..=6 {
        eprintln!("seed {seed}");
        let mut host = epaper(Some(seed));
        work_on_a_canvas(&mut host);
        host.close();
    }
}
