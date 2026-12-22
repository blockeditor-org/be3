pub use be_lib_sequence::marks::*;

use crate::SeqOp;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    pub scope: Scope,
    pub expand: Expand,
    pub key: Name,
    pub value: Option<Value>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RichOp {
    Text(SeqOp<u8>),
    Format(FormatOp),
    Unformat(MarkId),
}
