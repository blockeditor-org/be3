pub(crate) mod rows;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::marker::PhantomData;
use std::ops::Range;
use std::sync::Arc;

use be_wasm_schema::{Decode, Describer, Encode, Error, ErrorKind, Schema, Wire, Writer};

use crate::{
    Change, FieldRef, Object, ObjectId, ReadWhole, Reading, Shape, Tree, Value, field::Field,
};

/// The most bytes the tiles of a grid take: 4096 by 4096 cells of four bytes each, wherever their
/// tiles begin.
const LARGEST_GRID: u64 = {
    let side = 4096 + TILE as u64;
    side * side * 4
};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl Bounds {
    pub const fn new(left: i32, top: i32, width: u32, height: u32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        self.index(x, y).is_some()
    }

    pub fn index(self, x: i32, y: i32) -> Option<usize> {
        let column = u32::try_from(i64::from(x) - i64::from(self.left)).ok()?;
        let row = u32::try_from(i64::from(y) - i64::from(self.top)).ok()?;
        (column < self.width && row < self.height)
            .then(|| row as usize * self.width as usize + column as usize)
    }

    pub fn area(self) -> usize {
        self.width as usize * self.height as usize
    }

    /// Whether a grid of cells of `size` bytes may be this large: a few bytes of an edit could
    /// ask for any size, and every replica would make it.
    pub(crate) fn fits(self, size: u8) -> bool {
        // Its rows are walked though they have no columns, so neither side counts as less than one.
        let [across, down] = [(self.left, self.width), (self.top, self.height)]
            .map(|(start, length)| Tiles::along(start, length.max(1)) as u64 * TILE as u64);
        across
            .checked_mul(down)
            .and_then(|cells| cells.checked_mul(u64::from(size.max(1))))
            .is_some_and(|bytes| bytes <= LARGEST_GRID)
    }

    pub fn points(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.height).flat_map(move |row| {
            (0..self.width).map(move |column| {
                (
                    self.left.saturating_add_unsigned(column),
                    self.top.saturating_add_unsigned(row),
                )
            })
        })
    }
}

/// The side of the squares a grid keeps and saves its cells in, so that an edit writes again only
/// those it is in.
const TILE: usize = 64;

/// The cells of a grid, in tiles counted from the origin of its coordinates, so other bounds leave
/// a tile as it was. A tile of blank cells is not kept, and those outside the bounds are blank.
#[derive(Clone, Debug, Default, Eq)]
pub struct Cells {
    size: u8,
    bounds: Bounds,
    /// Those the bounds touch, row by row.
    tiles: Arc<Vec<Option<Tile>>>,
}

type Tile = Arc<[u8]>;

/// The tiles some bounds touch.
#[derive(Clone, Copy)]
struct Tiles {
    left: i32,
    top: i32,
    columns: usize,
    rows: usize,
}

impl Tiles {
    fn of(bounds: Bounds) -> Self {
        let empty = bounds.width == 0 || bounds.height == 0;
        let along = |start, length| if empty { 0 } else { Self::along(start, length) };
        Self {
            left: bounds.left.div_euclid(TILE as i32),
            top: bounds.top.div_euclid(TILE as i32),
            columns: along(bounds.left, bounds.width),
            rows: along(bounds.top, bounds.height),
        }
    }

    /// How many tiles `length` cells from `start` on are in.
    fn along(start: i32, length: u32) -> usize {
        let inside = start.rem_euclid(TILE as i32) as u64;
        (inside + u64::from(length)).div_ceil(TILE as u64) as usize
    }

    fn count(self) -> usize {
        self.columns * self.rows
    }

    /// The tile at a column and row counted from the origin.
    fn index(self, (column, row): (i32, i32)) -> Option<usize> {
        let column = usize::try_from(i64::from(column) - i64::from(self.left)).ok()?;
        let row = usize::try_from(i64::from(row) - i64::from(self.top)).ok()?;
        (column < self.columns && row < self.rows).then(|| row * self.columns + column)
    }

    fn at(self, index: usize) -> (i32, i32) {
        (
            self.left + (index % self.columns) as i32,
            self.top + (index / self.columns) as i32,
        )
    }

    fn iter(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.count()).map(move |index| self.at(index))
    }
}

/// The tile a cell is in, and which of its cells that is.
fn placed(x: i32, y: i32) -> ((i32, i32), usize) {
    let side = TILE as i32;
    let tile = (x.div_euclid(side), y.div_euclid(side));
    let inside = y.rem_euclid(side) as usize * TILE + x.rem_euclid(side) as usize;
    (tile, inside)
}

