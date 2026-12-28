use beui::Overflow;
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::{Setup, Waker};
use be_lib_window_system::platform::PlatformHandle;
use beui::primitives::{Span, Text};
use beui::reactive::*;
use beui::styled::*;
use beui::unstyled::TextAreaState;
use beui::{Input, PointerButton, Pos2, Vec2, pos2};
use beui_host::native::Document;
use beui_host::native::Incoming;
use beui_host::native::build;
use beui_host::native::enter;
use beui_host::native::testing::{Screen, Showing};
use beui_runner::Runner;
use beui_runner::renderer::Loaded;
use beui_text_editor_core::{Document as _, TextBuffer, TextLanguage};

const VIEWPORT: Vec2 = Vec2::new(1000.0, 800.0);
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
const WARMUP: usize = 5;
const PARAGRAPH: &str = "A text node lays out on one line unless it wraps, and a line that does \
    not fit can end in an ellipsis instead of spilling out of its frame. Spans give colour, size \
    and font to the parts of one text, and a change to one of them shapes only that one again. ";

struct Bare;

impl PlatformHandle for Bare {}

struct Bench {
    runner: Runner,
}

impl Bench {
    fn new(document: Document) -> Self {
        let mut runner = Runner::new(beui_host::native::context(), Box::new(Showing(document)))
            .main_window(MainWindow {
                size: VIEWPORT,
                ..MainWindow::default()
            });
        runner
            .start(
                Loaded {
                    renderer: Box::new(Screen(VIEWPORT)),
                    fonts: None,
                },
                Setup::new(Waker::new(|| {})),
            )
            .expect("a screen without a gpu always starts");
        runner.context().clock().stop();
        Self { runner }
    }

    fn frame(&mut self, inputs: Vec<Input>) -> Duration {
        self.runner.context().clock().advance(FRAME_INTERVAL);
        for input in inputs {
            self.runner.push(Incoming::points(input));
        }
        let started = Instant::now();
        self.runner.frame(&mut Bare, SafeArea::default());
        let took = started.elapsed();
        if let Some(failure) = self.runner.failure() {
            panic!("the bench panicked: {failure}");
        }
        took
    }

    fn update(&mut self, change: impl FnOnce()) {
        let program: &mut dyn Any = self.runner.program_mut();
        let Showing(document) = program.downcast_mut().expect("the bench shows a document");
        enter(document, change);
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Input::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Input::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
            }]);
        }
    }
}

fn writer<T: 'static>() -> Rc<RefCell<Option<Signal<T>>>> {
    Rc::new(RefCell::new(None))
}

fn taken<T: Clone>(slot: &Rc<RefCell<Option<T>>>) -> T {
    slot.borrow().clone().expect("the document was built")
}

struct Report {
    name: &'static str,
    first: Duration,
    frames: Vec<Duration>,
}

impl Report {
    fn print(mut self) {
        self.frames.sort();
        let count = self.frames.len();
        let total: Duration = self.frames.iter().sum();
        let at = |share: f64| self.frames[((count - 1) as f64 * share) as usize];
        be_tool_bench::time(&format!("{}.first", self.name), self.first);
        be_tool_bench::time(&format!("{}.median", self.name), at(0.5));
        be_tool_bench::time(&format!("{}.p90", self.name), at(0.9));
        println!(
            "{:<24} first {:>9.1?}  mean {:>9.1?}  median {:>9.1?}  p90 {:>9.1?}  ({count} frames)",
            self.name,
            self.first,
            total / count as u32,
            at(0.5),
            at(0.9),
        );
    }
}

fn measure(
    name: &'static str,
    frames: usize,
    document: Document,
    prepare: impl FnOnce(&mut Bench),
    mut step: impl FnMut(&mut Bench, usize) -> Vec<Input>,
    check: impl FnOnce(),
) -> Report {
    let mut bench = Bench::new(document);
    let first = bench.frame(Vec::new());
    prepare(&mut bench);
    for index in 0..WARMUP {
        let events = step(&mut bench, index);
        bench.frame(events);
    }
    let timed = (WARMUP..WARMUP + frames)
        .map(|index| {
            let events = step(&mut bench, index);
            bench.frame(events)
        })
        .collect();
    check();
    Report {
        name,
        first,
        frames: timed,
    }
}

