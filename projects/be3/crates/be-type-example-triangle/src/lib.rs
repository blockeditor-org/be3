use be_block_content::Root;
use be_block_model::{Document, Model};
use uuid::Uuid;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Triangle {}

impl Root for Triangle {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x7767_7075_2d74_7269_616e_676c_6530_3031);
}

pub type TriangleContent = Document<Triangle>;

be_sdk_type_guest::be_block_types![TriangleContent];
