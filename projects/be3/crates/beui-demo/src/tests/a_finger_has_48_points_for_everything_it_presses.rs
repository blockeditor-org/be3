use beui::accesskit::{Action, Role};

use super::*;
use be_lib_stable_hash::HashMap;

const LEAST: f32 = 48.0;
/// A tool of a bar has as much across the bar, and along it goes halfway to the next one.
const TOOL: f32 = 32.0;
/// A row of a tree, of which a person wants many in view, touches the next one.
const TREE_ROW: f32 = 44.0;

#[test]
fn a_finger_has_48_points_for_everything_it_presses() {
    let mut small = Vec::new();
    for page in crate::STYLED_PAGES {
        let mut test = shown(Vec2::new(390.0, 6000.0), page);
        let heights = test.finger_heights();
        let view = test.document().accessibility_view();
        let view = view.expect("an accessibility tree");
        let mut least = HashMap::default();
        let mut waiting = vec![(view.root(), LEAST)];
        while let Some((id, around)) = waiting.pop() {
            let Some(node) = view.get(&id) else {
                continue;
            };
            let within = match node.role() {
                // As tall as the line of text it is in: the lines beside it leave no more.
                Role::Link | Role::MultilineTextInput => 0.0,
                // A dock's tabs go halfway to what is beside them too.
                Role::Toolbar | Role::Tab => around.min(TOOL),
                Role::Tree => around.min(TREE_ROW),
                _ => around,
            };
            least.insert(id, within);
            waiting.extend(node.children().iter().map(|child| (*child, within)));
        }
        for (pressed, height) in heights {
            let id = view.id_of(pressed);
            let Some(node) = view.get(&id) else {
                continue;
            };
            if height + 1.0 < least.get(&id).copied().unwrap_or(LEAST)
                && node.supports_action(Action::Click)
            {
                small.push(format!(
                    "{}: {:?} {:?} {:?} has {height} points",
                    page.title(),
                    node.role(),
                    node.label(),
                    node.author_id(),
                ));
            }
        }
    }
    assert!(small.is_empty(), "\n{}", small.join("\n"));
}
