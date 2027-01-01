use super::*;

#[test]
fn a_line_holds_its_bytes_and_is_as_high_as_the_fonts_on_it() {
    let (small, large) = (FontId::proportional(16.0), FontId::monospace(24.0));
    let lay_out = |runs: &[TextRun], layout| lay_out_text(runs, layout).expect("there are fonts");
    let alone = |text, font| lay_out(&[TextRun::new(text, font)], TextLayout::DEFAULT);
    let word = alone("five", small).size().x + alone("teen", large).size().x;
    let block = lay_out(
        &[
            TextRun::new("one\ntwo ", small),
            TextRun::new("three\n", small),
            TextRun::new("four five", small),
            TextRun::new("teen six", large),
        ],
        TextLayout::wrapped(word),
    );
    let lines = block.line_boxes();
    let shown: Vec<&str> = lines
        .iter()
        .map(|line| &block.text()[line.bytes.clone()])
        .collect();
    assert_eq!(shown, ["one", "two three", "four ", "fiveteen ", "six"]);

    let [small, large] = [small, large].map(|font| {
        let line = alone("x", font).line_boxes().remove(0);
        (line.baseline, line.rect.height() - line.baseline)
    });
    let both = (small.0.max(large.0), small.1.max(large.1));
    let mut top = 0.0;
    for (line, (above, below)) in lines.iter().zip([small, small, small, both, both]) {
        assert_eq!(line.rect.top(), top, "{line:?}");
        assert_eq!(line.baseline, top + above, "{line:?}");
        assert_eq!(line.rect.height(), above + below, "{line:?}");
        top += above + below;
    }
    assert_eq!(block.size().y, top);
    assert_eq!(block.size().x, word, "the widest line is the word of two runs");
}
