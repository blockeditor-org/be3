//! Drop sites and the carry that chooses among their places: a lifted item is offered to
//! every site that accepts it, each gives the places it could land (a `DragSpec`), and each
//! point chooses the closest of them all; a release commits the chosen place to its site.
//! Nothing is written before the release: a site draws what is chosen from its `over`.

use be_lib_motion::Velocity;
use std::any::{Any, TypeId};
use std::rc::Rc;

use beui_view::drag::{
    CandidateId, Carry, CarryId, CarryScrolls, DragFrame, DragPoint, DragSpec, Evaluation, STICKY,
    evaluate,
};
use beui_view::reactive::{
    Get, NodeId, OwnedTrigger, Set, Trigger, input_time, on_cleanup, tracking,
};
use beui_view::types::input::PointerId;
use beui_view::types::{Rect, WindowId};

use super::{Board, Watch};

pub(crate) type Erased = Rc<dyn Any>;

/// A place in a site, as the board holds it: the site and what dropping there means.
pub(crate) type Placed = (u64, Erased);

/// Whether a site takes a payload, its type erased.
pub(crate) type Accepts = Rc<dyn Fn(&dyn Any) -> bool>;

/// How a site places a payload it takes, its types erased.
pub(crate) type SpecOf = Rc<dyn Fn(&dyn Any) -> DragSpec<Erased>>;

/// A site as the board keeps it, with its types erased.
pub(crate) struct Site {
    pub(crate) id: u64,
    pub(crate) accepts: Accepts,
    pub(crate) spec: SpecOf,
    pub(crate) over: Rc<dyn Fn(Option<Erased>)>,
    pub(crate) commit: Rc<dyn Fn(Erased, Erased)>,
}

/// The carry a lift starts: its payload, the places each accepting site gave at the lift,
/// the last frame and how fast the pointer moves.
pub(crate) struct Placing {
    pub(crate) id: CarryId,
    pub(crate) carry: Carry,
    /// Each accepting site's places, kept apart so a site that goes takes its own with it.
    specs: Vec<(u64, DragSpec<Placed>)>,
    /// The closest of them all, evaluated at each point.
    spec: DragSpec<Placed>,
    frame: DragFrame,
    chosen: Option<Placed>,
    /// The site over and the place chosen in it, last told: a site hears again only when
    /// that changes.
    told: Option<(u64, Option<CandidateId>)>,
    velocity: Velocity,
    last: Option<DragPoint>,
    /// The labelled place a keyboard step last aimed at, by its id and label: the one of
    /// several sharing an id (a `custom` site's stops, whose labels must each be its own) the
    /// carry is at, and where `retrack` aims again once what is under it has moved.
    aimed: Option<(CandidateId, String)>,
    /// The pointer that lifted it: only it moves and releases the carry.
    pub(crate) pointer: PointerId,
    /// Where it was lifted: where its press began.
    lifted: DragPoint,
    /// The last window it was in that holds a place for it, else the one it was lifted in.
    home: WindowId,
}

/// How a carry ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// Let go of, where the place chosen takes it.
    Dropped,
    /// Taken by something outside the document, which it left.
    Taken,
    /// Taken as `Taken`, by what opens it as a tab (`CarriedTab`).
    Opened,
    PutDown,
}

fn closest_of(specs: &[(u64, DragSpec<Placed>)]) -> DragSpec<Placed> {
    DragSpec::Closest {
        of: specs.iter().map(|(_, spec)| spec.clone()).collect(),
        sticky: STICKY,
    }
}

impl Board {
    /// `placing`'s item relative to the pointer: as lifted, but for a source measured now
    /// (`Carry::lifted_from`), at the size it is drawn now, held at the fraction of it grabbed.
    fn item_of(&self, carry: &Carry) -> Option<Rect> {
        let item = carry.item?;
        let now = carry
            .source()
            .and_then(|source| self.space.placed(source))
            .map(|(rect, _)| rect.size());
        Some(match now {
            Some(size) if size != item.size() => Carry::held_at(item, size),
            _ => item,
        })
    }

    /// Registers a site; places are asked of it at each lift it accepts.
    pub(crate) fn add_site(&self, mut site: Site) -> u64 {
        let id = self.next.get();
        self.next.set(id + 1);
        site.id = id;
        self.sites.borrow_mut().push(site);
        id
    }

