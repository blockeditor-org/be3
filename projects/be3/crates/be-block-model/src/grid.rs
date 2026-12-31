pub(crate) mod rows;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
            .map(|(start, length)| tiles_along(start, length.max(1)) * TILE as u64);
        let few = across
            .checked_mul(down)
            .and_then(|cells| cells.checked_mul(u64::from(size.max(1))))
            .is_some_and(|bytes| bytes <= LARGEST_GRID);
        size <= LARGEST_CELL && few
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

/// The most bytes a cell takes, so that a few bytes can't ask for a tile of many.
const LARGEST_CELL: u8 = 4;

/// The cells of a grid, in tiles counted from the origin of its coordinates, so other bounds leave
/// a tile as it was. A tile of blank cells is not kept, and those outside the bounds are blank.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Cells {
    size: u8,
    bounds: Bounds,
    tiles: Arc<BTreeMap<At, Tile>>,
}

#[derive(Clone, Debug, Eq)]
struct Tile(Arc<[u8]>);

impl PartialEq for Tile {
    /// One that two grids share is not read to tell that it is the same.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

/// Where a tile is, counted in tiles from the origin: that of the cell at -1, -1 is at -1, -1. They
/// are in order row by row.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct At {
    row: i32,
    column: i32,
}

/// How many tiles `length` cells from `start` on are in.
fn tiles_along(start: i32, length: u32) -> u64 {
    let inside = start.rem_euclid(TILE as i32) as u64;
    (inside + u64::from(length)).div_ceil(TILE as u64)
}

/// The tile a cell is in, and which of its cells that is.
fn placed(x: i32, y: i32) -> (At, usize) {
    let side = TILE as i32;
    let tile = At {
        row: y.div_euclid(side),
        column: x.div_euclid(side),
    };
    let inside = y.rem_euclid(side) as usize * TILE + x.rem_euclid(side) as usize;
    (tile, inside)
}

/// The columns and rows of `bounds` that a tile has, as far as an `i32` counts them.
fn stretch(at: At, bounds: Bounds) -> [Range<i64>; 2] {
    let within = |tile: i32, start: i32, length: u32| {
        let first = i64::from(tile) * TILE as i64;
        let start = i64::from(start);
        let end = (start + i64::from(length)).min(i64::from(i32::MAX) + 1);
        first.max(start)..(first + TILE as i64).min(end)
    };
    [
        within(at.column, bounds.left, bounds.width),
        within(at.row, bounds.top, bounds.height),
    ]
}

/// The cells of `bounds` that a tile has, each with which of the tile's it is.
fn cells_of(at: At, bounds: Bounds) -> impl Iterator<Item = (usize, i32, i32)> {
    let [across, down] = stretch(at, bounds);
    down.flat_map(move |y| {
        (across.clone()).map(move |x| (placed(x as i32, y as i32).1, x as i32, y as i32))
    })
}