fn resize_paragraphs(frames: usize) -> Report {
    let width = writer::<f32>();
    let document = build({
        let width = width.clone();
        move || {
            let read = create_signal(VIEWPORT.x);
            *width.borrow_mut() = Some(read);
            let text = PARAGRAPH.repeat(4);
            view! {
                <Root>
                    <Frame width={move || Length::Size(Size::Custom(read.get()))}>
                        <List spacing=Space::Md>
                            <ForEach value={(0..20).collect::<Vec<usize>>()}>|_: usize| {
                                let text = text.clone(); view! {
                                    <Text>{text}</Text>
                                }
                            }</ForEach>
                        </List>
                    </Frame>
                </Root>
            }
        }
    });
    let width = taken(&width);
    measure(
        "resize-paragraphs",
        frames,
        document,
        |_| {},
        move |bench, index| {
            let next = 300.0 + (index * 37 % 700) as f32;
            bench.update(|| width.set(next));
            Vec::new()
        },
        || {},
    )
}

fn resize_labels(frames: usize) -> Report {
    let width = writer::<f32>();
    let document = build({
        let width = width.clone();
        move || {
            let read = create_signal(VIEWPORT.x);
            *width.borrow_mut() = Some(read);
            view! {
                <Root>
                    <Frame width={move || Length::Size(Size::Custom(read.get()))}>
                        <List spacing=Space::None>
                            <ForEach value={(0..2000).collect::<Vec<usize>>()}>|index: usize|
                                <Text overflow=Overflow::Ellipsis>
                                    {format!("label number {index}")}
                                </Text>
                            </ForEach>
                        </List>
                    </Frame>
                </Root>
            }
        }
    });
    let width = taken(&width);
    measure(
        "resize-labels",
        frames,
        document,
        |_| {},
        move |bench, index| {
            let next = 100.0 + (index * 37 % 900) as f32;
            bench.update(|| width.set(next));
            Vec::new()
        },
        || {},
    )
}

fn edit_plain_paragraph(frames: usize) -> Report {
    let content = writer::<String>();
    let document = build({
        let content = content.clone();
        move || {
            let read = create_signal(PARAGRAPH.repeat(40));
            *content.borrow_mut() = Some(read);
            view! {
                <Root>
                    <Text>{read}</Text>
                </Root>
            }
        }
    });
    let content = taken(&content);
    measure(
        "edit-plain-paragraph",
        frames,
        document,
        |_| {},
        move |bench, index| {
            let mut text = PARAGRAPH.repeat(40);
            let at = (index * 997) % (text.len() / 2) * 2;
            let at = (at..text.len())
                .find(|at| text.is_char_boundary(*at))
                .unwrap_or(0);
            text.insert_str(at, "edit ");
            bench.update(|| content.set(text));
            Vec::new()
        },
        || {},
    )
}

fn edit_one_span(frames: usize) -> Report {
    let words = writer::<Vec<String>>();
    let count = PARAGRAPH.split_inclusive(' ').count() * 40;
    let initial: Vec<String> = PARAGRAPH
        .split_inclusive(' ')
        .cycle()
        .take(count)
        .map(str::to_owned)
        .collect();
    let document = build({
        let words = words.clone();
        let initial = initial.clone();
        move || {
            let read = create_signal(initial.clone());
            *words.borrow_mut() = Some(read);
            let keys = (0..initial.len()).collect::<Vec<usize>>();
            view! {
                <Root>
                    <Text>
                        <ForEach value={keys}>|index: usize| {
                            let word = create_memo(move || {
                                read.get().get(index).cloned().unwrap_or_default()
                            });
                            view! {
                                <Span>{word}</Span>
                            }
                        }</ForEach>
                    </Text>
                </Root>
            }
        }
    });
    let words = taken(&words);
    measure(
        "edit-one-span",
        frames,
        document,
        |_| {},
        move |bench, index| {
            let mut next = initial.clone();
            next[(index * 997) % count] = format!("edit{index} ");
            bench.update(|| words.set(next));
            Vec::new()
        },
        || {},
    )
}