    /// Unregisters a site. Mid-carry its places leave each carry it gave them to, which lets
    /// go of what it chose and chooses again where its pointer last was, so a release never
    /// commits to a site that is gone.
    pub(crate) fn remove_site(&self, id: u64) {
        self.sites.borrow_mut().retain(|site| site.id != id);
        let again: Vec<DragPoint> = self
            .placing
            .borrow_mut()
            .iter_mut()
            .filter(|placing| placing.specs.iter().any(|(site, _)| *site == id))
            .filter_map(|placing| {
                placing.specs.retain(|(site, _)| *site != id);
                placing.spec = closest_of(&placing.specs);
                placing.frame = DragFrame {
                    chosen: None,
                    ..placing.frame
                };
                placing.chosen = None;
                if placing.told.is_some_and(|(site, _)| site == id) {
                    placing.told = None;
                }
                placing.last
            })
            .collect();
        for last in again {
            self.place(last, false);
        }
    }

    /// Lifts `carry` at `point`: every site that accepts its payload gives its places, read
    /// from the layout now, and the carry chooses among them from here on. A pointer carries
    /// one at a time, so a lift by one that carries already is refused. A site gives places
    /// to one carry at a time: one already giving them to another carry gives none to this
    /// one (two fingers each lifting a row of one list: the second floats over it).
    pub fn lift(&self, carry: Carry, point: DragPoint) -> Option<CarryId> {
        if !self.lifts(point.pointer) {
            return None;
        }
        let id = CarryId(self.next.get());
        self.next.set(id.0 + 1);
        let payload = Rc::clone(&carry.payload);
        let clip = carry.clip.clone();
        self.lifting.set(Some(carry.item.unwrap_or(point.item)));
        let busy: Vec<u64> = self
            .placing
            .borrow()
            .iter()
            .flat_map(|placing| placing.specs.iter().map(|(site, _)| *site))
            .collect();
        let sites: Vec<(u64, SpecOf)> = self
            .sites
            .borrow()
            .iter()
            .filter(|site| !busy.contains(&site.id) && (site.accepts)(payload.as_ref()))
            .map(|site| (site.id, Rc::clone(&site.spec)))
            .collect();
        // A site's spec may read the board (`carried_item`), so the sites are not borrowed
        // while it runs.
        let specs: Vec<(u64, DragSpec<Placed>)> = sites
            .into_iter()
            .map(|(site, spec)| {
                let spec = spec(payload.as_ref()).map(Rc::new(move |drop: Erased| (site, drop)));
                (site, spec)
            })
            .collect();
        self.lifting.set(None);
        // What the core noted for an earlier carry is stale: until it tracks this one, the
        // board asks it for each node's window.
        if !self.placing() {
            self.orders.borrow_mut().clear();
        }
        self.placing.borrow_mut().push(Placing {
            id,
            lifted: carry.pressed.unwrap_or(point),
            home: carry.pressed.unwrap_or(point).window,
            carry,
            spec: closest_of(&specs),
            specs,
            frame: DragFrame::default(),
            chosen: None,
            told: None,
            pointer: point.pointer,
            velocity: Velocity::new(input_time(), point.pos),
            last: None,
            aimed: None,
        });
        self.lifted.borrow_mut().push((id, Rc::clone(&payload)));
        self.wake(&payload);
        if let Some(clip) = clip
            && let Some(tab) = &clip.opens
        {
            (tab.carried)(true);
        }
        self.place(point, false);
        // The places are the keyboard's, which steps between them; a pointer's lift reads none, as
        // a site may have several for every row it shows.
        let said = match point.pointer {
            PointerId::Keyboard => match self.over_chosen(point.pointer) {
                Some(over) => format!("Lifted, {over}"),
                None => match self.rests_of(point.pointer).len() {
                    1 => "Lifted, 1 place to drop it".to_owned(),
                    places => format!("Lifted, {places} places to drop it"),
                },
            },
            _ => "Lifted".to_owned(),
        };
        self.say(id, said);
        Some(id)
    }

