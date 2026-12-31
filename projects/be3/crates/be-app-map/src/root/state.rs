use be_sdk_beui::beui::canvas::Camera;
use be_type_image::BlobFile as _;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::ValueDrag;
use be_sdk_beui::beui::{Image, Pos2, Rect, Vec2};
use be_sdk_beui::{Arrival, BlockFilter, DragHold, Editor, EditorExt, LiveExt, Waker, keep};
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};
use be_type_map::{Map, MapColor, MapContent, MapCoordinate, MapPoint, MapRegion};
use uuid::Uuid;

use crate::geo::{MapView, WORLD_POINTS};
use crate::tiles::{TileId, TileWorker};
use be_type_image::{ImageContent, ImageFile};
use be_worker_map::{TILE_PIXELS, TileLabel};
use beui::ClipItem;
use beui::clipboard::formats;

const MAX_SCALE: f32 = 32768.0;
const MAX_PREVIEW_WORLD: f64 = (WORLD_POINTS * MAX_SCALE) as f64;
/// How much larger a region is fitted, for what is beside it.
const MARGIN: f32 = 1.04;
const MAX_HELD_TILES: usize = 160;

#[derive(Clone)]
pub(crate) enum TileState {
    Loading,
    Ready {
        image: Image,
        labels: Rc<Vec<TileLabel>>,
    },
    Failed,
}

impl TileState {
    pub(crate) fn image(&self) -> Option<&Image> {
        match self {
            TileState::Ready { image, .. } => Some(image),
            _ => None,
        }
    }
}

struct MapInner {
    /// What a sidebar control's drag writes, held until it is kept (`drag_value`).
    hold: DragHold<MapContent>,
    worker: RefCell<Option<TileWorker>>,
    tiles: RefCell<HashMap<TileId, TileState>>,
    used: RefCell<HashMap<TileId, u64>>,
    uses: Cell<u64>,
    waker: RefCell<Waker>,
    dragged: Cell<Option<(Uuid, Vec2)>>,
    /// Where a press on the map itself last was, which goes with it.
    grabbed: Cell<Option<Pos2>>,
}

#[derive(Clone, Copy)]
pub(crate) struct MapState {
    editor: Editor,
    /// The editor's camera over the world; a preview has none.
    pub(crate) camera: Option<Camera>,
    /// The region the camera keeps fitted, a little inside its room: the first its previews show,
    /// until the person asks for another. The whole world without one.
    fitted: Signal<Option<MapRegion>>,
    pub(crate) points: Memo<Vec<MapPoint>>,
    pub(crate) preview_region: Memo<Option<MapRegion>>,
    pub(crate) displayed_region: Memo<MapRegion>,
    pub(crate) selected: Signal<Option<Uuid>>,
    pub(crate) last_error: Signal<Option<String>>,
    pub(crate) labels: Memo<Ready<HashMap<Uuid, BlockLabel>>>,
    /// Notified when the held tiles change (`with_tiles`).
    pub(crate) tiles_changed: Trigger,
    pub(crate) reloads: Trigger,
    inner: Stored<MapInner>,
}

