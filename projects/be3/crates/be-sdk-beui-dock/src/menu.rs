use std::cell::RefCell;
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use be_sdk_api as api;
use be_sdk_api::shell_types::{ActionOf, DockedTab};
use be_sdk_api::{ChildDocks, ChildId, DockTabPath, KeyChord, MenuEntry, MenuPin, ViewState};
use beui::Rect;
use beui::dock::use_dock_tab;
use beui::icons::Glyph;
use beui::native::try_with_document;
use beui::reactive::*;
use beui::styled::*;

#[derive(Clone, PartialEq)]
enum Shape {
    Command {
        id: String,
        glyph: Option<Glyph>,
        check: Option<bool>,
        shortcut: Option<KeyChord>,
        danger: bool,
        pin: MenuPin,
    },
    Submenu {
        id: String,
        label: String,
        glyph: Option<Glyph>,
        entries: Vec<Shape>,
    },
    Separator,
}

struct Mirrored {
    label: OwnedSignal<String>,
    enabled: OwnedSignal<bool>,
    why: OwnedSignal<String>,
    checked: OwnedSignal<bool>,
    marked: OwnedSignal<bool>,
}

/// Runs the action named of what something shown has a menu of, with where in the host the control
/// pressed to run it is, if one was.
pub type RunAction = Rc<dyn Fn(ActionOf, String, Option<Rect>)>;

/// Where in the host the control pressed to run the action that is running is, if one was.
fn run_by_in_host() -> Option<Rect> {
    let Control { rect, window, .. } = run_by()?;
    let space = try_with_document(|document| document.layer_space(window)).flatten();
    Some(space.map_or(rect, |space| space.to_host.rect(rect)))
}

/// The menu of something shown, as nodes of the menus of whoever shows it, whose actions run
/// there.
pub struct MenuMirror {
    run: RunAction,
    commands: HashMap<String, Mirrored>,
    shape: Option<(Option<ActionOf>, Vec<Shape>)>,
}

impl MenuMirror {
    pub fn new(run: RunAction) -> Self {
        Self {
            run,
            commands: HashMap::default(),
            shape: None,
        }
    }

    /// The nodes of the menu `view` says `of` has, if they are others than it last gave.
    pub fn update(&mut self, of: Option<ActionOf>, view: &ViewState) -> Option<Vec<MenuNode>> {
        let shape = match of {
            Some(_) => self.shape_of(&view.menu, &view.actions),
            None => Vec::new(),
        };
        let shape = (of, shape);
        if self.shape.as_ref() == Some(&shape) {
            return None;
        }
        let nodes = match &shape.0 {
            Some(of) => self.nodes(of, &shape.1),
            None => Vec::new(),
        };
        self.shape = Some(shape);
        Some(nodes)
    }

    fn shape_of(&mut self, entries: &[MenuEntry], actions: &[api::Action]) -> Vec<Shape> {
        entries
            .iter()
            .filter_map(|entry| match entry {
                MenuEntry::Action(named) => {
                    let action = actions.iter().find(|action| action.id == named.id)?;
                    let mirrored =
                        self.commands
                            .entry(action.id.clone())
                            .or_insert_with(|| Mirrored {
                                label: OwnedSignal::new(String::new()),
                                enabled: OwnedSignal::new(false),
                                why: OwnedSignal::new(String::new()),
                                checked: OwnedSignal::new(false),
                                marked: OwnedSignal::new(false),
                            });
                    let label = named.label.as_ref().unwrap_or(&action.label);
                    mirrored.label.handle().set(label.clone());
                    mirrored.enabled.handle().set(action.enabled);
                    mirrored.why.handle().set(action.why.clone());
                    mirrored.checked.handle().set(action.checked == Some(true));
                    mirrored.marked.handle().set(action.marked);
                    Some(Shape::Command {
                        id: action.id.clone(),
                        glyph: beui::icons::named(&action.glyph),
                        check: action.checked.map(|_| named.radio),
                        shortcut: action.shortcut,
                        danger: named.danger,
                        pin: named.pin,
                    })
                }
                MenuEntry::Submenu(submenu) => Some(Shape::Submenu {
                    id: submenu.id.clone(),
                    label: submenu.label.clone(),
                    glyph: beui::icons::named(&submenu.glyph),
                    entries: self.shape_of(&submenu.entries, actions),
                }),
                MenuEntry::Separator => Some(Shape::Separator),
            })
            .collect()
    }