    /// Whether what `on_leave` set takes the carry `at`'s pointer holds from there on: then it
    /// is `PointerId::Relayed`'s. The keyboard's stays: a clip goes between programs by cutting
    /// and pasting there.
    pub(crate) fn leaves(&self, at: DragPoint) -> bool {
        if matches!(
            at.pointer,
            PointerId::Keyboard | PointerId::Relayed | PointerId::Arriving
        ) || !self.lifts(PointerId::Relayed)
        {
            return false;
        }
        let leave = self.leave.borrow().clone();
        let held = self.placing.borrow().iter().find_map(|placing| {
            (placing.pointer == at.pointer).then(|| {
                let clip = placing.carry.clip.clone()?;
                let item = placing.carry.item.unwrap_or(placing.lifted.item);
                Some(super::Leaving {
                    id: placing.id,
                    clip,
                    lifted: placing.lifted,
                    home: item.translate(placing.lifted.pos.to_vec2()),
                    at,
                })
            })?
        });
        let (Some(leave), Some(leaving)) = (leave, held) else {
            return false;
        };
        let id = leaving.id;
        if !leave(leaving) {
            return false;
        }
        for placing in &mut *self.placing.borrow_mut() {
            if placing.id == id {
                placing.pointer = PointerId::Relayed;
            }
        }
        true
    }

    /// Whether `pointer` may lift a carry: it holds none.
    pub(crate) fn lifts(&self, pointer: PointerId) -> bool {
        !self.carried_by(pointer)
    }

    /// How many sites take `payload`: a site that is the only one has nowhere else to let
    /// it go.
    pub(crate) fn takers(&self, payload: &dyn std::any::Any) -> usize {
        self.sites
            .borrow()
            .iter()
            .filter(|site| (site.accepts)(payload))
            .count()
    }

    /// The rect of the item being lifted while the sites give their places, or else of the
    /// carry lifted last, relative to the pointer; untracked.
    pub(crate) fn carried_item(&self) -> Option<Rect> {
        self.lifting.get().or_else(|| {
            let placing = self.placing.borrow();
            let placing = placing.last()?;
            Some(self.item_of(&placing.carry).unwrap_or(placing.last?.item))
        })
    }

    /// What the inspector draws of a carry (the keyboard's, or else the first lifted): every
    /// fixed place it can land in, where each is now, and the frame it shows (which place is
    /// chosen, where the item draws). None when nothing is carried; untracked.
    pub fn inspect(&self) -> Option<(Vec<beui_view::drag::Rest>, DragFrame)> {
        let (pointer, frame) = {
            let placing = self.placing.borrow();
            let placing = placing
                .iter()
                .find(|placing| placing.pointer == PointerId::Keyboard)
                .or_else(|| placing.first())?;
            (placing.pointer, placing.frame)
        };
        Some((self.rests_of(pointer), frame))
    }

    /// Every fixed place of `pointer`'s carry in the window of its last point, where it is
    /// now: a place in another window is not there for it, as `place` reads it, so a keyboard
    /// step never aims at one and the places it counts are those it can reach.
    fn rests_of(&self, pointer: PointerId) -> Vec<beui_view::drag::Rest> {
        let placing = self.placing.borrow();
        let Some(placing) = placing.iter().find(|placing| placing.pointer == pointer) else {
            return Vec::new();
        };
        let window = placing.last.map(|last| last.window);
        let placed = |node: NodeId| self.placed_in(node, window);
        beui_view::drag::rests(&placing.spec, &placed)
    }

    /// Where `node` is placed for a pointer in `window`. A place in another window than the
    /// pointer's is not there for it: its rect is in that window's points.
    fn placed_in(&self, node: NodeId, window: Option<WindowId>) -> Option<(Rect, f32)> {
        let elsewhere = window
            .is_some_and(|window| self.known_window(node).is_some_and(|known| known != window));
        match elsewhere {
            true => None,
            false => self.space.placed(node),
        }
    }

    fn say(&self, id: CarryId, said: String) {
        self.said.set(Some((id, said)));
    }

    /// The id of `pointer`'s carry.
    fn carry_of(&self, pointer: PointerId) -> Option<CarryId> {
        self.placing
            .borrow()
            .iter()
            .find(|placing| placing.pointer == pointer)
            .map(|placing| placing.id)
    }

