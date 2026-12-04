use super::*;

/// A program whose document shows a view, and which says, each time it is asked, that something
/// is cut off in that view's window.
struct Counting {
    shown: Windowed,
    windows: Rc<RefCell<Vec<(ViewRef, beui::WindowId)>>>,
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
        let mut found: Vec<_> = self
            .windows
            .borrow()
            .iter()
            .map(|(_, window)| (*window, "a label is cut off".to_owned()))
            .collect();
        found.push((beui::WindowId::next(), "in no view's window".to_owned()));
        found
    }
}

#[test]
fn a_described_view_finds_what_overflows_only_when_the_host_asks() {
    let _root = RootScope::new();
    let wanted = Rc::new(Cell::new(false));
    let seen = Rc::clone(&wanted);
    let asked = Rc::new(Cell::new(0));
    let shown = Windowed::new(|_| {
        view! {
            <styled::Button variant=styled::ButtonVariant::Primary label="Save" />
        }
    })
    .reporting()
    .hooked(move |context| {
        seen.set(seen.get() || context.drive().overflows_wanted() || context.drive().automated());
    });
    let windows = Rc::clone(
        shown
            .reported
            .as_ref()
            .expect("the program reports its windows"),
    );
    let mut surface = launched(
        &EditorHost::default(),
        Counting {
            shown,
            windows,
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
    assert_eq!(
        surface.overflows(described.id()),
        vec!["a label is cut off".to_owned()],
        "the host's ask for paintings finds what is out of bounds in that view's window, and only \
         there"
    );
    assert_eq!(asked.get(), 1);
}
