use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::styled::{Frame, List, Text};
use crate::{TextLayout, TextRun, TextScale};

const WORDS: [&str; 21] = [
    "a ",
    "breaking ",
    "line-",
    "x",
    "unbrokenwordthatislongerthanmostofthelines ",
    "and/or ",
    "(of) ",
    "ten,",
    "  ",
    " ",
    "\n",
    "\u{201c}said\u{201d} ",
    "na\u{ef}ve ",
    "3.14",
    "AVATAR To ",
    "fire\u{2014}fly ",
    "co-op [x]",
    "\u{1f600}\u{1f600}",
    "e\u{301}",
    "\u{1f469}\u{200d}\u{1f680}",
    "\u{a0}kept ",
];

type Run = (String, TextStyle);

/// The lines a styled `Text` has, whose own string is empty and whose spans are `runs`: the bytes
/// of each, and where it lies.
fn shown(runs: &[Run], width: f32) -> Vec<LineBox> {
    let runs = runs.to_vec();
    let node = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=Space::None>
                <Frame width={Size::Custom(width)}>
                    <Text @node_ref=&node>
                        <ForEach value={(0..runs.len()).collect::<Vec<_>>()}>|index: usize| {
                            let (text, style) = runs[index].clone();
                            view! {
                                <Span
                                    size={style.size.unwrap()}
                                    weight={style.weight.unwrap()}
                                    family={style.family.unwrap()}
                                    italic={style.italic.unwrap()}
                                >
                                    {text}
                                </Span>
                            }
                        }</ForEach>
                    </Text>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let text = node.get();
    crate::native::with_reactive_scope(harness.document_mut(), || {
        measure_text(text).with_untracked(|laid| laid.as_ref().expect("it is laid out").lines())
    })
}

/// The lines `lay_out_text` says the `Text` of `shown` has.
fn measured(harness: &mut Harness, runs: &[Run], width: f32) -> Vec<LineBox> {
    let scale = TextScale::default();
    let mut all = vec![TextRun::new("", TextStyle::BODY.font(scale))];
    all.extend(
        runs.iter()
            .map(|(text, style)| TextRun::new(text, style.font(scale))),
    );
    let layout = TextLayout {
        line_height: TextSize::Body.line(scale, true),
        ..TextLayout::wrapped(width)
    };
    crate::native::with_reactive_scope(harness.document_mut(), || {
        lay_out_text(&all, layout, 1.0)
            .expect("there are fonts")
            .lines()
    })
}

/// What is left of `runs` from byte `at` on.
fn rest(runs: &[Run], mut at: usize) -> Vec<Run> {
    let mut rest = Vec::new();
    for (text, style) in runs {
        let cut = at.min(text.len());
        at -= cut;
        if cut < text.len() {
            rest.push((text[cut..].to_owned(), *style));
        }
    }
    rest
}

fn assert_same(shown: &[LineBox], measured: &[LineBox], what: &str) {
    let bytes =
        |lines: &[LineBox]| -> Vec<_> { lines.iter().map(|line| line.bytes.clone()).collect() };
    assert_eq!(bytes(shown), bytes(measured), "{what}");
    for (shown, measured) in shown.iter().zip(measured) {
        for (shown, measured) in [
            (shown.rect.top(), measured.rect.top()),
            (shown.rect.bottom(), measured.rect.bottom()),
            (shown.baseline, measured.baseline),
        ] {
            assert!((shown - measured).abs() < 0.01, "{what}");
        }
    }
}

#[test]
fn a_text_of_several_fonts_has_the_lines_measured_for_it_also_from_any_of_them() {
    let _root = crate::reactive::RootScope::new();
    let mut harness = Harness::new(build_node(|| {
        view! {
            <List spacing=Space::None />
        }
    }));
    harness.frame(Vec::new());
    let mut seed: u64 = 11;
    let mut next = move |below: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    for round in 0..60 {
        let mut runs: Vec<Run> = (0..1 + next(12))
            .map(|_| {
                let text = (0..1 + next(8)).map(|_| WORDS[next(WORDS.len())]).collect();
                let sizes = [
                    TextSize::Body,
                    TextSize::Body,
                    TextSize::Small,
                    TextSize::Title,
                ];
                let style = TextStyle::new()
                    .size(sizes[next(sizes.len())])
                    .weight([Weight::Regular, Weight::Bold][next(2)])
                    .family([Family::Sans, Family::Sans, Family::Mono][next(3)])
                    .italic(next(3) == 0);
                (text, style)
            })
            .collect();
        let tabs = round % 4 == 0;
        if tabs {
            let run = next(runs.len());
            runs[run].0.push_str("x\ty ");
        }
        let width = 40.0 + next(400) as f32;
        let whole = measured(&mut harness, &runs, width);
        let what = format!("round {round}, {width} wide: {runs:?}");
        assert_same(&shown(&runs, width), &whole, &what);

        // A line that starts after a tab measures the next one from elsewhere.
        if tabs {
            continue;
        }
        for line in &whole {
            let at = line.bytes.start;
            let part: Vec<_> = measured(&mut harness, &rest(&runs, at), width)
                .into_iter()
                .map(|line| line.bytes.start + at..line.bytes.end + at)
                .collect();
            let left: Vec<_> = whole
                .iter()
                .map(|line| line.bytes.clone())
                .skip_while(|bytes| bytes.start < at)
                .collect();
            assert_eq!(part, left, "from byte {at}, {what}");
        }
        let at = whole[next(whole.len())].bytes.start;
        let part = rest(&runs, at);
        assert_same(
            &shown(&part, width),
            &measured(&mut harness, &part, width),
            &format!("from byte {at}, {what}"),
        );
    }
}