    fn nodes(&self, of: &ActionOf, shape: &[Shape]) -> Vec<MenuNode> {
        shape
            .iter()
            .filter_map(|shape| match shape {
                Shape::Command {
                    id,
                    glyph,
                    check,
                    shortcut,
                    danger,
                    pin,
                } => {
                    let mirrored = self.commands.get(id)?;
                    let (label, enabled, checked) = (
                        mirrored.label.handle(),
                        mirrored.enabled.handle(),
                        mirrored.checked.handle(),
                    );
                    let run = Rc::clone(&self.run);
                    let (of, picked) = (of.clone(), id.clone());
                    // A child's menu shows in the frame of the view placing it, which may offer an
                    // action of the same name (both have File details). One child's shows there
                    // at a time, so its name needs no id of the child's.
                    let named = match &of {
                        ActionOf::Child(_) => format!("child.{id}"),
                        ActionOf::DockTab(_) => id.clone(),
                    };
                    let mut action = Action::new(named, label, move || {
                        run(of.clone(), picked.clone(), run_by_in_host());
                    })
                    .glyph(*glyph)
                    .enabled(enabled)
                    .why(mirrored.why.handle())
                    .marked(mirrored.marked.handle());
                    action = match check {
                        None => action,
                        Some(false) => action.checked(checked),
                        Some(true) => action.radio(checked),
                    };
                    if let Some(shortcut) = shortcut {
                        action = action.shortcut(Chord::from(*shortcut));
                    }
                    if *danger {
                        action = action.danger();
                    }
                    action = match pin {
                        MenuPin::None => action,
                        MenuPin::Icon => action.pin(Pin::Icon),
                        MenuPin::Label => action.pin(Pin::Label),
                    };
                    Some(MenuNode::action(&action.detached()))
                }
                Shape::Submenu {
                    id,
                    label,
                    glyph,
                    entries,
                } => Some(MenuNode::submenu(
                    id.clone(),
                    label.clone(),
                    *glyph,
                    self.nodes(of, entries),
                )),
                Shape::Separator => Some(MenuNode::Separator),
            })
            .collect()
    }
}

/// The menu of the tab `shown` of a child's dock, as the child declares it. What is picked goes on
/// in that tab (a name to be typed there), so the tab takes the keyboard, which the row or the menu
/// it was picked in had.
pub fn tab_menu(
    docks: Rc<RefCell<ChildDocks>>,
    heard: Trigger,
    run: RunAction,
    shown: Option<(ChildId, DockTabPath)>,
) -> Memo<Vec<MenuNode>> {
    let nodes = create_signal(Vec::<MenuNode>::new());
    let tab = use_dock_tab();
    let run: RunAction = Rc::new(move |of, id, anchor| {
        if let Some(tab) = tab {
            tab.take_keyboard();
        }
        run(of, id, anchor);
    });
    let mirror = RefCell::new(MenuMirror::new(run));
    create_effect(move || {
        heard.track();
        let Some((child, path)) = shown.clone() else {
            return;
        };
        let view = untrack(|| docks.borrow().declared(child))
            .and_then(|declaration| declaration.tab(&path).map(|tab| tab.view.clone()))
            .unwrap_or_default();
        let of = ActionOf::DockTab(DockedTab { child, tab: path });
        let updated = mirror.borrow_mut().update(Some(of), &view);
        if let Some(updated) = updated {
            untrack(|| nodes.set(updated));
        }
    });
    create_memo(move || nodes.get())
}