    /// Says where `pointer`'s carry is now, after a step.
    fn say_over(&self, pointer: PointerId) {
        let Some(id) = self.carry_of(pointer) else {
            return;
        };
        let said = match self.over_chosen(pointer) {
            Some(over) => format!("{}{}", over[..1].to_uppercase(), &over[1..]),
            None => "Over no place".to_owned(),
        };
        self.say(id, said);
    }

    /// Moves the carry the keyboard holds to the nearest place `toward` from the one it is
    /// over, aiming at the place's zone when it has one, and says the place then chosen. `past` the
    /// places into something (`Stop::into`).
    pub fn step(&self, toward: beui_view::types::Vec2, past: bool) -> bool {
        let Some((item, chosen, drawn, last, aimed)) = self
            .placing
            .borrow()
            .iter()
            .find(|placing| placing.pointer == PointerId::Keyboard)
            .map(|placing| {
                (
                    self.item_of(&placing.carry),
                    placing.frame.chosen,
                    placing.frame.item.center(),
                    placing.last,
                    placing.aimed.clone(),
                )
            })
        else {
            return false;
        };
        let Some(last) = last else {
            return false;
        };
        let rests = self.rests_of(PointerId::Keyboard);
        let from = chosen
            .and_then(|chosen| at_chosen(&rests, chosen, aimed.as_ref(), last.pos))
            .map_or(drawn, |at| rests[at].aim());
        let rests: Vec<_> = (rests.into_iter())
            .filter(|rest| !(past && rest.into))
            .collect();
        let aims: Vec<_> = rests
            .iter()
            .map(|rest| {
                (
                    beui_view::types::Rect::from_center_size(rest.aim(), rest.rest.size()),
                    rest.edge,
                )
            })
            .collect();
        let Some(at) = beui_view::drag::step_toward(&aims, from, toward) else {
            return self.step_free(toward, last);
        };
        let target = &rests[at];
        // A step to a place a scroll hides brings it into view, as moving the focus does.
        if let Some((node, part)) = target.within {
            beui_view::nodes::TreeNode::reveal_part(&node, part);
        }
        let pos = aim_point(target, item);
        let aimed = target.label.clone().map(|label| (target.id, label));
        if let Some(placing) = self
            .placing
            .borrow_mut()
            .iter_mut()
            .find(|placing| placing.pointer == PointerId::Keyboard)
        {
            placing.aimed = aimed;
        }
        self.place(DragPoint { pos, ..last }, false);
        self.say_over(PointerId::Keyboard);
        true
    }

    /// Moves the keyboard's carry, with no fixed place `toward`, that way by its `free`
    /// place's step, where it has one to move in (a canvas, a display's arrangement);
    /// `toward`'s length counts the steps (Shift steps ten).
    fn step_free(&self, toward: beui_view::types::Vec2, last: DragPoint) -> bool {
        let Some(step) = self
            .placing
            .borrow()
            .iter()
            .find(|placing| placing.pointer == PointerId::Keyboard)
            .and_then(|placing| beui_view::drag::free_step(&placing.spec))
        else {
            return false;
        };
        let step = toward * step;
        self.place(
            DragPoint {
                pos: last.pos + step,
                ..last
            },
            false,
        );
        self.say_over(PointerId::Keyboard);
        true
    }

    /// "over the left basket, place 1 of 3": the place `pointer`'s carry has chosen, for a
    /// screen reader; "over a place" for one that is not fixed (free or a nested site), none
    /// when it chose nothing.
    fn over_chosen(&self, pointer: PointerId) -> Option<String> {
        let (chosen, last, aimed) = self
            .placing
            .borrow()
            .iter()
            .find(|placing| placing.pointer == pointer)
            .map(|placing| (placing.frame.chosen, placing.last, placing.aimed.clone()))?;
        let chosen = chosen?;
        let rests = self.rests_of(pointer);
        let at = match last {
            Some(last) => at_chosen(&rests, chosen, aimed.as_ref(), last.pos),
            None => rests.iter().position(|rest| rest.id == chosen),
        };
        let Some(at) = at else {
            return Some("over a place".to_owned());
        };
        let name = rests[at]
            .label
            .clone()
            .unwrap_or_else(|| "a place".to_owned());
        Some(format!("over {name}, place {} of {}", at + 1, rests.len()))
    }