/// Cells as they are written, in tiles of `TILE` by `TILE`, which is 64. The tile at a column and
/// row has the cells from 64 times those on, so the cell at -1, -1 is in the tile at -1, -1. A cell
/// is blank when all its bytes are zero. A tile of blank cells is not written, and those of a
/// tile that are outside the bounds are blank. A cell's column and row are at most those an `i32`
/// counts to: bounds that reach further have no cells there.
///
/// A tile is in `flat` if its rows, as `rows` writes them, take at most an eighth of the bytes its
/// cells do, which is 512 for each byte of a cell, and in `tiles` otherwise. Each list has its tiles
/// row by row and, in a row, by column, none of them twice. Tiles written in any other way are not
/// read, nor are cells of more than `LARGEST_CELL` bytes each, which is 4, nor a grid whose bounds touch
/// so many tiles, at least one each way, that all their cells would take more than `LARGEST_GRID`
/// bytes, which is 69,222,400.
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
    /// Its rows from the top, each from the left, one cell after another.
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
        for (&At { row, column }, cells) in &*self.tiles {
            let cells = &*cells.0;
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
        let size = stored.cell_size;
        let inside = |at| stretch(at, bounds).iter().all(|cells| !cells.is_empty());
        let mut tiles = BTreeMap::new();
        let mut last = None;
        for StoredTile { column, row, cells } in stored.tiles {
            let at = At { row, column };
            let whole = cells.len() == TILE * TILE * usize::from(size);
            let fits = whole && inside(at) && last < Some(at);
            if !fits || is_blank(cells) || rows::pack(cells, size).is_some() {
                return Err(malformed());
            }
            tiles.insert(at, Tile(cells.into()));
            last = Some(at);
        }
        // Many are of one color, which are kept once.
        let mut read: HashMap<&[u8], Tile> = HashMap::new();
        let mut last = None;
        for StoredFlat { column, row, rows } in &stored.flat {
            let at = At {
                row: *row,
                column: *column,
            };
            if !inside(at) || last >= Some(at) || tiles.contains_key(&at) {
                return Err(malformed());
            }
            let tile = match read.get(&**rows) {
                Some(tile) => Tile::clone(tile),
                None => {
                    let cells = rows::unpack(rows, size).ok_or_else(malformed)?;
                    let tile = Tile(cells.into());
                    read.insert(rows, Tile::clone(&tile));
                    tile
                }
            };
            tiles.insert(at, tile);
            last = Some(at);
        }
        let cells = Self {
            size,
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

impl Cells {
    pub(crate) fn blank(size: u8, bounds: Bounds) -> Self {
        Self {
            size,
            bounds,
            tiles: Arc::default(),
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
        for (at, tile) in &*self.tiles {
            let [across, down] = stretch(*at, self.bounds);
            let run = (across.end - across.start) as usize * size;
            for y in down {
                let (x, y) = (across.start as i32, y as i32);
                let to = self.bounds.index(x, y).expect("the cell is in the bounds") * size;
                let from = placed(x, y).1 * size;
                bytes[to..to + run].copy_from_slice(&tile.0[from..from + run]);
            }
        }
        bytes
    }

    fn cell<'a>(&self, tile: Option<&'a Tile>, inside: usize) -> &'a [u8] {
        const BLANK: [u8; LARGEST_CELL as usize] = [0; LARGEST_CELL as usize];
        let size = usize::from(self.size);
        match tile {
            Some(cells) => &cells.0[inside * size..(inside + 1) * size],
            None => &BLANK[..size],
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<&[u8]> {
        let (at, inside) = placed(x, y);
        (self.bounds.contains(x, y)).then(|| self.cell(self.tiles.get(&at), inside))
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
        let tile = Arc::make_mut(&mut self.tiles).entry(at);
        let tile = tile.or_insert_with(|| Tile(blank_tile(self.size).into()));
        let from = inside * value.len();
        Arc::make_mut(&mut tile.0)[from..from + value.len()].copy_from_slice(value);
        true
    }

    fn drop_blank(&mut self, tiles: impl IntoIterator<Item = At>) {
        for at in tiles {
            if self.tiles.get(&at).is_some_and(|tile| is_blank(&tile.0)) {
                Arc::make_mut(&mut self.tiles).remove(&at);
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
        let tile = |(at, held): (&At, &Tile)| {
            let has = stretch(*at, bounds);
            if has.iter().any(Range::is_empty) {
                return None;
            }
            if (has.iter()).all(|cells| cells.end - cells.start == TILE as i64) {
                return Some((*at, Tile::clone(held)));
            }
            let size = usize::from(self.size);
            let mut kept = blank_tile(self.size);
            for (inside, ..) in cells_of(*at, bounds) {
                let cell = inside * size..(inside + 1) * size;
                kept[cell.clone()].copy_from_slice(&held.0[cell]);
            }
            (!is_blank(&kept)).then(|| (*at, Tile(kept.into())))
        };
        Self {
            size: self.size,
            bounds,
            tiles: Arc::new(self.tiles.iter().filter_map(tile).collect()),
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
        let others = (other.size == self.size).then_some(&*other.tiles);
        let places: BTreeSet<At> = (self.tiles.keys())
            .chain(others.into_iter().flat_map(BTreeMap::keys))
            .copied()
            .collect();
        places.into_iter().flat_map(move |at| {
            let tile = self.tiles.get(&at);
            let others = others.and_then(|tiles| tiles.get(&at));
            let cells = (tile != others).then(|| cells_of(at, self.bounds));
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
        // Theirs may be of smaller cells, as another build has them.
        let bounds = match ours.takes(bounds) {
            true => bounds,
            false => {
                conflicts.count += 1;
                ours.bounds
            }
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
    const SIZE: u8 = {
        assert!(N <= LARGEST_CELL as usize, "a cell takes too many bytes");
        N as u8
    };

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
