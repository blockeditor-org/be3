use super::*;

/// A program whose document shows a view, and which counts how often it is asked what overflows.
struct Counting {
    shown: Windowed,
    document: Rc<RefCell<Option<Document>>>,
    asked: Rc<Cell<u32>>,
}

impl Program for Counting {
    fn setup(&mut self, setup: &Setup) {
        self.shown.setup(setup);
    }

    fn update(&mut self, context: &Context, rect: Rect) {
        self.shown.update(context, rect);
    }

    fn overflows(&self) -> Vec<(beui::WindowId, String)> {
        self.asked.set(self.asked.get() + 1);
        self.document
            .borrow()
            .as_ref()
            .map(Document::window_overflows)
            .unwrap_or_default()
    }
}

#[test]
fn a_described_view_finds_what_overflows_only_when_the_host_asks() {
    let _root = RootScope::new();
    let wanted = Rc::new(Cell::new(false));
    let seen = Rc::clone(&wanted);
    let document: Rc<RefCell<Option<Document>>> = Rc::default();
    let asked = Rc::new(Cell::new(0));
    let mut surface = launched(
        &EditorHost::default(),
        Counting {
            shown: Windowed::new(|_| {
                view! {
                    <styled::Button variant=styled::ButtonVariant::Primary label="Save" />
                }
            })
            .sharing(&document)
            .hooked(move |context| {
                seen.set(seen.get() || context.wants_overflows() || context.automated());
            }),
            document,
            asked: Rc::clone(&asked),
        },
    );
    let mut described = region(vec2(100.0, 60.0), vec2(10.0, 20.0), [90, 40]);
    described.describe = Some(1);
    for _ in 0..3 {
        one(&mut surface, &described);
    }
    assert!(
        !wanted.get(),
        "a described view's frames are not a driver's: they look for nothing out of bounds, which a \
         screen reader does not read"
    );
    assert_eq!(asked.get(), 0);
    assert_eq!(surface.overflows(described.id()), Vec::<String>::new());
    assert_eq!(
        asked.get(),
        1,
        "the host's ask for paintings finds them then"
    );
}