    /// Whether `pointer` holds a carry; another pointer's moves and releases leave it.
    pub(crate) fn carried_by(&self, pointer: PointerId) -> bool {
        self.placing
            .borrow()
            .iter()
            .any(|placing| placing.pointer == pointer)
    }

    /// The nodes the carries' places are relative to, whose windows the board notes.
    pub(crate) fn placing_nodes(&self) -> Vec<beui_view::reactive::NodeRef> {
        self.placing
            .borrow()
            .iter()
            .flat_map(|placing| beui_view::drag::nodes(&placing.spec))
            .collect()
    }

    pub(crate) fn placing(&self) -> bool {
        !self.placing.borrow().is_empty()
    }

    /// Where each carry is placed again once what is under it has moved: where it was last,
    /// but for a keyboard carry stepped to a labelled place, at that place wherever it is now,
    /// so a scroll or pan under it keeps it on the place it said.
    #[allow(clippy::type_complexity)] // Read once, just below, by the fields it names.
    pub(crate) fn placing_again(&self) -> Vec<DragPoint> {
        let held: Vec<(
            PointerId,
            DragPoint,
            Option<(CandidateId, String)>,
            Option<Rect>,
        )> = self
            .placing
            .borrow()
            .iter()
            .filter_map(|placing| {
                Some((
                    placing.pointer,
                    placing.last?,
                    placing.aimed.clone(),
                    self.item_of(&placing.carry),
                ))
            })
            .collect();
        held.into_iter()
            .map(|(pointer, last, aimed, item)| {
                let Some((id, label)) = aimed else {
                    return last;
                };
                let rests = self.rests_of(pointer);
                rests
                    .iter()
                    .find(|rest| rest.id == id && rest.label.as_deref() == Some(label.as_str()))
                    .map_or(last, |rest| DragPoint {
                        pos: aim_point(rest, item),
                        ..last
                    })
            })
            .collect()
    }