fn markdown(lines: usize) -> String {
    let mut text = String::new();
    for line in 0..lines {
        let row = match line % 8 {
            0 => format!("# Heading {line}"),
            1 => format!("Some **bold** and *italic* words on line {line}, with `code` inside."),
            2 => format!("- [ ] a task on line {line}"),
            3 => format!("- a point that runs on for a while so that it wraps on line {line}"),
            4 => String::new(),
            5 => format!("A plain sentence on line {line} that says nothing much at all."),
            6 => format!("> a quote on line {line}"),
            _ => format!("    indented code {line}"),
        };
        text.push_str(&row);
        text.push('\n');
    }
    text
}

/// Some Rust, a megabyte of it or more.
fn rust() -> String {
    let mut text = String::new();
    for item in 0.. {
        if text.len() >= 1 << 20 {
            break;
        }
        text.push_str(&format!(
            "/// What item {item} does.\nimpl Item{item} {{\n    \
             pub fn of(&self, at: usize) -> Option<&str> {{\n        \
             // Every {item}th is \"named\".\n        \
             match at % {item} {{\n            \
             0 => Some(\"zero {item}\"),\n            \
             _ => None,\n        }}\n    }}\n}}\n\n"
        ));
    }
    text
}

fn type_in_text_area(
    name: &'static str,
    frames: usize,
    text: String,
    language: TextLanguage,
) -> Report {
    let held: Rc<RefCell<Option<TextAreaState>>> = Rc::default();
    let document = build({
        let held = held.clone();
        move || {
            let buffer = TextBuffer::new(text.as_bytes());
            buffer.set_language(language);
            let state = TextAreaState::new(Arc::new(buffer));
            *held.borrow_mut() = Some(state);
            view! {
                <Root>
                    <TextArea state={state} />
                </Root>
            }
        }
    });
    let state = taken(&held);
    let before = state.bytes().len();
    measure(
        name,
        frames,
        document,
        |bench| bench.click(pos2(300.0, 60.0)),
        |_, index| {
            let letter = match index % 6 {
                5 => ' ',
                step => char::from(b'a' + step as u8),
            };
            vec![Input::Text(letter.to_string())]
        },
        move || {
            assert_eq!(
                state.bytes().len(),
                before + WARMUP + frames,
                "every frame typed one letter into the text area"
            );
        },
    )
}

fn type_in_a_note(frames: usize) -> Report {
    let text = markdown(3000);
    type_in_text_area("type-in-text-area", frames, text, TextLanguage::Markdown)
}

fn type_in_a_long_note(frames: usize) -> Report {
    let text = markdown(30_000);
    type_in_text_area("type-in-long-note", frames, text, TextLanguage::Markdown)
}

fn type_in_long_rust(frames: usize) -> Report {
    type_in_text_area("type-in-long-rust", frames, rust(), TextLanguage::Rust)
}

fn scroll_a_long_note(frames: usize) -> Report {
    let text = markdown(30_000);
    let document = build(move || {
        let state = TextAreaState::new(Arc::new(TextBuffer::new(text.as_bytes())));
        view! {
            <Root>
                <TextArea state={state} />
            </Root>
        }
    });
    measure(
        "scroll-long-note",
        frames,
        document,
        |bench| bench.click(pos2(300.0, 60.0)),
        |_, _| {
            let step = Vec2::new(0.0, -40.0);
            vec![Input::Scroll(beui::ScrollDelta::Pixels(step))]
        },
        || {},
    )
}

type Scenario = (&'static str, fn(usize) -> Report);

const SCENARIOS: [Scenario; 8] = [
    ("resize-paragraphs", resize_paragraphs),
    ("resize-labels", resize_labels),
    ("edit-plain-paragraph", edit_plain_paragraph),
    ("edit-one-span", edit_one_span),
    ("type-in-text-area", type_in_a_note),
    ("type-in-long-note", type_in_a_long_note),
    ("type-in-long-rust", type_in_long_rust),
    ("scroll-long-note", scroll_a_long_note),
];

fn main() {
    let mut frames = 200;
    let mut only = Vec::new();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--frames" => {
                frames = arguments
                    .next()
                    .and_then(|count| count.parse().ok())
                    .expect("--frames takes a count");
            }
            name => only.push(name.to_owned()),
        }
    }
    for (name, run) in SCENARIOS {
        if only.is_empty() || only.iter().any(|wanted| name.contains(wanted.as_str())) {
            run(frames).print();
        }
    }
}