impl MapState {
    pub(crate) fn new(editor: Editor, preview: bool) -> Self {
        let block = editor.content_signal::<MapContent>(editor.block_id());
        let points = block.project(|map| map.root().points());
        let preview_region = block.project(|map| map.root().preview_region);
        let displayed_region = block.project(|map| map.root().displayed_region());
        let selected = create_signal(None);
        let last_error = create_signal(None);
        let references = editor
            .blocks(BlockQuery::References(editor.block_id()))
            .signal();
        let labels = create_memo(move || {
            let types = editor.block_types().get();
            Ok(references
                .get()?
                .into_iter()
                .map(|reference: BlockInfo| (reference.id, reference.label(types.as_ref())))
                .collect())
        });
        let tiles_changed = create_trigger();
        let reloads = create_trigger();
        let fitted = create_signal(preview_region.get_untracked());
        let camera = (!preview).then(|| {
            let fit = move || {
                let world = MapView::WORLD.region_rect(MapRegion::WORLD);
                Some(fitted.get().map_or(world, |region| {
                    let area = MapView::WORLD.region_rect(region);
                    Rect::from_center_size(area.center(), area.size() * MARGIN)
                }))
            };
            let camera = Camera::new(fit)
                .fits_to(MAX_SCALE)
                .zooms_to(MAX_SCALE)
                .anchored(|looked| {
                    let zoom = super::tiles::tile_zoom(MapView::WORLD, looked.scale);
                    MapView::WORLD.tile_anchor(zoom, looked.center)
                });
            editor.camera(camera);
            editor.fit_with(move || {
                fitted.set(None);
                camera.fit();
            });
            camera
        });
        Self {
            editor,
            camera,
            fitted,
            points,
            preview_region,
            displayed_region,
            selected,
            last_error,
            labels,
            tiles_changed,
            reloads,
            inner: store(MapInner {
                hold: DragHold::new(block),
                worker: RefCell::new(None),
                tiles: RefCell::new(HashMap::new()),
                used: RefCell::new(HashMap::new()),
                uses: Cell::new(0),
                waker: RefCell::new(Waker::default()),
                dragged: Cell::new(None),
                grabbed: Cell::new(None),
            }),
        }
    }

    pub(crate) fn editor(&self) -> Editor {
        self.editor
    }

    pub(crate) fn block_id(&self) -> Uuid {
        self.editor.block_id()
    }

    pub(crate) fn with_tiles<R>(&self, read: impl FnOnce(&HashMap<TileId, TileState>) -> R) -> R {
        self.inner.with(|inner| read(&inner.tiles.borrow()))
    }

    pub(crate) fn select(&self, id: Option<Uuid>) {
        self.selected.set(id);
    }

    /// Shows the region its previews do.
    pub(crate) fn show_preview_region(&self) {
        if let (Some(camera), Some(region)) = (self.camera, self.preview_region.get_untracked()) {
            self.fitted.set(Some(region));
            camera.fit();
        }
    }

    pub(crate) fn reload_tiles(&self) {
        let inner = self.inner.value();
        if let Some(worker) = inner.worker.borrow_mut().take() {
            worker.forget();
        }
        inner.tiles.borrow_mut().clear();
        inner.used.borrow_mut().clear();
        self.last_error.set(None);
        self.bump();
        self.reloads.notify();
    }

    fn bump(&self) {
        self.tiles_changed.notify();
    }

    pub(crate) fn record(&self, edit: Edit) {
        // Every edit goes through the hold, so one made by another path while a sidebar
        // control is scrubbed (a point dragged on the map) lands in the scrub's hold too.
        self.inner.value().hold.operate(edit);
    }

    /// A sidebar control's drag starts or ends: what it writes between is held
    /// (`DragHold`).
    pub(crate) fn drag_value(&self, change: ValueDrag) {
        self.inner.value().hold.drag(change);
    }

    pub(crate) fn remove_point(&self, id: Uuid) {
        if self.selected.get_untracked() == Some(id) {
            self.selected.set(None);
        }
        self.record(Map::remove(&[id]));
    }

    pub(crate) fn add_point(&self, block_id: Uuid, position: MapCoordinate) {
        let point_id = Uuid::new_v4();
        self.record(Map::add(&MapPoint {
            id: point_id,
            block_id,
            position,
            color: MapColor::Default,
        }));
        self.selected.set(Some(point_id));
    }

    pub(crate) fn open_picker(
        self,
        at: Option<MapCoordinate>,
        anchor: impl Into<be_sdk_beui::PickAnchor>,
    ) {
        self.editor
            .pick_block(BlockFilter::default(), anchor, move |picked| {
                if self.inner.is_alive() {
                    self.place_picked(picked.block_id, at);
                }
            });
    }

    fn place_picked(&self, block_id: Uuid, at: Option<MapCoordinate>) {
        self.editor
            .set_parent(block_id, BlockParent::Block(self.block_id()));
        let position = at.unwrap_or_else(|| self.visible_center());
        self.add_point(block_id, position);
    }

    pub(crate) fn centre_on(&self, position: MapCoordinate) {
        if let Some(camera) = self.camera {
            let at = self.view().position(position);
            camera.reveal(Rect::from_center_size(at, Vec2::ZERO));
        }
    }

