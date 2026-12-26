use super::*;

#[test]
fn a_run_after_a_stop_numbers_edits_above_any_lost() {
    let mut numbering = Numbering::default();
    assert_eq!([1, 2, 3].map(|taken| numbering.number(taken)), [1, 2, 3]);
    numbering.give_up(3);
    assert_eq!(numbering.number(0), 3);
    // Five more were made, of which the stop left two.
    let mut numbering = numbering.next_run(2);
    let run = 1 << 32;
    assert_eq!(
        [0, 1, 2, 3, 4].map(|taken| numbering.number(taken)),
        [3, 4, 5, run + 1, run + 2]
    );
    // Those lost count for none given.
    for (number, taken) in [(0, 0), (3, 0), (4, 1), (8, 2), (run, 2), (run + 2, 4)] {
        assert_eq!(numbering.taken(number), taken, "through {number}");
    }
    numbering.give_up(1);
    assert_eq!(
        [0, 1, 2].map(|taken| numbering.number(taken)),
        [4, 5, run + 1]
    );
    numbering.give_up(2);
    assert_eq!(
        [0, 1].map(|taken| numbering.number(taken)),
        [run + 1, run + 2]
    );
    // Stopped twice with nothing typed between, and with all of them gone.
    let mut numbering = numbering.next_run(1).next_run(1);
    assert_eq!(
        [1, 2].map(|taken| numbering.number(taken)),
        [run + 2, (3 << 32) + 1]
    );
    numbering.give_up(1);
    assert_eq!(
        [0, 1].map(|taken| numbering.number(taken)),
        [run + 2, (3 << 32) + 1]
    );
}
