use be_lib_stable_hash::HashMap;

use be_sdk::{AnchorSpace, HostTransform};
use beui_core::accesskit::{NodeId as AccessNodeId, Role};

use super::*;

fn spaced() -> ShownView {
    let mut region = whole(200.0, 60.0);
    region.describe = Some(1);
    region.anchor_space = Some(AnchorSpace {
        to_host: HostTransform {
            origin: Pos2::new(100.0, 100.0),
            scale: Vec2::splat(1.0),
        },
        bounds: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
    });
    region
}

/// What a host holds of a view's tree: each node's role, and which has the focus.
#[derive(Default)]
struct Held {
    roles: HashMap<AccessNodeId, Role>,
    focus: Option<AccessNodeId>,
}

impl Held {
    /// The role of what has the focus once `frame` said what changed.
    fn focus(&mut self, frame: &Frame) -> Option<Role> {
        if let Some(description) = &frame.description {
            let tree = &description.tree;
            self.roles
                .extend(tree.nodes.iter().map(|(id, node)| (*id, node.role())));
            self.focus = Some(tree.focus);
        }
        self.roles.get(&self.focus?).copied()
    }
}

#[test]
fn a_field_focused_in_a_views_popover_is_its_anchored_views_focus() {
    let _root = RootScope::new();
    let open = create_signal(false);
    let mut surface = launched(
        &EditorHost::default(),
        Windowed::new(move |_| {
            view! {
                <styled::Button label="Join" open={open}>|_handle: styled::PopupHandle|
                    <styled::TextInput
                        value={create_signal(String::new())}
                        focused=true
                        label="Password"
                    />
                </styled::Button>
            }
        }),
    );
    let shown = spaced();
    one(&mut surface, &shown);
    open.set(true);
    let frame = one(&mut surface, &shown);
    let [layer] = frame.anchored.as_slice() else {
        panic!("the open popover is one layer: {:?}", frame.anchored);
    };
    let popover = anchored_shown(&shown, layer);
    let (mut popovers, mut mains) = (Held::default(), Held::default());
    for _ in 0..3 {
        let framed = one_anchored(&mut surface, &popover);
        let main = one(&mut surface, &shown);
        assert_eq!(
            popovers.focus(&framed),
            Some(Role::TextInput),
            "the field stays the popover's focus in frames where it does not change"
        );
        assert_ne!(
            mains.focus(&main),
            Some(Role::TextInput),
            "the view the popover escapes from does not claim its focus"
        );
    }
}
