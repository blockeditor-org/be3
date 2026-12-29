use super::*;

#[test]
fn a_frame_clips_what_sticks_out_of_it_by_its_round_corners() {
    let mut test = alone(WIDE, Page::Layering);
    reveal(&mut test, "demo.layering.clip");
    test.snapshot("a_frame_clips_what_sticks_out_of_it_by_its_round_corners");
}
