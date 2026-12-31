use be_sdk_beui::beui::unstyled::Camera;
use be_sdk_beui::beui::{
    CursorIcon, Key, KeyPress, Modifiers, PointerPress, Pos2, TOUCH_DRAG_THRESHOLD, Vec2,
};
use be_sdk_beui::reactive::{Get, Set, untrack};
use be_type_infinite_canvas::{
    CanvasArrowhead, CanvasEntity, CanvasPoint, CanvasProfile, CanvasSample, CanvasShape,
    CanvasTransform,
};
use std::collections::HashSet;
use uuid::Uuid;

use crate::freehand::Ink;
use crate::geometry::*;
use crate::raster::PixelTool;

use super::state::{CanvasCommand, CanvasState, Gesture, TextEntry, Tool, frame_of, laid_out_size};

impl CanvasState {
    pub(crate) fn cursor(&self) -> CursorIcon {
        match self.tool.get() {
            Tool::Text => CursorIcon::Text,
            Tool::Cursor => self.select_cursor(),
            _ => CursorIcon::Crosshair,
        }
    }

    fn select_cursor(&self) -> CursorIcon {
        let Some(world) = self.pointer.get().map(|pointer| pointer.at) else {
            return CursorIcon::Default;
        };
        if let Some(path) = self.selected_path() {
            return match path_grip_at(&path, world, self.scale(), HANDLE_REACH) {
                Some(_) => CursorIcon::Crosshair,
                None => CursorIcon::Default,
            };
        }
        let Some(frame) = selection_frame_of(self) else {
            return CursorIcon::Default;
        };
        if !self.selection_has_unlocked() {
            return CursorIcon::Default;
        }
        let scale = self.scale();
        if self.selection_allows_rotation()
            && rotate_handle_at(frame, world, scale, HANDLE_REACH).is_some()
        {
            return CursorIcon::Grab;
        }
        match resize_handle_at(frame, world, scale, HANDLE_REACH) {
            Some((handle, _)) => match (handle.x, handle.y) {
                (0, _) => CursorIcon::ResizeVertical,
                (_, 0) => CursorIcon::ResizeHorizontal,
                (x, y) if x == y => CursorIcon::ResizeNwSe,
                _ => CursorIcon::ResizeNeSw,
            },
            None => CursorIcon::Default,
        }
    }

    pub(crate) fn press(&self, press: PointerPress) {
        // Another finger beside the one that carries a move changes nothing of it.
        if self.previewing() || self.carries() {
            return;
        }
        self.note_touch(press.touch);
        self.pen_near.set(press.pen.is_some());
        if press.pen.is_some() {
            self.note_pen();
        }
        let Some(world) = self.world_at(press.pos) else {
            return;
        };
        self.note_pointer(world, press.pointer);
        let press = PointerPress {
            clicks: self.clicks_at(press, world),
            ..press
        };
        self.press_at(press, world);
    }

    fn press_at(&self, press: PointerPress, world: CanvasPoint) {
        self.hold_pointer(true);
        let tool = match press.pen.is_some_and(|pen| pen.eraser) {
            true if self.profile.get_untracked() == CanvasProfile::Raster => {
                Tool::Pixel(PixelTool::Eraser)
            }
            true => Tool::Eraser,
            false => self.tool_for(press),
        };
        if press.clicks >= 2 && tool == Tool::Cursor && self.double_press(press, world) {
            self.begin_gesture(None);
            return;
        }
        match tool {
            Tool::Cursor | Tool::Box | Tool::Lasso => self.press_select(press, world, tool),
            Tool::Line
            | Tool::Arrow
            | Tool::Rectangle
            | Tool::Ellipse
            | Tool::Diamond
            | Tool::Text
            | Tool::Frame => {
                self.begin_gesture(Some(Gesture::Create {
                    id: Uuid::new_v4(),
                    tool,
                    start: world,
                    current: world,
                    pointer: world,
                    from_center: press.modifiers.alt,
                    detached: press.modifiers.ctrl,
                    snapped: self.snaps.get_untracked(),
                }));
            }
            Tool::Pen => {
                let ink = press.pen.is_none().then(|| Ink::new(press.pos, press.time));
                let pressure = ink.map_or_else(|| pen_pressure(press), |ink| ink.pressure());
                self.begin_gesture(Some(Gesture::Pen {
                    id: Uuid::new_v4(),
                    samples: vec![CanvasSample::new(world, pressure)],
                    zoom: self.scale(),
                    predicted: None,
                    ink,
                }));
            }
            Tool::Eraser => self.begin_erasing(world),
            Tool::Pixel(pixel) => self.press_raster(pixel, world, press.modifiers.shift),
        }
    }