/// The columns and rows of `bounds` that a tile has, as far as an `i32` counts them.
fn stretch((column, row): (i32, i32), bounds: Bounds) -> [Range<i64>; 2] {
    let within = |tile: i32, start: i32, length: u32| {
        let first = i64::from(tile) * TILE as i64;
        let start = i64::from(start);
        let end = (start + i64::from(length)).min(i64::from(i32::MAX) + 1);
        first.max(start)..(first + TILE as i64).min(end)
    };
    [
        within(column, bounds.left, bounds.width),
        within(row, bounds.top, bounds.height),
    ]
}

/// The cells of `bounds` that a tile has, each with which of the tile's it is.
fn cells_of(tile: (i32, i32), bounds: Bounds) -> impl Iterator<Item = (usize, i32, i32)> {
    let [across, down] = stretch(tile, bounds);
    down.flat_map(move |y| {
        (across.clone()).map(move |x| (placed(x as i32, y as i32).1, x as i32, y as i32))
    })
}

/// Cells as they are written: each tile that is not blank in one of the two lists, by which takes
/// fewer bytes (`rows`), and each list row by row. A cell is blank when all its bytes are zero, and
/// so is every one that no tile says anything of; those outside the bounds are.
#[derive(Schema)]
#[schema(unfrozen, gains_critical)]
struct StoredCells<'a> {
    cell_size: u8,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    tiles: Vec<StoredTile<'a>>,
    flat: Vec<StoredFlat<'a>>,
}

#[derive(Schema)]
#[schema(unfrozen, gains_critical)]
struct StoredTile<'a> {
    /// Counted in tiles from the origin.
    column: i32,
    row: i32,
    /// `TILE` rows of `TILE` cells, one after another.
    cells: &'a [u8],
}

/// A tile with few colors.
#[derive(Schema)]
#[schema(unfrozen, gains_critical)]
struct StoredFlat<'a> {
    column: i32,
    row: i32,
    /// As `rows` says.
    rows: Cow<'a, [u8]>,
}

impl Encode for Cells {
    const WIRE: Wire = <StoredCells<'_> as Encode>::WIRE;
    const FROZEN: bool = <StoredCells<'_> as Encode>::FROZEN;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        let Bounds {
            left,
            top,
            width,
            height,
        } = self.bounds;
        let mut tiles = Vec::new();
        let mut flat = Vec::new();
        for ((column, row), cells) in self.kept() {
            match rows::pack(cells, self.size) {
                Some(rows) => flat.push(StoredFlat {
                    column,
                    row,
                    rows: rows.into(),
                }),
                None => tiles.push(StoredTile { column, row, cells }),
            }
        }
        StoredCells {
            cell_size: self.size,
            left,
            top,
            width,
            height,
            tiles,
            flat,
        }
        .encode(w)
    }

    fn describe(d: &mut Describer) -> be_wasm_schema::Shape {
        StoredCells::describe(d)
    }

    fn examples(_: u32) -> Vec<Self> {
        let mut cells = Self::blank(1, Bounds::new(-1, 2, 2, 1));
        cells.set(-1, 2, &[3]);
        cells.set(0, 2, &[4]);
        vec![cells]
    }
}

impl<'de> Decode<'de> for Cells {
    fn decode(value: be_wasm_schema::Value<'de>) -> Result<Self, Error> {
        let malformed = || Error::new(ErrorKind::OutOfRange);
        let stored = StoredCells::decode(value)?;
        let bounds = Bounds::new(stored.left, stored.top, stored.width, stored.height);
        if !bounds.fits(stored.cell_size) {
            return Err(malformed());
        }
        let spread = Tiles::of(bounds);
        let mut tiles = vec![None; spread.count()];
        let mut next = 0;
        for tile in stored.tiles {
            let index = spread.index((tile.column, tile.row));
            let index = index.filter(|index| *index >= next).ok_or_else(malformed)?;
            next = index + 1;
            let whole = tile.cells.len() == TILE * TILE * usize::from(stored.cell_size);
            if !whole || is_blank(tile.cells) || rows::pack(tile.cells, stored.cell_size).is_some()
            {
                return Err(malformed());
            }
            tiles[index] = Some(Tile::from(tile.cells));
        }
        // Many are of one color, which are kept once.
        let mut read: HashMap<&[u8], Tile> = HashMap::new();
        let mut next = 0;
        for tile in &stored.flat {
            let index = spread.index((tile.column, tile.row));
            let index = index
                .filter(|index| *index >= next && tiles[*index].is_none())
                .ok_or_else(malformed)?;
            next = index + 1;
            tiles[index] = Some(match read.get(&*tile.rows) {
                Some(tile) => Tile::clone(tile),
                None => {
                    let cells = rows::unpack(&tile.rows, stored.cell_size).ok_or_else(malformed)?;
                    let cells = Tile::from(cells);
                    read.insert(&tile.rows, Tile::clone(&cells));
                    cells
                }
            });
        }
        let cells = Self {
            size: stored.cell_size,
            bounds,
            tiles: Arc::new(tiles),
        };
        // One with cells outside the bounds would not be equal to the same grid without them.
        match cells.within(bounds) == cells {
            true => Ok(cells),
            false => Err(malformed()),
        }
    }
}

