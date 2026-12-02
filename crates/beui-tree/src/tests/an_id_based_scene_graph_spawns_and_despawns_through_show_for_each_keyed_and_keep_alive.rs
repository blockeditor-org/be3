//! An id-based tree, as an ECS scene graph is: children are plain entity ids, the world owns
//! every entity's name and children, and an entity is despawned when the scope that spawned
//! it goes.

use super::*;
use crate::reactive::{Build, KeepAlive, KeptKey, Keyed, ReadSignal};

struct Entity {
    name: String,
    children: ChildList<EntityId>,
    alive: bool,
}

thread_local! {
    static WORLD: RefCell<Vec<Entity>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct EntityId(usize);

impl EntityId {
    fn spawn() -> EntityId {
        let id = WORLD.with(|world| {
            let mut world = world.borrow_mut();
            world.push(Entity {
                name: String::new(),
                children: ChildList::default(),
                alive: true,
            });
            EntityId(world.len() - 1)
        });
        on_cleanup(move || id.with(|entity| entity.alive = false));
        id
    }

    fn with<R>(self, f: impl FnOnce(&mut Entity) -> R) -> R {
        WORLD.with(|world| f(&mut world.borrow_mut()[self.0]))
    }

    /// The entity and what it holds, as `name(child child)`, its id when it has no name.
    fn describe(self) -> String {
        flush();
        let (name, children) = self.with(|entity| {
            (
                entity.name.clone(),
                entity.children.iter().copied().collect::<Vec<_>>(),
            )
        });
        let children: Vec<String> = children.into_iter().map(EntityId::describe).collect();
        match children.is_empty() {
            true => name,
            false => format!("{name}({})", children.join(" ")),
        }
    }
}

fn alive() -> usize {
    WORLD.with(|world| world.borrow().iter().filter(|entity| entity.alive).count())
}

impl ChildValue for EntityId {}

crate::child_type!(EntityId);

impl SlotChild for EntityId {
    type Stored = EntityId;
    type Node = EntityId;

    fn store(self) -> EntityId {
        self
    }

    fn node(stored: &EntityId) -> EntityId {
        *stored
    }
}

struct EntityHost(EntityId);

impl SlotHost<EntityId> for EntityHost {
    fn append(&self, stored: EntityId) {
        self.0.with(|entity| entity.children.push(stored));
    }

    fn open(&self) -> SlotId {
        self.0.with(|entity| entity.children.open())
    }

    fn fill(&self, slot: SlotId, items: Vec<EntityId>) {
        self.0.with(|entity| entity.children.fill(slot, items));
    }
}

impl IntoSlotHost<EntityId> for EntityHost {
    fn into_slot_host(self) -> Rc<dyn SlotHost<EntityId>> {
        Rc::new(self)
    }
}

#[component]
fn Node(name: Prop<String>, children: Children<EntityId>) -> EntityId {
    let id = EntityId::spawn();
    create_binding(move || {
        let name = name.get();
        id.with(|entity| entity.name = name);
    });
    children.mount(EntityHost(id));
    id
}

/// Shows a kept entity through an entity of its own whose one child follows the prop.
#[component]
fn Kept<K>(key: K, #[prop(children)] content: Build<EntityId>) -> EntityId
where
    K: KeptKey,
{
    crate::keep::kept(key.into_any_key(), content, |shown| {
        let anchor = EntityId::spawn();
        create_binding(move || {
            let shown = shown.get();
            anchor.with(|entity| {
                entity.children = ChildList::default();
                if let Some(shown) = shown {
                    entity.children.push(shown);
                }
            });
        });
        anchor
    })
}

#[test]
fn an_id_based_scene_graph_spawns_and_despawns_through_show_for_each_keyed_and_keep_alive() {
    let _root = ::beui_reactive::RootScope::new();
    WORLD.with(|world| world.borrow_mut().clear());
    let scope = Scope::new();
    let lit = create_signal(false);
    let trees = create_signal(vec![1_u32, 2]);
    let held = create_signal(Some((7_u32, "sword")));
    let in_tower = create_signal(true);
    let in_cave = create_memo(move || !in_tower.get());
    let scene = scope.run(|| {
        view! {
            <KeepAlive>
                <Node name="scene">
                    <Show value={lit}>
                        <Node name="lamp" />
                    </Show>
                    <ForEach value={trees}>|tree: u32|
                        <Node name={format!("tree{tree}")} />
                    </ForEach>
                    <Keyed value={held} fallback=() key={|(id, _): &(u32, &'static str)| *id}>|item: ReadSignal<(u32, &'static str)>|
                        <Node name={create_memo(move || item.get().1.to_owned())} />
                    </Keyed>
                    <Node name="tower">
                        <Show value={in_tower}>
                            <Kept>|| <Node name="dragon" /></Kept>
                        </Show>
                    </Node>
                    <Node name="cave">
                        <Show value={in_cave}>
                            <Kept>|| <Node name="dragon" /></Kept>
                        </Show>
                    </Node>
                </Node>
            </KeepAlive>
        }
    });
    assert_eq!(
        scene.describe(),
        "scene(tree1 tree2 sword tower((dragon)) cave)"
    );
    let spawned = alive();

    lit.set(true);
    trees.set(vec![2, 3]);
    held.set(Some((7, "blade")));
    assert_eq!(
        scene.describe(),
        "scene(lamp tree2 tree3 blade tower((dragon)) cave)",
        "a `Show` fills its place, a `ForEach` follows its items and a `Keyed` entity its value"
    );
    assert_eq!(alive(), spawned + 1, "tree1 left, the lamp and tree3 came");

    in_tower.set(false);
    assert_eq!(
        scene.describe(),
        "scene(lamp tree2 tree3 blade tower cave((dragon)))",
        "the kept dragon moved from the tower to the cave"
    );
    held.set(None);
    flush();
    assert_eq!(
        alive(),
        spawned,
        "the blade despawned; the dragon moved, not respawned"
    );

    drop(scope);
    assert_eq!(alive(), 0, "everything despawns with the scene's scope");
}