    /// The one thing selected, if it shows a block, and its handle at `at`.
    fn block_handle_at(
        &self,
        at: CanvasPoint,
        touch: bool,
    ) -> Option<(CanvasEntity, ResizeHandle)> {
        self.selected_block()?;
        let entity = self.selected_entities().first()?.clone();
        let (frame, scale) = (selection_frame_of(self)?, self.scale());
        let (handle, _) = resize_handle_at(frame, at, scale, handle_reach(frame, scale, touch))?;
        Some((entity, handle))
    }

    /// Gives the box of `entity` the shape of its block, moving `handle`.
    fn fit_to_block(&self, entity: CanvasEntity, handle: ResizeHandle) {
        let child = self.peek_child(entity.id);
        // Until there is a picture, what size it has is not known.
        if entity.is_locked() || !child.available {
            return;
        }
        let size = laid_out_size(&child);
        let held = entity.transform();
        let wanted = match handle.y {
            0 => CanvasPoint::new(held.size.y * size.x / size.y, held.size.y),
            _ => CanvasPoint::new(held.size.x, held.size.x * size.y / size.x),
        };
        let grown = CanvasPoint::new(wanted.x - held.size.x, wanted.y - held.size.y);
        if grown.x.abs().max(grown.y.abs()) < 0.5 {
            return;
        }
        let moved = CanvasPoint::new(
            grown.x * handle.x as f32 / 2.0,
            grown.y * handle.y as f32 / 2.0,
        );
        let moved = rotate(moved, held.rotation);
        let center = CanvasPoint::new(held.center.x + moved.x, held.center.y + moved.y);
        let mut fitted = entity.clone();
        fitted.set_transform(CanvasTransform::new(center, wanted, held.rotation));
        self.record_update(vec![entity], vec![fitted]);
    }
    fn double_press(&self, press: PointerPress, world: CanvasPoint) -> bool {
        if press.clicks == 2
            && let Some((entity, handle)) = self.block_handle_at(world, press.touch)
        {
            self.fit_to_block(entity, handle);
            return true;
        }
        let hit = self
            .entity_at(world)
            .and_then(|id| self.entities.get_untracked(id));
        if hit.as_ref().is_some_and(|hit| self.enter_group(hit.id)) {
            return true;
        }
        if let Some(block) = hit.as_ref().and_then(embedded) {
            if press.clicks == 2 {
                self.open_referenced_block(block);
            }
            return press.clicks == 2;
        }
        match self.written_at(world) {
            Some(entity)
                if entity.is_locked()
                    || (entity.shape != CanvasShape::Text && press.clicks != 2) =>
            {
                false
            }
            Some(entity) => {
                self.select(entity.id, false);
                self.edit_text_at(entity.id, TextEntry::At(press.pos));
                true
            }
            None if press.clicks == 2 && hit.is_none() => {
                self.write_at(world);
                true
            }
            None => false,
        }
    }

    fn tool_for(&self, press: PointerPress) -> Tool {
        match self.tool.get_untracked() {
            _ if press.pen.is_some() && untrack(|| self.pen_draws()) => {
                match self.profile.get_untracked() {
                    CanvasProfile::Raster => Tool::Pixel(PixelTool::Pencil),
                    _ => Tool::Pen,
                }
            }
            Tool::Pen if press.touch && self.has_pen() => Tool::Cursor,
            tool => tool,
        }
    }

    /// What a press with a select tool begins: the one place that says so. Box and lasso select drag
    /// around things whatever they are pressed on; the cursor moves and resizes what it is on. A finger
    /// does so once it drags (`settle_finger`), as it may yet tap or be held.
    fn press_select(&self, press: PointerPress, world: CanvasPoint, tool: Tool) {
        let additive = press.modifiers.shift;
        match tool {
            Tool::Box => return self.begin_box(press, world, false),
            Tool::Lasso => {
                return self.begin_gesture(Some(Gesture::Lasso {
                    points: vec![world],
                    additive,
                }));
            }
            _ => {}
        }
        if self.editable() && self.press_handle(press, world) {
            return;
        }
        if press.touch {
            self.begin_gesture(Some(Gesture::Finger {
                start: world,
                press,
                caught: self.camera.is_some_and(Camera::thrown),
            }));
        } else if self.entity_at(world).is_some() {
            self.pick(world, additive);
            match additive {
                true => self.begin_gesture(None),
                false => self.begin_move(world, press.modifiers.alt),
            }
        } else if !additive && self.within_selected(world) {
            self.begin_move(world, press.modifiers.alt);
        } else {
            self.begin_box(press, world, false);
        }
    }