    /// What of the map is drawn, beneath what covers it too: none before it is laid out.
    pub(crate) fn drawn(&self) -> Option<Rect> {
        let drawn = match self.camera {
            Some(camera) => camera.drawn().get(),
            None => {
                let size = self.editor.world().get();
                let size = size.unwrap_or_else(|| self.editor.placed().get().size());
                Rect::from_min_size(Pos2::ZERO, size)
            }
        };
        drawn.is_positive().then_some(drawn)
    }

    /// Where the world is, in the points it is drawn in.
    pub(crate) fn view(&self) -> MapView {
        match self.camera {
            Some(camera) => MapView::WORLD.anchored(camera.anchor().get()),
            None => MapView::covering(
                self.displayed_region.get(),
                self.drawn().unwrap_or(Rect::ZERO),
                MAX_PREVIEW_WORLD,
            ),
        }
    }

    /// The region that shows clear of what covers the map.
    pub(crate) fn visible_region(&self) -> MapRegion {
        self.camera.map_or(MapRegion::WORLD, |camera| {
            untrack(|| self.view().region(camera.clear().get()))
        })
    }

    fn visible_center(&self) -> MapCoordinate {
        self.camera.map_or(MapRegion::WORLD.center(), |camera| {
            untrack(|| self.view().coordinate(camera.clear().get().center()))
        })
    }

    pub(crate) fn label_of(&self, block: Uuid) -> Ready<BlockLabel> {
        self.labels
            .get()?
            .get(&block)
            .cloned()
            .ok_or(Pending::Loading)
    }

    pub(crate) fn name_of(&self, block: Uuid) -> String {
        match self.label_of(block) {
            Ok(label) => label.name,
            Err(Pending::Loading) => "Loading…".to_owned(),
            Err(Pending::Failed(error)) => error,
        }
    }

    pub(crate) fn press(&self, camera: Camera, at: Pos2) {
        let inner = self.inner.value();
        let view = untrack(|| self.view());
        let points = self.points.get_untracked();
        let tip = |point: &MapPoint| camera.to_window(view.position(point.position));
        let hit = crate::points::point_at(&points, tip, at);
        inner.grabbed.set(hit.is_none().then_some(at));
        self.selected.set(hit);
        inner.dragged.set(hit.and_then(|id| {
            let point = points.iter().find(|point| point.id == id)?;
            Some((id, tip(point) - at))
        }));
    }

    pub(crate) fn drag(&self, camera: Camera, at: Pos2) {
        let inner = self.inner.value();
        if let Some(from) = inner.grabbed.get() {
            inner.grabbed.set(Some(at));
            camera.pan(at - from);
        }
        let Some((id, offset)) = inner.dragged.get() else {
            return;
        };
        let points = self.points.get_untracked();
        let Some(mut point) = points.iter().copied().find(|point| point.id == id) else {
            return;
        };
        let position = self.place_at(camera, at + offset);
        if position == point.position {
            return;
        }
        point.position = position;
        self.record(Map::update(&[point]));
    }

    pub(crate) fn release(&self) {
        let inner = self.inner.value();
        inner.dragged.take();
        inner.grabbed.take();
    }

    pub(crate) fn watch(self) {
        let inner = self.inner.value();
        let (waker, woken) = self.editor.on_wake(move || self.collect_tiles());
        keep(woken);
        *inner.waker.borrow_mut() = waker;
        let shown = create_signal(self.fitted.with_untracked(Option::is_some));
        create_effect(move || {
            if let Some(region) = self.preview_region.get().filter(|_| !shown.get_untracked()) {
                shown.set(true);
                self.fitted.set(Some(region));
            }
        });
    }

    /// Whether what is dragged in from elsewhere can go on the map.
    pub(crate) fn takes(&self, arrival: &Arrival) -> bool {
        self.editor.editable().current()
            && (arrival.files().is_some() || arrival.blocks_into(self.block_id()).is_some())
    }

    /// The place on the map at `at`, in the window's points.
    pub(crate) fn place_at(&self, camera: Camera, at: Pos2) -> MapCoordinate {
        untrack(|| self.view()).coordinate(camera.to_world(at))
    }

