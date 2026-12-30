pub mod database;
pub mod database_schema;
pub mod database_view;
pub mod formula;
pub mod style;

pub use database::{Database, DatabaseContent};
pub use database_schema::{DatabaseSchema, DatabaseSchemaContent};
pub use database_view::{DatabaseView, DatabaseViewContent};

be_sdk_type_guest::be_block_types![
    DatabaseContent { undo },
    DatabaseSchemaContent { undo },
    DatabaseViewContent { undo },
];

#[cfg(test)]
mod tests;