    fn begin_box(&self, press: PointerPress, world: CanvasPoint, held: bool) {
        self.begin_gesture(Some(Gesture::SelectBox {
            start: world,
            current: world,
            pointer: world,
            from_center: press.modifiers.alt,
            additive: press.modifiers.shift,
            held,
        }));
    }

    /// Whether `at` is within the frame around what is selected.
    fn within_selected(&self, at: CanvasPoint) -> bool {
        selection_frame_of(self).is_some_and(|frame| frame.contains(at))
    }

    /// Selects what is at `at` alone, or as well, or what was selected no more.
    pub(crate) fn pick(&self, at: CanvasPoint, additive: bool) {
        let hit = self.entity_at(at);
        self.leave_groups_without(hit);
        match hit {
            Some(id) => self.select(id, additive),
            None if !additive => self.clear_selection(),
            None => {}
        }
    }

    /// What the cursor's finger does as it lifts where it landed: a tap on the one text selected
    /// writes there.
    pub(crate) fn tap(&self, at: CanvasPoint, press: PointerPress) {
        let hit = self.entity_at(at);
        let additive = press.modifiers.shift;
        let writes = hit.filter(|id| {
            let alone = |selection: &HashSet<Uuid>| selection.len() == 1 && selection.contains(id);
            let entity = self.entities.get_untracked(*id);
            !additive
                && self.selection.with_untracked(alone)
                && entity
                    .is_some_and(|entity| !entity.is_locked() && entity.shape == CanvasShape::Text)
        });
        match writes {
            Some(id) => self.edit_text_at(id, TextEntry::At(press.pos)),
            None if hit.is_none() && self.within_selected(at) => {}
            None => self.pick(at, additive),
        }
    }

    /// Has the cursor's finger drag, now that it has moved away from where it landed: what can be
    /// moved there, or else the canvas.
    pub(crate) fn settle_finger(&self, press: PointerPress) {
        let Some(Gesture::Finger {
            start,
            press: landed,
            caught,
        }) = self.gesture.get_untracked()
        else {
            return;
        };
        let hit = self.entity_at(start);
        let hit = hit.and_then(|id| self.entities.get_untracked(id));
        let moves = !caught
            && self.editable()
            && match hit {
                Some(entity) if entity.is_locked() => false,
                Some(entity) if self.is_selected(entity.id) => true,
                Some(entity) if self.covers_view(frame_of(&entity)) => false,
                Some(_) => {
                    self.pick(start, false);
                    true
                }
                None => selection_frame_of(self)
                    .filter(|_| self.selection_has_unlocked())
                    .is_some_and(|frame| frame.contains(start) && !self.covers_view(frame)),
            };
        if moves {
            return self.begin_move(start, landed.modifiers.alt);
        }
        // It goes on from where it began to drag, not from where it landed, so nothing jumps.
        let moved = press.pos - landed.pos;
        let grabbed = landed.pos + moved * (TOUCH_DRAG_THRESHOLD / moved.length()).min(1.0);
        self.begin_gesture(self.camera.map(|camera| Gesture::Pan {
            grabbed: camera.to_world(grabbed),
        }));
    }

    /// Whether all that shows is within `frame`: what is as large is a surface to a finger, which has
    /// nowhere beside it to move the canvas from.
    fn covers_view(&self, frame: SelectionFrame) -> bool {
        let view = self.visible_world();
        let corners = [
            view.left_top(),
            view.right_top(),
            view.right_bottom(),
            view.left_bottom(),
        ];
        let within = |corner: Pos2| frame.contains(CanvasPoint::new(corner.x, corner.y));
        corners.into_iter().all(within)
    }

    /// Whether `id`, or a group that holds it, is selected.
    fn is_selected(&self, id: Uuid) -> bool {
        self.selection_of(id).is_some_and(|id| {
            self.selection
                .with_untracked(|selected| selected.contains(&id))
        })
    }

