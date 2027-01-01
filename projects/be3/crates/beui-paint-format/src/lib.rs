use std::collections::{BTreeMap, HashMap};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod tidy;

/// How many levels of previews inside previews a painting shows.
const NESTED_PICTURES: usize = 8;

pub type TextureKey = u64;

pub fn encode<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    ciborium::into_writer(value, &mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The one value `bytes` holds; an error when anything follows it.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    be_lib_cbor::decode(bytes).map_err(|error| error.to_string())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub size: [u32; 2],
    pub pixels_per_point: f32,
    pub background: [u8; 4],
    pub primitives: Vec<Primitive>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Primitive {
    pub clip: [f32; 4],
    #[serde(default, skip_serializing_if = "Fade::is_none")]
    pub fade: Fade,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rounds: Vec<Round>,
    pub content: Content,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub rect: [f32; 4],
    /// From its top left corner clockwise.
    pub radii: [f32; 4],
    pub turn: Turn,
}

impl Round {
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            rect: self.rect.map(|value| value * scale),
            radii: self.radii.map(|radius| radius * scale),
            turn: self.turn.scaled(scale),
        }
    }

    fn moved(self, by: [f32; 2]) -> Self {
        Self {
            rect: [
                self.rect[0] + by[0],
                self.rect[1] + by[1],
                self.rect[2] + by[0],
                self.rect[3] + by[1],
            ],
            turn: Turn {
                pivot: [self.turn.pivot[0] + by[0], self.turn.pivot[1] + by[1]],
                angle: self.turn.angle,
            },
            radii: self.radii,
        }
    }

    fn mapped(self, map: &Map) -> Self {
        let (rect, turn) = map.rect(self.rect, self.turn);
        Self {
            rect,
            radii: self.radii.map(|radius| radius * map.scale),
            turn,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fade {
    pub rect: [f32; 4],
    pub widths: [f32; 4],
}

impl Default for Fade {
    fn default() -> Self {
        Self::NONE
    }
}

impl Fade {
    pub const NONE: Self = Self {
        rect: [0.0; 4],
        widths: [0.0; 4],
    };

    pub fn is_none(&self) -> bool {
        self.widths == [0.0; 4]
    }

    pub fn alpha(self, point: [f32; 2]) -> f32 {
        let ramp = |distance: f32, width: f32| match width > 0.0 {
            true => (distance / width).clamp(0.0, 1.0),
            false => 1.0,
        };
        let [left, top, right, bottom] = self.rect;
        let [near_x, near_y, far_x, far_y] = self.widths;
        ramp(point[0] - left, near_x)
            * ramp(point[1] - top, near_y)
            * ramp(right - point[0], far_x)
            * ramp(bottom - point[1], far_y)
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            rect: self.rect.map(|value| value * scale),
            widths: self.widths.map(|width| width * scale),
        }
    }

    fn moved(self, by: [f32; 2]) -> Self {
        match self.is_none() {
            true => self,
            false => Self {
                rect: [
                    self.rect[0] + by[0],
                    self.rect[1] + by[1],
                    self.rect[2] + by[0],
                    self.rect[3] + by[1],
                ],
                ..self
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    /// Triangles each texel or colour is interpolated across: a 3D scene's panels, images,
    /// colour glyphs and lines.
    Mesh(Vec<Triangle>),
    Path(PathShape),
    Callback([f32; 4]),
    RoundedRect(RoundedRect),
    Glyph(Glyph),
    CorneredRect(RoundedRect, [f32; 4]),
    /// Primitives painted together onto a transparent layer, which is then
    /// painted at `opacity`, so where they overlap they do not show through
    /// each other. The primitive holding a group clips the layer.
    Group(Group),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub opacity: f32,
    pub primitives: Vec<Primitive>,
}

impl Group {
    /// The primitive that paints `primitives` as one group at `opacity`, clipped to what
    /// they show and the fringe around it, or none when they show nothing.
    pub fn primitive(opacity: f32, primitives: Vec<Primitive>) -> Option<Primitive> {
        // A point past what the primitives show keeps the pixels their antialiased
        // edges reach.
        const FRINGE: f32 = 1.0;
        let [left, top, right, bottom] = primitives
            .iter()
            .map(Primitive::shown)
            .filter(|shown| shown[0] < shown[2] && shown[1] < shown[3])
            .reduce(|one, other| {
                [
                    one[0].min(other[0]),
                    one[1].min(other[1]),
                    one[2].max(other[2]),
                    one[3].max(other[3]),
                ]
            })?;
        Some(Primitive {
            clip: [left - FRINGE, top - FRINGE, right + FRINGE, bottom + FRINGE],
            fade: Fade::NONE,
            rounds: Vec::new(),
            content: Content::Group(Self {
                opacity,
                primitives,
            }),
        })
    }
}

impl Primitive {
    /// Where the primitive can change pixels: its content's bounds within its clip.
    pub fn shown(&self) -> [f32; 4] {
        intersect(self.clip, bounds(&self.content))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundedRect {
    pub rect: [f32; 4],
    pub corner_radius: f32,
    pub stroke_width: f32,
    pub color: [u8; 4],
    pub turn: Turn,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph {
    pub rect: [f32; 4],
    pub texture: TextureKey,
    pub color: [u8; 4],
    pub turn: Turn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub pivot: [f32; 2],
    pub angle: f32,
}

impl Turn {
    pub const NONE: Self = Self {
        pivot: [0.0, 0.0],
        angle: 0.0,
    };

    pub fn turns(self) -> bool {
        self.angle != 0.0
    }

    pub fn scaled(self, scale: f32) -> Self {
        Self {
            pivot: [self.pivot[0] * scale, self.pivot[1] * scale],
            angle: self.angle,
        }
    }

    pub fn undo(self, point: [f32; 2]) -> [f32; 2] {
        if !self.turns() {
            return point;
        }
        let (sin, cos) = (-self.angle).sin_cos();
        let (x, y) = (point[0] - self.pivot[0], point[1] - self.pivot[1]);
        [
            self.pivot[0] + x * cos - y * sin,
            self.pivot[1] + x * sin + y * cos,
        ]
    }

    pub fn swept(self, rect: [f32; 4]) -> [f32; 4] {
        if !self.turns() {
            return rect;
        }
        let (sin, cos) = self.angle.sin_cos();
        let turned = |x: f32, y: f32| {
            let (x, y) = (x - self.pivot[0], y - self.pivot[1]);
            [
                self.pivot[0] + x * cos - y * sin,
                self.pivot[1] + x * sin + y * cos,
            ]
        };
        [
            turned(rect[0], rect[1]),
            turned(rect[2], rect[1]),
            turned(rect[2], rect[3]),
            turned(rect[0], rect[3]),
        ]
        .into_iter()
        .fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |bounds, [x, y]| {
                [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ]
            },
        )
    }
}

/// A path in the frame's points, placed (its offset, scale and turn applied), filled or stroked
/// in one colour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathShape {
    pub commands: Vec<PathCommand>,
    pub style: PathStyle,
    pub color: [u8; 4],
    /// Whether it meets the fills beside it on seams: the seamed nonzero fills that follow it
    /// alike but for their outline are filled with it as one path, as the renderer fills them.
    pub seamed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PathCommand {
    MoveTo([f32; 2]),
    LineTo([f32; 2]),
    QuadTo([f32; 2], [f32; 2]),
    CubicTo([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PathStyle {
    Fill { even_odd: bool },
    Stroke(PathStroke),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PathStroke {
    pub width: f32,
    pub join: Join,
    pub miter_limit: f32,
    pub cap: Cap,
    /// Dash and gap lengths, in turn; none for a solid line.
    pub dashes: Vec<f32>,
    pub dash_offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

impl PathCommand {
    /// The command with each of its points moved by `to`.
    pub fn mapped(self, to: impl Fn([f32; 2]) -> [f32; 2]) -> Self {
        match self {
            Self::MoveTo(at) => Self::MoveTo(to(at)),
            Self::LineTo(at) => Self::LineTo(to(at)),
            Self::QuadTo(control, at) => Self::QuadTo(to(control), to(at)),
            Self::CubicTo(first, second, at) => Self::CubicTo(to(first), to(second), to(at)),
            Self::Close => Self::Close,
        }
    }

    pub fn each_point(&self, mut visit: impl FnMut([f32; 2])) {
        match *self {
            Self::MoveTo(at) | Self::LineTo(at) => visit(at),
            Self::QuadTo(control, at) => {
                visit(control);
                visit(at);
            }
            Self::CubicTo(first, second, at) => {
                visit(first);
                visit(second);
                visit(at);
            }
            Self::Close => {}
        }
    }
}

impl PathShape {
    /// The points it may cover: its points' bounds, grown by as far as its stroke reaches past
    /// them (half its width, more at a miter or a square cap), as `beui_types::Stroke::reach`.
    pub fn bounds(&self) -> [f32; 4] {
        if self
            .commands
            .iter()
            .all(|command| *command == PathCommand::Close)
        {
            return [0.0; 4];
        }
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for command in &self.commands {
            command.each_point(|[x, y]| {
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ];
            });
        }
        let reach = match &self.style {
            PathStyle::Fill { .. } => 0.0,
            PathStyle::Stroke(stroke) => {
                let join = match stroke.join {
                    Join::Miter => stroke.miter_limit.max(1.0),
                    Join::Round | Join::Bevel => 1.0,
                };
                let cap = match stroke.cap {
                    Cap::Square => std::f32::consts::SQRT_2,
                    Cap::Butt | Cap::Round => 1.0,
                };
                stroke.width / 2.0 * join.max(cap)
            }
        };
        [
            bounds[0] - reach,
            bounds[1] - reach,
            bounds[2] + reach,
            bounds[3] + reach,
        ]
    }

    /// It with each point moved by `to`, and its stroke's lengths scaled by `scale`. Under a map
    /// that is not uniform the stroke takes `scale`, the map's averaged scale, along both axes.
    pub fn mapped(&self, to: impl Fn([f32; 2]) -> [f32; 2], scale: f32) -> Self {
        Self {
            commands: self
                .commands
                .iter()
                .map(|command| command.mapped(&to))
                .collect(),
            style: match &self.style {
                PathStyle::Fill { even_odd } => PathStyle::Fill {
                    even_odd: *even_odd,
                },
                PathStyle::Stroke(stroke) => PathStyle::Stroke(PathStroke {
                    width: stroke.width * scale,
                    dashes: stroke.dashes.iter().map(|dash| dash * scale).collect(),
                    dash_offset: stroke.dash_offset * scale,
                    ..stroke.clone()
                }),
            },
            ..self.clone()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Triangle {
    pub texture: TextureKey,
    pub corners: [Vertex; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pixels {
    pub size: [u32; 2],
    #[serde(serialize_with = "flat", deserialize_with = "unflat")]
    pub rgba: Vec<[u8; 4]>,
}

fn flat<S: Serializer>(rgba: &[[u8; 4]], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(rgba.as_flattened())
}

fn unflat<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<[u8; 4]>, D::Error> {
    let bytes = serde_bytes::ByteBuf::deserialize(deserializer)?;
    match bytes.as_chunks::<4>() {
        (rgba, []) => Ok(rgba.to_vec()),
        _ => Err(serde::de::Error::custom(
            "pixels are not a whole number of rgba values",
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Painting {
    pub frame: Frame,
    pub textures: BTreeMap<TextureKey, Pixels>,
}

const PREVIEW_KEYS: TextureKey = 0xb3e0 << 48;
const PREVIEW_MASK: TextureKey = 0xffff << 48;

pub fn preview_key(image: u64) -> TextureKey {
    PREVIEW_KEYS | (image & !PREVIEW_MASK)
}

pub fn previewed(key: TextureKey) -> Option<u64> {
    (key & PREVIEW_MASK == PREVIEW_KEYS).then_some(key & !PREVIEW_MASK)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScreenPaintings {
    pub screens: Vec<(u64, Painting)>,
    pub overflows: Vec<(u64, Vec<String>)>,
}

impl ScreenPaintings {
    pub fn encode(&self) -> Vec<u8> {
        encode(self).unwrap_or_default()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode(bytes)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub source: [f32; 4],
    pub corners: [[f32; 2]; 4],
    pub clip: [f32; 4],
    pub corner_radii: [f32; 4],
}

struct Map {
    origin: [f32; 2],
    across: [f32; 2],
    down: [f32; 2],
    angle: f32,
    scale: f32,
}

impl Map {
    fn apply(&self, point: [f32; 2]) -> [f32; 2] {
        [
            self.origin[0] + self.across[0] * point[0] + self.down[0] * point[1],
            self.origin[1] + self.across[1] * point[0] + self.down[1] * point[1],
        ]
    }

    fn rect(&self, rect: [f32; 4], turn: Turn) -> ([f32; 4], Turn) {
        if self.angle == 0.0 && !turn.turns() {
            let [left, top] = self.apply([rect[0], rect[1]]);
            let [right, bottom] = self.apply([rect[2], rect[3]]);
            return (
                [
                    left.min(right),
                    top.min(bottom),
                    left.max(right),
                    top.max(bottom),
                ],
                Turn::NONE,
            );
        }
        let pivot = match turn.turns() {
            true => turn.pivot,
            false => [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0],
        };
        let placed = self.apply(pivot);
        let offset = [
            placed[0] - pivot[0] * self.scale,
            placed[1] - pivot[1] * self.scale,
        ];
        (
            [
                rect[0] * self.scale + offset[0],
                rect[1] * self.scale + offset[1],
                rect[2] * self.scale + offset[0],
                rect[3] * self.scale + offset[1],
            ],
            Turn {
                pivot: placed,
                angle: turn.angle + self.angle,
            },
        )
    }

    fn bounds(&self, rect: [f32; 4]) -> [f32; 4] {
        [
            self.apply([rect[0], rect[1]]),
            self.apply([rect[2], rect[1]]),
            self.apply([rect[2], rect[3]]),
            self.apply([rect[0], rect[3]]),
        ]
        .into_iter()
        .fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |bounds, [x, y]| {
                [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ]
            },
        )
    }
}

fn bounds(content: &Content) -> [f32; 4] {
    match content {
        Content::Mesh(triangles) => triangles.iter().flat_map(|triangle| triangle.corners).fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |bounds, corner| {
                [
                    bounds[0].min(corner.pos[0]),
                    bounds[1].min(corner.pos[1]),
                    bounds[2].max(corner.pos[0]),
                    bounds[3].max(corner.pos[1]),
                ]
            },
        ),
        Content::Path(path) => path.bounds(),
        Content::Callback(rect) => *rect,
        Content::RoundedRect(shape) | Content::CorneredRect(shape, _) => {
            let reach = shape.stroke_width / 2.0;
            shape.turn.swept([
                shape.rect[0] - reach,
                shape.rect[1] - reach,
                shape.rect[2] + reach,
                shape.rect[3] + reach,
            ])
        }
        Content::Glyph(glyph) => glyph.turn.swept(glyph.rect),
        Content::Group(group) => group.primitives.iter().map(Primitive::shown).fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |bounds, shown| {
                [
                    bounds[0].min(shown[0]),
                    bounds[1].min(shown[1]),
                    bounds[2].max(shown[2]),
                    bounds[3].max(shown[3]),
                ]
            },
        ),
    }
}

fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

impl Painting {
    pub fn cropped(mut self, rect: [f32; 4]) -> Self {
        let [left, top, right, bottom] = rect;
        cropped(&mut self.frame.primitives, rect);
        let mut used = std::collections::BTreeSet::new();
        textures_of(&self.frame.primitives, &mut used);
        self.textures.retain(|key, _| used.contains(key));
        let scale = self.frame.pixels_per_point;
        self.frame.size = [
            ((right - left) * scale).round().max(1.0) as u32,
            ((bottom - top) * scale).round().max(1.0) as u32,
        ];
        self
    }

    pub fn encode(&self) -> Vec<u8> {
        encode(self).unwrap_or_default()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        decode(bytes)
    }

    pub fn previews(&self) -> Vec<u64> {
        let mut found = Vec::new();
        self.previews_in(&self.frame.primitives, &mut found);
        found.sort_unstable();
        found.dedup();
        found
    }

    fn previews_in(&self, primitives: &[Primitive], found: &mut Vec<u64>) {
        for primitive in primitives {
            match &primitive.content {
                Content::Group(group) => self.previews_in(&group.primitives, found),
                _ => found.extend(self.preview_in(primitive).map(|(image, _)| image)),
            }
        }
    }

    /// It with each preview picture it draws that `painting_of` knows, by its image, painted as that
    /// says. Any other stays drawn from its pixels, which who holds them adds.
    pub fn with_previews(mut self, mut painting_of: impl FnMut(u64) -> Option<Painting>) -> Self {
        let primitives = std::mem::take(&mut self.frame.primitives);
        self.frame.primitives = self.previewed(primitives, &mut painting_of);
        self
    }

    /// It with each preview picture it draws replaced by what `pictured` says that picture painted,
    /// by its image, and theirs in turn, a few levels deep.
    pub fn with_pictures(self, pictured: &HashMap<u64, Self>) -> Self {
        self.with_nested_pictures(pictured, NESTED_PICTURES)
    }

    fn with_nested_pictures(self, pictured: &HashMap<u64, Self>, depth: usize) -> Self {
        self.with_previews(|image| {
            let picture = pictured.get(&image)?.clone();
            Some(match depth {
                0 => picture,
                _ => picture.with_nested_pictures(pictured, depth - 1),
            })
        })
    }

    fn previewed(
        &mut self,
        primitives: Vec<Primitive>,
        painting_of: &mut impl FnMut(u64) -> Option<Painting>,
    ) -> Vec<Primitive> {
        let mut out = Vec::with_capacity(primitives.len());
        for mut primitive in primitives {
            if let Content::Group(group) = &mut primitive.content {
                let inner = std::mem::take(&mut group.primitives);
                group.primitives = self.previewed(inner, painting_of);
                out.push(primitive);
                continue;
            }
            let Some((image, corners)) = self.preview_in(&primitive) else {
                out.push(primitive);
                continue;
            };
            let Some(preview) = painting_of(image) else {
                out.push(primitive);
                continue;
            };
            let placed = preview.placed(Placement {
                source: [0.0, 0.0, 1.0, 1.0],
                corners,
                clip: primitive.clip,
                corner_radii: [0.0; 4],
            });
            out.extend(placed.into_iter().map(|mut placed| {
                placed.rounds.extend_from_slice(&primitive.rounds);
                placed
            }));
            for (key, pixels) in preview.textures {
                self.textures.entry(key).or_insert(pixels);
            }
        }
        out
    }

    fn preview_in(&self, primitive: &Primitive) -> Option<(u64, [[f32; 2]; 4])> {
        let Content::Mesh(triangles) = &primitive.content else {
            return None;
        };
        let first = triangles.first()?.texture;
        let image = previewed(first).filter(|_| !self.textures.contains_key(&first))?;
        let mut corners = [None; 4];
        for triangle in triangles {
            if triangle.texture != first {
                return None;
            }
            for vertex in triangle.corners {
                let at = match vertex.uv {
                    [0.0, 0.0] => 0,
                    [1.0, 0.0] => 1,
                    [1.0, 1.0] => 2,
                    [0.0, 1.0] => 3,
                    _ => return None,
                };
                corners[at] = Some(vertex.pos);
            }
        }
        Some((image, [corners[0]?, corners[1]?, corners[2]?, corners[3]?]))
    }

    pub fn placed(&self, placement: Placement) -> Vec<Primitive> {
        let frame = &self.frame;
        let width = frame.size[0].max(1) as f32 / frame.pixels_per_point;
        let height = frame.size[1].max(1) as f32 / frame.pixels_per_point;
        let [left, top, right, bottom] = placement.source;
        let (span_x, span_y) = (right - left, bottom - top);
        if span_x <= 0.0 || span_y <= 0.0 {
            return Vec::new();
        }
        let [c0, c1, _, c3] = placement.corners;
        let along = [c1[0] - c0[0], c1[1] - c0[1]];
        let below = [c3[0] - c0[0], c3[1] - c0[1]];
        let across = [along[0] / (span_x * width), along[1] / (span_x * width)];
        let down = [below[0] / (span_y * height), below[1] / (span_y * height)];
        let shift = [left * width, top * height];
        let map = Map {
            origin: [
                c0[0] - across[0] * shift[0] - down[0] * shift[1],
                c0[1] - across[1] * shift[0] - down[1] * shift[1],
            ],
            across,
            down,
            angle: along[1].atan2(along[0]),
            scale: (across[0].hypot(across[1]) + down[0].hypot(down[1])) / 2.0,
        };
        let source = [left * width, top * height, right * width, bottom * height];
        let shown = intersect(placement.clip, map.bounds(source));
        let round = (placement.corner_radii != [0.0; 4]).then(|| {
            let (rect, turn) = map.rect([0.0, 0.0, width, height], Turn::NONE);
            Round {
                rect,
                radii: placement.corner_radii,
                turn,
            }
        });
        let placing = Placing {
            map: &map,
            source,
            shown,
            round,
        };
        let background = (frame.background[3] > 0).then(|| Primitive {
            clip: shown,
            fade: Fade::NONE,
            rounds: round.into_iter().collect(),
            content: Content::RoundedRect(placing.scaled_rect(RoundedRect {
                rect: source,
                corner_radius: 0.0,
                stroke_width: 0.0,
                color: frame.background,
                turn: Turn::NONE,
            })),
        });
        background
            .into_iter()
            .chain(placing.all(&frame.primitives))
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Placing<'a> {
    map: &'a Map,
    source: [f32; 4],
    shown: [f32; 4],
    round: Option<Round>,
}

impl Placing<'_> {
    fn all(&self, primitives: &[Primitive]) -> Vec<Primitive> {
        primitives
            .iter()
            .filter_map(|primitive| self.one(primitive))
            .collect()
    }

    fn scaled_rect(&self, shape: RoundedRect) -> RoundedRect {
        let map = self.map;
        let (rect, turn) = map.rect(shape.rect, shape.turn);
        RoundedRect {
            rect,
            corner_radius: shape.corner_radius * map.scale,
            stroke_width: shape.stroke_width * map.scale,
            color: shape.color,
            turn,
        }
    }

    fn one(&self, primitive: &Primitive) -> Option<Primitive> {
        let map = self.map;
        let within = intersect(primitive.clip, self.source);
        if within[2] <= within[0] || within[3] <= within[1] {
            return None;
        }
        let clip = intersect(map.bounds(within), self.shown);
        if clip[2] <= clip[0] || clip[3] <= clip[1] {
            return None;
        }
        let content = match &primitive.content {
            Content::Mesh(triangles) => Content::Mesh(
                triangles
                    .iter()
                    .map(|triangle| Triangle {
                        texture: triangle.texture,
                        corners: triangle.corners.map(|corner| Vertex {
                            pos: map.apply(corner.pos),
                            ..corner
                        }),
                    })
                    .collect(),
            ),
            Content::Path(path) => Content::Path(path.mapped(|at| map.apply(at), map.scale)),
            Content::Callback(rect) => Content::Callback(map.bounds(*rect)),
            Content::RoundedRect(shape) => Content::RoundedRect(self.scaled_rect(*shape)),
            Content::CorneredRect(shape, corners) => Content::CorneredRect(
                self.scaled_rect(*shape),
                corners.map(|radius| radius * map.scale),
            ),
            Content::Glyph(glyph) => {
                let (rect, turn) = map.rect(glyph.rect, glyph.turn);
                Content::Glyph(Glyph {
                    rect,
                    turn,
                    ..*glyph
                })
            }
            Content::Group(group) => Content::Group(Group {
                opacity: group.opacity,
                primitives: Placing {
                    round: None,
                    ..*self
                }
                .all(&group.primitives),
            }),
        };
        let fade = match primitive.fade.is_none() {
            true => Fade::NONE,
            false => Fade {
                rect: map.bounds(primitive.fade.rect),
                widths: primitive.fade.widths.map(|width| width * map.scale),
            },
        };
        let rounds = primitive
            .rounds
            .iter()
            .map(|held| held.mapped(map))
            .chain(self.round)
            .collect();
        Some(Primitive {
            clip,
            fade,
            rounds,
            content,
        })
    }
}

fn cropped(primitives: &mut Vec<Primitive>, rect: [f32; 4]) {
    let [left, top, ..] = rect;
    let shift = |point: [f32; 2]| [point[0] - left, point[1] - top];
    let moved = |rect: [f32; 4]| [rect[0] - left, rect[1] - top, rect[2] - left, rect[3] - top];
    let turned = |turn: Turn| Turn {
        pivot: shift(turn.pivot),
        angle: turn.angle,
    };
    primitives.retain_mut(|primitive| {
        let clip = intersect(primitive.clip, rect);
        let shown = intersect(clip, bounds(&primitive.content));
        if shown[2] <= shown[0] || shown[3] <= shown[1] {
            return false;
        }
        primitive.clip = moved(clip);
        primitive.fade = primitive.fade.moved([-left, -top]);
        for round in &mut primitive.rounds {
            *round = round.moved([-left, -top]);
        }
        match &mut primitive.content {
            Content::Mesh(triangles) => {
                for triangle in triangles {
                    for corner in &mut triangle.corners {
                        corner.pos = shift(corner.pos);
                    }
                }
            }
            Content::Path(path) => *path = path.mapped(shift, 1.0),
            Content::Callback(rect) => *rect = moved(*rect),
            Content::RoundedRect(shape) | Content::CorneredRect(shape, _) => {
                shape.rect = moved(shape.rect);
                shape.turn = turned(shape.turn);
            }
            Content::Glyph(glyph) => {
                glyph.rect = moved(glyph.rect);
                glyph.turn = turned(glyph.turn);
            }
            Content::Group(group) => cropped(&mut group.primitives, rect),
        }
        true
    });
}

fn textures_of(primitives: &[Primitive], used: &mut std::collections::BTreeSet<TextureKey>) {
    for primitive in primitives {
        match &primitive.content {
            Content::Mesh(triangles) => {
                used.extend(triangles.iter().map(|triangle| triangle.texture))
            }
            Content::Glyph(glyph) => {
                used.insert(glyph.texture);
            }
            Content::Group(group) => textures_of(&group.primitives, used),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
