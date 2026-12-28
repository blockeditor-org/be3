use super::*;

#[test]
fn lines_fold_the_deeper_ones_by_indentation() {
    let text = [
        "outer",
        "    inner",
        "        nested",
        "",
        "    inner2",
        "trailing",
        "\tby a tab",
        "    beside it",
        "   ",
    ];
    let lines = Lines::new(text.join("\n").as_bytes(), TextLanguage::PlainText);
    assert_eq!(folds(&lines), [(0, 4), (1, 2), (5, 7)]);
}