    /// Subscribes the running computation to the lifts and put-downs of `payload` alone, until
    /// it runs again or is disposed. `payload` needs only `PartialEq`, so it is not hashed: a
    /// lift or put-down compares itself with every watch of its type (`wake`), which runs no
    /// effect but its own readers'.
    fn watch<P: Clone + PartialEq + 'static>(&self, payload: &P) {
        if !tracking() {
            return;
        }
        let id = self.next_watch.replace(self.next_watch.get() + 1);
        let woken = OwnedTrigger::new();
        woken.track();
        let own = payload.clone();
        self.watches
            .borrow_mut()
            .entry(TypeId::of::<P>())
            .or_default()
            .insert(
                id,
                Watch {
                    matches: Box::new(move |other| other.downcast_ref::<P>() == Some(&own)),
                    woken,
                },
            );
        let watches = Rc::clone(&self.watches);
        on_cleanup(move || {
            let gone = watches
                .borrow_mut()
                .get_mut(&TypeId::of::<P>())
                .and_then(|of| of.remove(&id));
            drop(gone);
        });
    }

    /// Wakes the readers of `payload`, which was lifted or put down: those of an equal payload
    /// (`carries`) and those of every payload of its type (`carried`).
    fn wake(&self, payload: &Erased) {
        let payload: &dyn Any = &**payload;
        let kind = payload.type_id();
        let mut woken: Vec<Trigger> = self
            .watches
            .borrow()
            .get(&kind)
            .map(|of| {
                of.values()
                    .filter(|watch| (watch.matches)(payload))
                    .map(|watch| watch.woken.handle())
                    .collect()
            })
            .unwrap_or_default();
        woken.extend(self.kinds.borrow().get(&kind).map(|kind| kind.handle()));
        for trigger in woken {
            trigger.notify();
        }
    }

    /// Whether the carry of `point`'s pointer scrolls the edge scroller holding it there.
    pub(crate) fn placing_scrolls(&self, point: DragPoint) -> bool {
        let placing = self.placing.borrow();
        let placing = placing
            .iter()
            .find(|placing| placing.pointer == point.pointer);
        placing.is_none_or(|placing| match placing.carry.scrolls {
            CarryScrolls::Any => true,
            CarryScrolls::Lists => self.over_list_taking(&*placing.carry.payload, point),
            CarryScrolls::Nothing => false,
        })
    }

    /// Every carried payload that is a `P`, in the order they were lifted: tracked, so a
    /// site or row reading it follows each lift and put-down of a `P`, and only those.
    pub fn carried<P: Clone + 'static>(&self) -> Vec<P> {
        if tracking() {
            self.kinds
                .borrow_mut()
                .entry(TypeId::of::<P>())
                .or_default()
                .track();
        }
        self.lifted
            .borrow()
            .iter()
            .filter_map(|(_, payload)| payload.downcast_ref::<P>().cloned())
            .collect()
    }

    /// Whether `payload` is carried; tracked, so a reader wakes only when a payload equal to
    /// `payload` is lifted or put down.
    pub fn carries<P: Clone + PartialEq + 'static>(&self, payload: &P) -> bool {
        self.carry_with(payload).is_some()
    }

    /// The carry whose payload is `payload`; tracked, as `carries` is.
    fn carry_with<P: Clone + PartialEq + 'static>(&self, payload: &P) -> Option<CarryId> {
        self.watch(payload);
        self.lifted
            .borrow()
            .iter()
            .find(|(_, carried)| carried.downcast_ref::<P>() == Some(payload))
            .map(|(id, _)| *id)
    }

    /// The frame of the carry whose payload is `payload`: where its item draws and whether
    /// it floats; tracked. A component names its own carry by its payload, so two carries
    /// of one type (two rows of lists of one key type, two splitters) are told apart.
    /// Payloads are names: two equal payloads carried at once are one name, the first lifted. Peers
    /// are shown a carry by its site, which publishes the place chosen in it (its `over`) as
    /// presence in its own terms, so their copy of the site draws it in their view (a
    /// canvas's carried shapes at their world place).
    pub fn frame_of<P: Clone + PartialEq + 'static>(&self, payload: &P) -> Option<DragFrame> {
        self.frame_by(self.carry_with(payload)?)
    }

    /// The frame carry `id` shows; tracked.
    pub(crate) fn frame_by(&self, id: CarryId) -> Option<DragFrame> {
        self.shown.with(|shown| {
            shown
                .iter()
                .find(|(shown, _)| *shown == id)
                .map(|(_, frame)| *frame)
        })
    }

    /// `point` as the carry of its pointer reads it, in the points of the window whose places it
    /// chooses among, and whether it can't be read there. Over another window than it was lifted in
    /// that holds no place for it, a bar that floats over a page, that is the one beneath that it was
    /// in before, so that it keeps its place and scrolls there; where the two don't relate, it stays as
    /// it is. Back over a bar it was lifted from, it is over no place. A carry `kept_in` a window reads
    /// no other, whatever that holds.
    fn read_at(&self, point: DragPoint) -> (DragPoint, bool) {
        let mut placings = self.placing.borrow_mut();
        let placing = placings
            .iter_mut()
            .find(|placing| placing.pointer == point.pointer);
        let Some(placing) = placing else {
            return (point, false);
        };
        let holds_place = || {
            let nodes = beui_view::drag::nodes(&placing.spec);
            let mut nodes = nodes.iter().filter_map(|node| node.try_get());
            nodes.any(|node| self.known_window(node) == Some(point.window))
        };
        let (window, is_kept) = match placing.carry.window {
            Some(window) => (window, true),
            None if placing.lifted.window == point.window || holds_place() => {
                placing.home = point.window;
                (point.window, false)
            }
            None => (placing.home, false),
        };
        let pos = (point.window != WindowId::NOWHERE)
            .then(|| beui_view::reactive::window_point(point.pos, point.window, window))
            .flatten();
        match pos {
            Some(pos) => (
                DragPoint {
                    pos,
                    window,
                    ..point
                },
                false,
            ),
            None => (point, is_kept),
        }
    }

    /// Chooses a place for `point`. Only a change is told: the site it left hears it is over
    /// nothing, and the site it is over hears the place chosen in it when that changes. Returns the
    /// point as it was read, none where it was not.
    pub(crate) fn place(&self, point: DragPoint, released: bool) -> Option<DragPoint> {
        let (point, unread) = self.read_at(point);
        let placed = |node: NodeId| self.placed_in(node, Some(point.window));
        // The lists may have moved since the last place under the same point.
        self.under.take();
        let (id, left, entered, frame) = {
            let mut placing = self.placing.borrow_mut();
            let Some(placing) = placing
                .iter_mut()
                .find(|placing| placing.pointer == point.pointer)
            else {
                return None;
            };
            let point = DragPoint {
                item: self.item_of(&placing.carry).unwrap_or(point.item),
                ..point
            };
            // A keyboard carry jumps from place to place: it is never thrown.
            if placing.pointer != PointerId::Keyboard {
                placing.velocity.sample(input_time(), point.pos);
            }
            placing.last = Some(point);
            // Outside every window no place is under the pointer: a release there is the
            // source's to hear (`Carry::outside`).
            let nowhere = DragSpec::Floating;
            let outside = self.outside.get() && !placing.carry.reads_outside;
            let spec = match outside || unread {
                true => &nowhere,
                false => &placing.spec,
            };
            let evaluated = evaluate(
                spec,
                &Evaluation {
                    point,
                    velocity: match placing.pointer {
                        PointerId::Keyboard => beui_view::types::Vec2::ZERO,
                        _ => placing.velocity.at(input_time()),
                    },
                    released,
                    placed: &placed,
                },
                &placing.frame,
            );
            let made = evaluated.made;
            placing.frame = DragFrame {
                drawn_elsewhere: point.window == WindowId::NOWHERE,
                ..evaluated.frame
            };
            placing.chosen = evaluated.drop;
            let now = placing
                .chosen
                .as_ref()
                .map(|(site, _)| (*site, placing.frame.chosen));
            let was = std::mem::replace(&mut placing.told, now);
            let left = was
                .map(|(site, _)| site)
                .filter(|site| now.map(|(now, _)| now) != Some(*site));
            // A drop worked out from the point is told again each time: it can change while the
            // same place stays chosen (the site hears only a change of value).
            let entered = (now != was || made)
                .then(|| placing.chosen.clone())
                .flatten();
            (placing.id, left, entered, placing.frame)
        };
        if self.frame_by_untracked(id) != Some(frame) {
            self.shown
                .update(|shown| match shown.iter_mut().find(|(at, _)| *at == id) {
                    Some((_, was)) => *was = frame,
                    None => shown.push((id, frame)),
                });
        }
        if let Some(left) = left.and_then(|id| self.site_over(id)) {
            left(None);
        }
        if let Some((site, drop)) = entered
            && let Some(over) = self.site_over(site)
        {
            over(Some(drop));
        }
        (!unread).then_some(point)
    }

    fn site_over(&self, id: u64) -> Option<Rc<dyn Fn(Option<Erased>)>> {
        self.sites
            .borrow()
            .iter()
            .find(|site| site.id == id)
            .map(|site| Rc::clone(&site.over))
    }

    fn frame_by_untracked(&self, id: CarryId) -> Option<DragFrame> {
        self.shown.with_untracked(|shown| {
            shown
                .iter()
                .find(|(shown, _)| *shown == id)
                .map(|(_, frame)| *frame)
        })
    }

    /// Puts down every carry, dropping nothing (Escape); whether there was one.
    pub(crate) fn put_down_all(&self) -> bool {
        let pointers: Vec<PointerId> = self
            .placing
            .borrow()
            .iter()
            .map(|placing| placing.pointer)
            .collect();
        for &pointer in &pointers {
            self.end(pointer, End::PutDown);
        }
        !pointers.is_empty()
    }

    /// Ends `carry`, which left the document (`on_leave`): something outside it took it.
    pub fn taken(&self, carry: CarryId) {
        self.end_carry(carry, End::Taken);
    }

    /// Ends `carry` as `taken` does, where what took it opens it as a tab.
    pub fn opened(&self, carry: CarryId) {
        self.end_carry(carry, End::Opened);
    }

    fn end_carry(&self, carry: CarryId, end: End) {
        let held = self
            .placing
            .borrow()
            .iter()
            .find_map(|placing| (placing.id == carry).then_some(placing.pointer));
        if let Some(pointer) = held {
            self.end(pointer, end);
        }
    }

    /// Ends `pointer`'s carry: on a release with a place chosen, its site commits the drop;
    /// either way the site it was over hears it is over nothing.
    pub(crate) fn end(&self, pointer: PointerId, end: End) -> bool {
        let commit = end == End::Dropped;
        let Some(last) = self
            .placing
            .borrow()
            .iter()
            .find(|placing| placing.pointer == pointer)
            .map(|placing| placing.last)
        else {
            return false;
        };
        // A pointer's release places once more, as a release (a throw lands further on); a
        // keyboard drop commits the place its last step chose, as said.
        if commit
            && pointer != PointerId::Keyboard
            && let Some(last) = last
        {
            self.place(last, true);
        }
        let Some(placing) = ({
            let mut placings = self.placing.borrow_mut();
            placings
                .iter()
                .position(|placing| placing.pointer == pointer)
                .map(|at| placings.remove(at))
        }) else {
            return false;
        };
        let dropped = commit && placing.chosen.is_some() || matches!(end, End::Taken | End::Opened);
        self.say(
            placing.id,
            match dropped {
                true => "Dropped".to_owned(),
                false => "Put down where it was".to_owned(),
            },
        );
        self.stop_edge_of(pointer);
        if end != End::Opened
            && let Some(clip) = &placing.carry.clip
            && let Some(tab) = &clip.opens
        {
            (tab.carried)(false);
        }
        // Let go outside every window, on no place: the source hears where.
        let outside = (commit && placing.chosen.is_none() && self.outside.get())
            .then(|| placing.carry.outside.clone().zip(placing.last))
            .flatten();
        let id = placing.id;
        let payload = {
            let mut lifted = self.lifted.borrow_mut();
            let payload = lifted
                .iter()
                .find(|(lifted, _)| *lifted == id)
                .map(|(_, payload)| Rc::clone(payload));
            lifted.retain(|(lifted, _)| *lifted != id);
            payload
        };
        if let Some(payload) = payload {
            self.wake(&payload);
        }
        self.shown
            .update(|shown| shown.retain(|(shown, _)| *shown != id));
        let over_site = placing.told.map(|(site, _)| site);
        let site = over_site.and_then(|over_site| {
            self.sites
                .borrow()
                .iter()
                .find(|site| site.id == over_site)
                .map(|site| (Rc::clone(&site.over), Rc::clone(&site.commit)))
        });
        // The site commits before it hears it is over nothing, so a site that previews by
        // writing (a canvas's held move) knows on hearing nothing chosen that no drop came.
        if let Some((over, commit_to)) = site {
            if commit && let Some((_, drop)) = &placing.chosen {
                commit_to(Rc::clone(&placing.carry.payload), Rc::clone(drop));
            }
            over(None);
        }
        if let Some((outside, last)) = outside {
            outside(last);
        }
        if dropped && let Some(heard) = &placing.carry.dropped {
            heard();
        }
        true
    }
}

