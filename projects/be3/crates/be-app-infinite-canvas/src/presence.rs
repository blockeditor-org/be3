use be_sdk_beui::be_block_content::presence::{PresenceColor, PresenceKind};
use be_sdk_text::SharedCaret;
use be_type_infinite_canvas::CanvasPoint;
use be_wasm_schema::Schema;
use uuid::Uuid;

const CANVAS_CURSOR: Uuid = Uuid::from_u128(0x6361_6e76_6173_5f63_7572_736f_725f_5f5f);

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CanvasCursor {
    pub pointer: Option<CanvasPoint>,
    pub selection: Vec<Uuid>,
    pub caret: Option<CanvasCaret>,
    pub drawing: Option<Uuid>,
    pub color: PresenceColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct CanvasCaret {
    pub entity: Uuid,
    pub caret: SharedCaret,
}

impl PresenceKind for CanvasCursor {
    const ID: Uuid = CANVAS_CURSOR;
}
