use super::*;

#[test]
fn raised_text_formulas_readings_and_what_has_only_a_description_are_text() {
    for (body, expected) in [
        (
            "<p>x<sup>2</sup> H<sub>2</sub>O</p>",
            "x<sup>2</sup> H<sub>2</sub>O",
        ),
        ("<p>so <math alttext='x^2'><mi>x</mi></math></p>", "so x^2"),
        (
            "<p>so <math><mi>x</mi><annotation>y</annotation></math></p>",
            "so x",
        ),
        (
            "<p><ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp></ruby>字</p>",
            "漢(かん)字",
        ),
        (
            "<p>a</p><svg><title>A map</title><path d='M0 0'/></svg>",
            "a\n\nA map",
        ),
        ("<p>a</p><svg><path d='M0 0'/></svg>", "a"),
        (
            "<p>a</p><video title='A film'>No films here</video>",
            "a\n\nA film",
        ),
        (
            "<p>a</p><audio src='a.mp3'>Can't play</audio><script>b()</script>",
            "a",
        ),
    ] {
        assert_eq!(markdown(body), expected);
    }
}