    /// Puts what was dragged in from elsewhere on the map at `base`, each a step on from the
    /// one before.
    pub(crate) fn take_arrival(&self, arrival: &Arrival, base: MapCoordinate) {
        let visible = self.visible_region();
        let step = (visible.east - visible.west) * 0.03;
        let stepped = |index: usize| {
            MapCoordinate::new(
                base.longitude + step * index as f64,
                base.latitude - step * index as f64,
            )
        };
        for (index, block) in arrival.blocks().into_iter().flatten().enumerate() {
            self.editor
                .set_parent(block.id, BlockParent::Block(self.block_id()));
            self.add_point(block.id, stepped(index));
        }
        for (index, file) in arrival.files().into_iter().flatten().enumerate() {
            self.import(
                ImageFile::from_stored(file.name, file.stored),
                stepped(index),
            );
        }
    }

    pub(crate) fn take_paste(&self, pasted: ClipItem) {
        if pasted.format == formats::PNG {
            self.import(
                ImageFile::from_file("Pasted Image.png", pasted.data),
                self.visible_center(),
            );
        }
    }

    fn import(&self, image: ImageContent, position: MapCoordinate) {
        let created = self.editor.create(&image, self.editor.here());
        self.add_point(created, position);
    }

    pub(crate) fn unwant_tile(&self, id: TileId) {
        let Some(inner) = self.inner.try_value() else {
            return;
        };
        if !matches!(inner.tiles.borrow().get(&id), Some(TileState::Loading)) {
            return;
        }
        let cancelled = inner
            .worker
            .borrow_mut()
            .as_mut()
            .is_some_and(|worker| worker.cancel(id));
        if cancelled {
            inner.tiles.borrow_mut().remove(&id);
        }
    }

    pub(crate) fn use_tiles(&self, shown: &[TileId]) {
        let inner = self.inner.value();
        let uses = inner.uses.get() + 1;
        inner.uses.set(uses);
        let mut used = inner.used.borrow_mut();
        for tile in shown {
            let mut held = Some(*tile);
            while let Some(tile) = held {
                used.insert(tile, uses);
                held = tile.parent();
            }
        }
        let mut tiles = inner.tiles.borrow_mut();
        if tiles.len() <= MAX_HELD_TILES {
            return;
        }
        let mut idle: Vec<(u64, TileId)> = tiles
            .iter()
            .filter(|(_, state)| !matches!(state, TileState::Loading))
            .map(|(id, _)| (used.get(id).copied().unwrap_or(0), *id))
            .filter(|(last, _)| *last != uses)
            .collect();
        idle.sort_unstable_by_key(|(last, id)| (*last, id.zoom, id.x, id.y));
        let excess = tiles.len() - MAX_HELD_TILES;
        for (_, id) in idle.into_iter().take(excess) {
            tiles.remove(&id);
            used.remove(&id);
        }
    }

    pub(crate) fn want_tile(&self, id: TileId) {
        let inner = self.inner.value();
        let mut tiles = inner.tiles.borrow_mut();
        if tiles.contains_key(&id) {
            return;
        }
        tiles.insert(id, TileState::Loading);
        drop(tiles);
        let editor = self.editor;
        let mut worker = inner.worker.borrow_mut();
        let worker = worker.get_or_insert_with(|| TileWorker::spawn(inner.waker.borrow().clone()));
        worker.request(id);
        worker.dispatch(editor);
    }

    fn collect_tiles(&self) {
        let inner = self.inner.value();
        let editor = self.editor;
        let results = match inner.worker.borrow_mut().as_mut() {
            Some(worker) => worker.poll(editor),
            None => return,
        };
        if results.is_empty() {
            return;
        }
        for result in results {
            let state = match result.result {
                Ok(raster) => TileState::Ready {
                    image: Image::from_rgba(TILE_PIXELS as u32, TILE_PIXELS as u32, raster.pixels),
                    labels: Rc::new(raster.labels),
                },
                Err(message) => {
                    self.last_error.set(Some(message));
                    TileState::Failed
                }
            };
            inner.tiles.borrow_mut().insert(result.id, state);
        }
        self.bump();
    }
}
