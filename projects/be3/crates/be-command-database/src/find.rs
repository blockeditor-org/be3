use std::collections::HashSet;

use be_sdk::be_block_content::BlockContent;
use be_sdk::{BlockInfo, BlockQuery, Editor};
use be_type_database::database::DatabaseContent;
use be_type_database::database_view::DatabaseViewContent;
use uuid::Uuid;

/// How much of an id's end names a block.
const SHORTEST_ID: usize = 4;

/// What the graph says of `block`.
pub async fn block(editor: Editor, block: Uuid) -> Result<BlockInfo, String> {
    let found = editor
        .blocks(BlockQuery::Block(block.into()))
        .load()
        .await?;
    (found.into_iter())
        .find(|info| info.id == block && !info.no_access())
        .ok_or_else(|| format!("this account cannot see {block}"))
}

/// The end of `block`'s id, as `be ls` prints it.
pub fn short(block: Uuid) -> String {
    block.simple().to_string().split_off(24)
}

pub fn label(info: &BlockInfo) -> String {
    let name = info.name().filter(|name| !name.trim().is_empty());
    name.unwrap_or_else(|| "database".to_owned())
}

/// The database `info` is, or shows.
pub async fn database_of(editor: Editor, info: &BlockInfo) -> Result<Uuid, String> {
    match info.block_type {
        DatabaseContent::CONTENT_TYPE => Ok(info.id),
        DatabaseViewContent::CONTENT_TYPE => {
            let view = editor.content::<DatabaseViewContent>(info.id);
            view.load().await?;
            (view.visible(|view| view.root().database))
                .map(Uuid::from)
                .ok_or_else(|| format!("{} shows no database yet", label(info)))
        }
        _ => Err(format!("{} is not a database", label(info))),
    }
}

/// The database `wanted` names, or that a view it names shows: by its full id, by the end of its
/// id or by its name, looked for a level at a time from the top. The shallowest level with a match
/// decides.
pub async fn database(editor: Editor, wanted: &str) -> Result<Uuid, String> {
    let wanted = wanted.trim();
    if let Ok(id) = Uuid::parse_str(wanted.rsplit('/').next().unwrap_or(wanted)) {
        return database_of(editor, &block(editor, id).await?).await;
    }
    let mut queries = vec![BlockQuery::Roots, BlockQuery::Shared];
    let mut seen = HashSet::new();
    while !queries.is_empty() {
        // All asked for before the first is waited for.
        let lists: Vec<_> = (queries.iter())
            .map(|query| editor.blocks(*query))
            .collect();
        let mut level = Vec::new();
        for list in lists {
            level.extend(list.load().await?);
        }
        level.retain(|info| info.access.can_view() && !info.deleted && seen.insert(info.id));
        let mut found: Vec<(Uuid, &BlockInfo)> = Vec::new();
        let mut failed = None;
        for info in named(&level, wanted) {
            let database = match database_of(editor, info).await {
                Ok(database) => database,
                // Another of the name may be one.
                Err(error) => {
                    failed.get_or_insert(error);
                    continue;
                }
            };
            if !found.iter().any(|(held, _)| *held == database) {
                found.push((database, info));
            }
        }
        match found.as_slice() {
            [] => {
                if let Some(error) = failed {
                    return Err(error);
                }
            }
            [(database, _)] => return Ok(*database),
            several => {
                let several = several.iter().map(|(_, info)| short(info.id));
                return Err(format!(
                    "more than one database is called {wanted}: {}; use an id",
                    several.collect::<Vec<_>>().join(", ")
                ));
            }
        }
        let below = level
            .iter()
            .map(|info| BlockQuery::Children(info.id.into()));
        queries = below.collect();
    }
    Err(format!("no database is called {wanted}"))
}

/// The databases and views of `level` whose id ends with `wanted`, or else those called it.
fn named<'a>(level: &'a [BlockInfo], wanted: &str) -> Vec<&'a BlockInfo> {
    let tables = || {
        (level.iter()).filter(|info| {
            [
                DatabaseContent::CONTENT_TYPE,
                DatabaseViewContent::CONTENT_TYPE,
            ]
            .contains(&info.block_type)
        })
    };
    let end = wanted.to_ascii_lowercase().replace('-', "");
    let ends = |info: &&BlockInfo| info.id.simple().to_string().ends_with(&end);
    if end.len() >= SHORTEST_ID && tables().any(|info| ends(&info)) {
        return tables().filter(ends).collect();
    }
    tables()
        .filter(|info| {
            info.name()
                .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
        })
        .collect()
}