    /// The cursor's finger was held still: from here on it drags a box, whatever it is on but a
    /// handle.
    pub(crate) fn hold_still(&self, press: PointerPress) {
        let waits = |gesture: &Option<Gesture>| matches!(gesture, Some(Gesture::Finger { .. }));
        let begun = self.gesture.with_untracked(waits);
        if let Some(world) = self.world_at(press.pos).filter(|_| begun) {
            self.begin_box(press, world, true);
        }
    }

    /// A drag was let go of at `velocity`, in points of the window a second: the canvas it panned
    /// runs on.
    pub(crate) fn throw(&self, velocity: Vec2) {
        let pans = |gesture: &Option<Gesture>| matches!(gesture, Some(Gesture::Pan { .. }));
        if let Some(camera) = self.camera.filter(|_| self.gesture.with_untracked(pans)) {
            camera.throw(velocity);
        }
    }

    /// Begins to drag what the press is on of the handles of what is selected. Answers whether it is
    /// on one.
    fn press_handle(&self, press: PointerPress, world: CanvasPoint) -> bool {
        if let Some(path) = self.selected_path() {
            let reach = match press.touch {
                true => TOUCH_HANDLE_REACH,
                false => HANDLE_REACH,
            };
            if let Some(grip) = path_grip_at(&path, world, self.scale(), reach) {
                self.grip_path(path, grip, world, press.modifiers);
                return true;
            }
        }
        let frame = selection_frame_of(self);
        let has_unlocked = self.selection_has_unlocked() && self.selected_path().is_none();
        let scale = self.scale();
        let reach = frame.map_or(HANDLE_REACH, |frame| {
            handle_reach(frame, scale, press.touch)
        });
        let handle = has_unlocked
            .then_some(frame)
            .flatten()
            .and_then(|frame| resize_handle_at(frame, world, scale, reach));
        let rotate = has_unlocked
            && self.selection_allows_rotation()
            && frame
                .and_then(|frame| rotate_handle_at(frame, world, scale, reach))
                .is_some_and(|away| handle.is_none_or(|(_, nearest)| away < nearest));
        if let (true, Some(frame)) = (rotate, frame) {
            let center = frame.center;
            self.begin_gesture(Some(Gesture::Rotate {
                frame,
                start_angle: (world.y - center.y).atan2(world.x - center.x),
                current: world,
                originals: self.selected_members_unlocked(),
                snap_angle: press.modifiers.shift,
            }));
            return true;
        }
        if let (Some(frame), Some((handle, _))) = (frame, handle) {
            let at = frame.point(CanvasPoint::new(
                handle.x as f32 * 0.5,
                handle.y as f32 * 0.5,
            ));
            self.begin_gesture(Some(Gesture::Resize {
                handle,
                frame,
                current: at,
                grab: CanvasPoint::new(at.x - world.x, at.y - world.y),
                originals: self.selected_members_unlocked(),
                shift: press.modifiers.shift,
                scale_text: press.modifiers.alt,
                snapped: self.snaps.get_untracked(),
            }));
            return true;
        }
        false
    }

    fn grip_path(
        &self,
        path: CanvasEntity,
        grip: PathGrip,
        world: CanvasPoint,
        modifiers: Modifiers,
    ) {
        let last = path.points().len().saturating_sub(1);
        let (path, index) = match grip {
            PathGrip::Point(index) => (path, index),
            PathGrip::Middle(index) => (split_segment(path, index), index + 1),
        };
        let at = path
            .world_points()
            .get(index)
            .map_or(world, |point| point.at());
        let grab = CanvasPoint::new(at.x - world.x, at.y - world.y);
        let original = Box::new(path);
        self.begin_gesture(Some(match grip {
            PathGrip::Point(index) if index == 0 || index == last => Gesture::Endpoint {
                original,
                end: usize::from(index != 0),
                current: at,
                grab,
                snap: modifiers.shift,
                detached: modifiers.ctrl,
                snapped: self.snaps.get_untracked(),
            },
            _ => Gesture::Bend {
                original,
                index,
                current: at,
                grab,
                snapped: self.snaps.get_untracked(),
            },
        }));
    }

    pub(crate) fn secondary_press(&self, press: PointerPress) {
        if self.previewing() {
            return;
        }
        let Some(world) = self.world_at(press.pos) else {
            return;
        };
        self.note_context_position(Some(world));
        let kept = match self.entity_at(world) {
            Some(id) => self.is_selected(id),
            None => self.within_selected(world),
        };
        if !kept {
            self.pick(world, false);
        }
    }

