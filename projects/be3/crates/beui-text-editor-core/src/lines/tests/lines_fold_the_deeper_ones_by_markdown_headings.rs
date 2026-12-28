use super::*;

#[test]
fn lines_fold_the_deeper_ones_by_markdown_headings() {
    let text = [
        "# Title",
        "intro",
        "",
        "## A",
        "line a1",
        "    line a2",
        "",
        "### Sub",
        "sub line",
        "",
        "## B",
        "line b",
        "",
        "# Second",
        "last",
        "# Empty",
        "",
        "# Last",
    ];
    let lines = Lines::new(text.join("\n").as_bytes(), TextLanguage::Markdown);
    assert_eq!(folds(&lines), [(0, 11), (3, 8), (7, 8), (10, 11), (13, 14)]);
    let rich = Lines::new(text.join("\n").as_bytes(), TextLanguage::RichText);
    assert_eq!(folds(&rich), []);
}
