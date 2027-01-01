use super::*;

#[test]
fn what_depends_on_itself_is_a_loop() {
    let mut sheets = Sheets::sample();
    sheets.put(at(SCRATCH, 0, 0), "=A2 + 1");
    sheets.put(at(SCRATCH, 0, 1), "=A3");
    sheets.put(at(SCRATCH, 0, 2), "=IF(FALSE, A1, 1)");
    sheets.put(at(SCRATCH, 1, 0), "=A1 * 2");
    sheets.put(at(SCRATCH, 1, 1), "=IFERROR(A1, 7)");
    for row in [2, 0, 1] {
        assert_eq!(sheets.value(at(SCRATCH, 0, row)), Value::Error(Error::Loop));
    }
    assert_eq!(sheets.told(at(SCRATCH, 1, 0)), "#LOOP");
    assert_eq!(sheets.told(at(SCRATCH, 1, 1)), "7");
    assert_eq!(
        sheets.result(at(SCRATCH, 2, 0), "C1"),
        Value::Error(Error::Loop)
    );
    assert_eq!(
        sheets.result(at(SCRATCH, 2, 0), "SUM(C)"),
        Value::Error(Error::Loop)
    );
    sheets.put(at(SCRATCH, 0, 2), "1");
    assert_eq!(sheets.told(at(SCRATCH, 0, 0)), "2");
    assert_eq!(sheets.told(at(SCRATCH, 1, 1)), "2");
}