    pub(crate) fn drag(&self, press: PointerPress) {
        if self.previewing() || !self.pointer_held() {
            return;
        }
        let Some(world) = self.world_at(press.pos) else {
            return;
        };
        self.note_pointer(world, press.pointer);
        let modifiers = press.modifiers;
        self.settle_finger(press);
        match self.gesture.get_untracked() {
            Some(Gesture::Pan { grabbed }) => {
                if let Some(camera) = self.camera {
                    camera.drag(grabbed, press.pos);
                }
                return;
            }
            Some(Gesture::Erase { .. }) => {
                self.erase_toward(world, modifiers.alt);
                return;
            }
            Some(Gesture::Raster { .. }) => {
                self.drag_raster(world, modifiers.shift);
                return;
            }
            _ => {}
        }
        let scale = self.scale();
        let pen_step = 1.0 / scale;
        let predicted = press.predicted.and_then(|at| self.world_at(at));
        self.update_gesture(|gesture| match gesture {
            Gesture::Create {
                tool,
                start,
                current,
                pointer,
                from_center,
                detached,
                ..
            } => {
                *detached = modifiers.ctrl;
                if tool.draws_a_box() {
                    let delta = CanvasPoint::new(world.x - pointer.x, world.y - pointer.y);
                    if modifiers.ctrl {
                        start.x += delta.x;
                        start.y += delta.y;
                    } else {
                        current.x += delta.x;
                        current.y += delta.y;
                    }
                    *pointer = world;
                    *from_center = modifiers.alt;
                } else {
                    *current = match tool.draws_a_line() && modifiers.shift {
                        true => constrain_point_angle(*start, world, std::f32::consts::FRAC_PI_4),
                        false => world,
                    };
                }
            }
            Gesture::SelectBox {
                start,
                current,
                pointer,
                from_center,
                ..
            } => {
                let delta = CanvasPoint::new(world.x - pointer.x, world.y - pointer.y);
                if modifiers.ctrl {
                    start.x += delta.x;
                    start.y += delta.y;
                } else {
                    current.x += delta.x;
                    current.y += delta.y;
                }
                *pointer = world;
                *from_center = modifiers.alt;
            }
            Gesture::Lasso { points, .. } => {
                if points
                    .last()
                    .is_none_or(|last| distance(*last, world) * scale >= LASSO_STEP)
                {
                    points.push(world);
                }
            }
            // The board carries a move (`lift_move`).
            Gesture::Move { .. } | Gesture::Finger { .. } | Gesture::Pan { .. } => {}
            Gesture::Bend { current, grab, .. } => {
                *current = CanvasPoint::new(world.x + grab.x, world.y + grab.y);
            }
            Gesture::Endpoint {
                current,
                grab,
                snap,
                detached,
                ..
            } => {
                *current = CanvasPoint::new(world.x + grab.x, world.y + grab.y);
                *snap = modifiers.shift;
                *detached = modifiers.ctrl;
            }
            Gesture::Rotate {
                current,
                snap_angle,
                ..
            } => {
                *current = world;
                *snap_angle = modifiers.shift;
            }
            Gesture::Resize {
                current,
                grab,
                shift,
                scale_text,
                ..
            } => {
                *current = CanvasPoint::new(world.x + grab.x, world.y + grab.y);
                *scale_text = modifiers.alt;
                *shift = modifiers.shift;
            }
            Gesture::Erase { .. } | Gesture::Raster { .. } => {}
            Gesture::Pen {
                samples,
                predicted: tail,
                ink,
                ..
            } => {
                *tail = predicted;
                let pressure = match ink {
                    Some(ink) => ink.sample(press.pos, press.time),
                    None => pen_pressure(press),
                };
                if samples
                    .last()
                    .is_none_or(|last| distance(last.at(), world) > pen_step)
                {
                    samples.push(CanvasSample::new(world, pressure));
                }
            }
        });
    }

    pub(crate) fn release(&self) {
        if self.touching() {
            self.pointer.set(None);
        }
        self.hold_pointer(false);
        // The board drops or puts down a move it carries.
        if self.carries() {
            return;
        }
        if let Some(gesture) = self.take_gesture() {
            self.finish_gesture(gesture);
        }
        self.commit_writes();
    }

    /// The press was called off (a second finger came to move the canvas): as if it had not been.
    pub(crate) fn cancel(&self) {
        // The board puts down a move it carries.
        if self.carries() {
            return;
        }
        self.begin_gesture(None);
    }