impl PartialEq for Cells {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.bounds == other.bounds
            && (Arc::ptr_eq(&self.tiles, &other.tiles)
                || (self.tiles.iter().zip(other.tiles.iter()))
                    .all(|(tile, other)| same(tile, other)))
    }
}

/// How many bytes were looked at for being blank, for the test that counts what clearing costs.
#[cfg(test)]
pub(crate) mod counted {
    thread_local! {
        pub(crate) static SCANNED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
}

fn is_blank(cells: &[u8]) -> bool {
    #[cfg(test)]
    counted::SCANNED.with(|scanned| scanned.set(scanned.get() + cells.len()));
    cells.iter().all(|byte| *byte == 0)
}

fn same(tile: &Option<Tile>, other: &Option<Tile>) -> bool {
    match (tile, other) {
        (Some(tile), Some(other)) => Arc::ptr_eq(tile, other) || tile == other,
        (None, None) => true,
        _ => false,
    }
}

impl Cells {
    pub(crate) fn blank(size: u8, bounds: Bounds) -> Self {
        Self {
            size,
            bounds,
            tiles: Arc::new(vec![None; Tiles::of(bounds).count()]),
        }
    }

    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// Whether it may be reshaped to `bounds`.
    pub(crate) fn takes(&self, bounds: Bounds) -> bool {
        bounds.fits(self.size)
    }

    pub(crate) fn emptied(&self) -> Self {
        Self::blank(self.size, Bounds::default())
    }

    /// Its cells row by row, one after another.
    pub fn bytes(&self) -> Vec<u8> {
        let size = usize::from(self.size);
        let mut bytes = vec![0; self.bounds.area() * size];
        for (at, tile) in self.kept() {
            let [across, down] = stretch(at, self.bounds);
            let run = (across.end - across.start) as usize * size;
            for y in down {
                let (x, y) = (across.start as i32, y as i32);
                let to = self.bounds.index(x, y).expect("the cell is in the bounds") * size;
                let from = placed(x, y).1 * size;
                bytes[to..to + run].copy_from_slice(&tile[from..from + run]);
            }
        }
        bytes
    }

    /// The tiles it keeps, row by row, each with its column and row.
    fn kept(&self) -> impl Iterator<Item = ((i32, i32), &[u8])> {
        let spread = Tiles::of(self.bounds);
        let tiles = self.tiles.iter().enumerate();
        tiles.filter_map(move |(index, tile)| Some((spread.at(index), &**tile.as_ref()?)))
    }

    fn tile(&self, at: (i32, i32)) -> &Option<Tile> {
        let index = Tiles::of(self.bounds).index(at);
        index.map_or(&None, |index| &self.tiles[index])
    }

