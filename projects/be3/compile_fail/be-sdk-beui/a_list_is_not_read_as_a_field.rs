use be_sdk_beui::ContentProjection;
use be_sdk_beui::be_block_content::ObjectId;
use be_type_database::database::{Database, DatabaseContent};

fn case(content: ContentProjection<DatabaseContent>) {
    content.field(ObjectId::ROOT, Database::ROWS); //~ ERROR a view cannot read a
}