    pub(crate) fn key(&self, press: KeyPress) -> bool {
        if self.previewing() || !press.pressed {
            return false;
        }
        if press.key == Key::Escape {
            if self.carries() {
                self.board().cancel();
            } else if matches!(
                self.gesture.get_untracked(),
                Some(Gesture::Erase { .. } | Gesture::Raster { .. })
            ) {
                self.begin_gesture(None);
            } else if !self.leave_group() {
                self.begin_gesture(None);
                self.put_down_tool();
            }
            return true;
        }
        // While the board carries the selection, its keys are the carry's and the rest wait.
        if self.carries() {
            return false;
        }
        let modifiers = press.modifiers;
        let nudge = match press.key {
            Key::ArrowLeft => Some((-1.0, 0.0)),
            Key::ArrowRight => Some((1.0, 0.0)),
            Key::ArrowUp => Some((0.0, -1.0)),
            Key::ArrowDown => Some((0.0, 1.0)),
            _ => None,
        };
        let selected = !self
            .selection
            .with_untracked(|selection| selection.is_empty());
        if let Some((x, y)) = nudge.filter(|_| selected) {
            let before = self.selected_unlocked();
            let amount = match modifiers.shift {
                true => 10.0,
                false => 1.0,
            };
            let snapped = self.snaps.get_untracked();
            let after = before
                .iter()
                .cloned()
                .map(|mut entity| {
                    entity.shift(CanvasPoint::new(x * amount, y * amount));
                    match snapped {
                        true => super::state::moved_to_whole_units(entity),
                        false => entity,
                    }
                })
                .collect();
            self.record_update(before, after);
            return true;
        }
        if press.key == Key::Enter && self.selection.get_untracked().len() == 1 {
            self.open_selected();
            return true;
        }
        // Plain, it is the eraser's.
        let hundred = press.key != Key::Zero || modifiers.command();
        self.delete_key(press) || hundred && self.camera.is_some_and(|camera| camera.key(press))
    }

    /// Whether `press` deletes what is selected, which it then does: on the canvas and in the layers.
    pub(crate) fn delete_key(&self, press: KeyPress) -> bool {
        if press.pressed
            && matches!(press.key, Key::Delete | Key::Backspace)
            && self.tool.get_untracked().selects()
            && !self.selection.get_untracked().is_empty()
        {
            self.run(CanvasCommand::Delete);
            return true;
        }
        false
    }

    pub(crate) fn add_at(&self, tool: Tool, center: CanvasPoint) {
        let boxed = |shape: CanvasShape, size: CanvasPoint| {
            CanvasEntity::new(shape, CanvasTransform::new(center, size, 0.0))
        };
        let line = || {
            CanvasEntity::path(&[
                CanvasPoint::new(center.x - 90.0, center.y),
                CanvasPoint::new(center.x + 90.0, center.y),
            ])
        };
        let entity = match tool {
            Tool::Rectangle => boxed(CanvasShape::Rectangle, CanvasPoint::new(180.0, 100.0)),
            Tool::Ellipse => boxed(CanvasShape::Ellipse, CanvasPoint::new(180.0, 100.0)),
            Tool::Diamond => boxed(CanvasShape::Diamond, CanvasPoint::new(180.0, 100.0)),
            Tool::Line | Tool::Arrow => line(),
            Tool::Text => {
                let mut text = boxed(CanvasShape::Text, CanvasPoint::new(180.0, 36.0));
                text.placeholder = "Text".into();
                text
            }
            Tool::Cursor
            | Tool::Box
            | Tool::Lasso
            | Tool::Pen
            | Tool::Eraser
            | Tool::Frame
            | Tool::Pixel(_) => {
                self.set_tool(tool);
                return;
            }
        };
        let mut entity = self.styled(entity);
        if tool == Tool::Arrow {
            entity.style.end_arrowhead = CanvasArrowhead::Arrow;
        }
        let at = entity.transform().center;
        self.add_entity(entity, at);
        self.put_down_tool();
    }
}

const LASSO_STEP: f32 = 4.0;

fn selection_frame_of(state: &CanvasState) -> Option<SelectionFrame> {
    super::state::selection_frame(&untrack(|| state.selected_members()))
}

fn pen_pressure(press: PointerPress) -> f32 {
    press
        .pen
        .map_or(PEN_PRESSURE, |pen| pen.pressure)
        .clamp(0.0, 1.0)
}
