use super::*;

#[test]
fn today_is_worked_out_again_the_next_day() {
    let mut sheets = Sheets::sample();
    let day = sheets.today;
    sheets.put(at(SCRATCH, 0, 0), "=TODAY() + 1");
    sheets.put(at(SCRATCH, 0, 1), "=1 + 1");
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "2026-02-04");
    assert_eq!(sheets.told(at(SCRATCH, 0, 1)), "2");
    assert_eq!(sheets.book.set_today(day + 1), [at(SCRATCH, 0, 0)]);
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "2026-02-05");
    assert_eq!(sheets.book.set_today(day + 1), []);
}