    fn cell<'a>(&self, tile: &'a Option<Tile>, inside: usize) -> &'a [u8] {
        const BLANK: [u8; u8::MAX as usize] = [0; u8::MAX as usize];
        let size = usize::from(self.size);
        match tile {
            Some(cells) => &cells[inside * size..(inside + 1) * size],
            None => &BLANK[..size],
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&[u8]> {
        let (at, inside) = placed(x, y);
        (self.bounds.contains(x, y)).then(|| self.cell(self.tile(at), inside))
    }

    fn set(&mut self, x: i32, y: i32, value: &[u8]) -> bool {
        let changed = self.put(x, y, value);
        if changed && is_blank(value) {
            self.drop_blank([placed(x, y).0]);
        }
        changed
    }

    /// `set`, which may leave a tile of blank cells behind where `value` is blank.
    fn put(&mut self, x: i32, y: i32, value: &[u8]) -> bool {
        if value.len() != usize::from(self.size) || self.get(x, y).is_none_or(|held| held == value)
        {
            return false;
        }
        let (at, inside) = placed(x, y);
        let index = Tiles::of(self.bounds).index(at);
        let index = index.expect("the cell is in the bounds");
        let tile = &mut Arc::make_mut(&mut self.tiles)[index];
        let tile = tile.get_or_insert_with(|| blank_tile(self.size).into());
        let from = inside * value.len();
        Arc::make_mut(tile)[from..from + value.len()].copy_from_slice(value);
        true
    }

    fn drop_blank(&mut self, tiles: impl IntoIterator<Item = (i32, i32)>) {
        let spread = Tiles::of(self.bounds);
        for index in tiles.into_iter().filter_map(|at| spread.index(at)) {
            if self.tiles[index].as_deref().is_some_and(is_blank) {
                Arc::make_mut(&mut self.tiles)[index] = None;
            }
        }
    }

    pub(crate) fn paint(&mut self, cells: &[Paint]) -> bool {
        let mut changed = false;
        let mut blanked = BTreeSet::new();
        for cell in cells {
            if let Some(expected) = &cell.expected
                && self.get(cell.x, cell.y) != Some(expected.as_slice())
            {
                continue;
            }
            if self.put(cell.x, cell.y, &cell.value) {
                changed = true;
                if is_blank(&cell.value) {
                    blanked.insert(placed(cell.x, cell.y).0);
                }
            }
        }
        self.drop_blank(blanked);
        changed
    }

    /// The same cells in other bounds, those outside them left out.
    fn within(&self, bounds: Bounds) -> Self {
        let tile = |at| {
            let held = self.tile(at).as_ref()?;
            if (stretch(at, bounds).iter()).all(|cells| cells.end - cells.start == TILE as i64) {
                return Some(Tile::clone(held));
            }
            let size = usize::from(self.size);
            let mut kept = blank_tile(self.size);
            for (inside, ..) in cells_of(at, bounds) {
                let cell = inside * size..(inside + 1) * size;
                kept[cell.clone()].copy_from_slice(&held[cell]);
            }
            (!is_blank(&kept)).then(|| kept.into())
        };
        Self {
            size: self.size,
            bounds,
            tiles: Arc::new(Tiles::of(bounds).iter().map(tile).collect()),
        }
    }

    pub(crate) fn reshape(&mut self, bounds: Bounds) -> bool {
        if bounds == self.bounds {
            return false;
        }
        *self = self.within(bounds);
        true
    }

    pub(crate) fn inverse_paint(&self, cells: &[Paint]) -> (Vec<Paint>, Vec<Paint>) {
        let mut scratch = self.clone();
        let mut back = Vec::new();
        let mut forward = Vec::new();
        for cell in cells {
            let Some(held) = scratch.get(cell.x, cell.y).map(<[u8]>::to_vec) else {
                continue;
            };
            if cell
                .expected
                .as_ref()
                .is_some_and(|expected| *expected != held)
                || held == cell.value
                || cell.value.len() != held.len()
            {
                continue;
            }
            back.push(Paint {
                x: cell.x,
                y: cell.y,
                expected: Some(cell.value.clone()),
                value: held.clone(),
            });
            forward.push(Paint {
                x: cell.x,
                y: cell.y,
                expected: Some(held),
                value: cell.value.clone(),
            });
            scratch.put(cell.x, cell.y, &cell.value);
        }
        (back, forward)
    }

    /// What holds in `self` where `other` has something else, with what that is. Its cells outside
    /// its bounds count as blank, and so do all of one whose cells are of another size.
    pub(crate) fn unlike<'a>(
        &'a self,
        other: &'a Self,
    ) -> impl Iterator<Item = (i32, i32, &'a [u8], &'a [u8])> {
        Tiles::of(self.bounds).iter().flat_map(move |at| {
            let others = match other.size == self.size {
                true => other.tile(at),
                false => &None,
            };
            let tile = self.tile(at);
            let cells = (!same(tile, others)).then(|| cells_of(at, self.bounds));
            cells
                .into_iter()
                .flatten()
                .filter_map(move |(inside, x, y)| {
                    let (value, other) = (self.cell(tile, inside), self.cell(others, inside));
                    (value != other).then_some((x, y, value, other))
                })
        })
    }

    pub(crate) fn outside(&self, bounds: Bounds) -> Vec<Paint> {
        let blank = self.emptied();
        let painted = self.unlike(&blank);
        painted
            .filter(|(x, y, ..)| !bounds.contains(*x, *y))
            .map(|(x, y, value, blank)| Paint {
                x,
                y,
                expected: Some(blank.to_vec()),
                value: value.to_vec(),
            })
            .collect()
    }