/// Where the keyboard's pointer goes to choose `target`: a zoned place is chosen while the
/// pointer is in its zone; any other while the item (`item`, relative to the pointer) is
/// drawn on its rest.
fn aim_point(target: &beui_view::drag::Rest, item: Option<Rect>) -> beui_view::types::Pos2 {
    match target.zone {
        Some(zone) => zone.center(),
        None => {
            let item = item.unwrap_or(Rect::from_center_size(
                beui_view::types::Pos2::ZERO,
                target.rest.size(),
            ));
            target.rest.center() - item.center().to_vec2()
        }
    }
}

/// Which of `rests` the chosen place is: the one with its id, or, where several share it (a
/// `custom` site's stops), the one a keyboard step last `aimed` at, else the one aimed
/// nearest `pointer`.
fn at_chosen(
    rests: &[beui_view::drag::Rest],
    chosen: CandidateId,
    aimed: Option<&(CandidateId, String)>,
    pointer: beui_view::types::Pos2,
) -> Option<usize> {
    if let Some((id, label)) = aimed
        && *id == chosen
        && let Some(at) = rests
            .iter()
            .position(|rest| rest.id == chosen && rest.label.as_ref() == Some(label))
    {
        return Some(at);
    }
    rests
        .iter()
        .enumerate()
        .filter(|(_, rest)| rest.id == chosen)
        .min_by(|(_, a), (_, b)| {
            a.aim()
                .distance(pointer)
                .total_cmp(&b.aim().distance(pointer))
        })
        .map(|(at, _)| at)
}