    pub(crate) fn merge(
        base: &Self,
        ours: &Self,
        theirs: &Self,
        conflicts: &mut crate::merge::Conflicts,
    ) -> Self {
        let bounds = if ours.bounds == base.bounds {
            theirs.bounds
        } else if theirs.bounds == base.bounds || theirs.bounds == ours.bounds {
            ours.bounds
        } else {
            *conflicts.settle(&ours.bounds, &theirs.bounds)
        };
        let cropped_away = [ours, theirs].into_iter().any(|side| {
            let changed = side.unlike(base);
            changed.into_iter().any(|(x, y, ..)| !bounds.contains(x, y))
        });
        if cropped_away {
            conflicts.count += 1;
        }
        let mut merged = ours.within(bounds);
        let (base, theirs) = (base.within(bounds), theirs.within(bounds));
        let mut blanked = BTreeSet::new();
        for (x, y, other, before) in theirs.unlike(&base) {
            let mine = merged.get(x, y).expect("the cell is in the bounds");
            let value = if mine == before || mine == other {
                other
            } else {
                *conflicts.settle(&mine, &other)
            }
            .to_vec();
            merged.put(x, y, &value);
            if is_blank(&value) {
                blanked.insert(placed(x, y).0);
            }
        }
        merged.drop_blank(blanked);
        merged
    }
}

fn blank_tile(size: u8) -> Vec<u8> {
    vec![0; TILE * TILE * usize::from(size)]
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Paint {
    pub x: i32,
    pub y: i32,
    pub expected: Option<Vec<u8>>,
    pub value: Vec<u8>,
}

pub trait Cell: Copy + PartialEq {
    const SIZE: u8;

    fn to_bytes(self) -> Vec<u8>;

    fn from_bytes(bytes: &[u8]) -> Self;
}

impl<const N: usize> Cell for [u8; N] {
    const SIZE: u8 = N as u8;

    fn to_bytes(self) -> Vec<u8> {
        self.to_vec()
    }

    fn from_bytes(bytes: &[u8]) -> Self {
        bytes.try_into().unwrap_or([0; N])
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Grid<T> {
    cells: Cells,
    marker: PhantomData<fn() -> T>,
}

impl<T: Cell> Default for Grid<T> {
    fn default() -> Self {
        Self::new(Bounds::default())
    }
}

impl<T: Cell> Grid<T> {
    pub fn new(bounds: Bounds) -> Self {
        Self {
            cells: Cells::blank(T::SIZE, bounds),
            marker: PhantomData,
        }
    }

    pub fn bounds(&self) -> Bounds {
        self.cells.bounds
    }

    /// Its cells row by row, one after another.
    pub fn bytes(&self) -> Vec<u8> {
        self.cells.bytes()
    }

    pub fn get(&self, x: i32, y: i32) -> Option<T> {
        self.cells.get(x, y).map(T::from_bytes)
    }

    pub fn set(&mut self, x: i32, y: i32, value: T) {
        self.cells.set(x, y, &value.to_bytes());
    }
}

impl<T: Cell> ReadWhole for Grid<T> {}

impl<T: Cell> Field for Grid<T> {
    type Stored = Cells;

    fn from_stored(cells: Cells) -> Self {
        Self::read(Reading::whole(&Tree::default()), &Value::Grid(cells))
    }

    fn blank() -> Value {
        Value::Grid(Cells::blank(T::SIZE, Bounds::default()))
    }

    fn shape() -> Shape {
        Shape::Grid
    }

    fn read(_reading: Reading<'_>, value: &Value) -> Self {
        match value {
            Value::Grid(cells) if cells.size == T::SIZE => Self {
                cells: cells.clone(),
                marker: PhantomData,
            },
            _ => Self::default(),
        }
    }

    fn write(&self, _owner: ObjectId, _field: u16, _out: &mut Vec<(ObjectId, Object)>) -> Value {
        Value::Grid(self.cells.clone())
    }
}

impl<M, T: Cell> FieldRef<M, Grid<T>> {
    pub fn paint(self, object: ObjectId, cells: impl IntoIterator<Item = (i32, i32, T)>) -> Change {
        Change::Paint {
            object,
            field: self.index(),
            cells: cells
                .into_iter()
                .map(|(x, y, value)| Paint {
                    x,
                    y,
                    expected: None,
                    value: value.to_bytes(),
                })
                .collect(),
        }
    }

    pub fn reshape(self, object: ObjectId, bounds: Bounds) -> Change {
        Change::Reshape {
            object,
            field: self.index(),
            expected: None,
            bounds,
            cells: Vec::new(),
        }
    }
}
