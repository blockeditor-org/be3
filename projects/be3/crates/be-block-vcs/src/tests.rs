use be_block_content::BlockMetadata;
use be_block_store::{ContentKey, Keyring, MemoryStore, Vault};
use be_lib_parts::{ChunkerConfig, Manifest};
use uuid::Uuid;

use super::*;

mod a_block_edited_on_one_side_and_removed_on_the_other_is_kept_as_a_conflict;
mod a_block_left_without_its_parent_is_moved_under_the_root;
mod a_change_already_on_another_branch_is_still_one_on_its_own;
mod a_change_goes_from_branch_to_branch_and_loses_nothing;
mod a_change_that_conflicted_on_another_branch_is_plain_again_on_its_own;
mod a_conflict_keeps_every_side_and_is_resolved_by_taking_one;
mod a_conflict_resolved_on_another_branch_is_so_on_its_own;
mod a_conflict_saved_on_a_branch_merges_with_another_as_any_change;
mod a_diff_names_what_was_added_removed_and_changed;
mod a_recorded_conflict_stays_until_a_side_resolves_it;
mod a_tree_reads_back_what_was_written;
mod both_sides_naming_a_block_is_a_name_conflict_and_derived_names_are_not;
mod content_both_sides_changed_is_left_for_its_content_type;
mod edits_to_different_blocks_merge_cleanly;

const CONTENT: Uuid = Uuid::from_u128(0x7465_7874);
const ROOT: Uuid = Uuid::from_u128(1);
const KEY: Uuid = Uuid::from_u128(0x6b65);

fn vault() -> Vault<MemoryStore> {
    Vault::new(MemoryStore::new(), {
        let keys = Keyring::new();
        keys.insert(KEY, ContentKey::from_bytes([3; 32]), uuid::Uuid::nil());
        keys
    })
    .with_chunker(ChunkerConfig::SMALL)
}

fn manifest(vault: &Vault<MemoryStore>, text: &str) -> Manifest {
    vault.write(KEY, CONTENT, text.as_bytes()).unwrap()
}

fn entry(parent: Option<Uuid>, content: Manifest) -> Entry {
    Entry {
        content_type: CONTENT,
        parent,
        metadata: BlockMetadata::default(),
        content: Some(content),
        references: Vec::new(),
    }
}

fn tree(entries: impl IntoIterator<Item = (Uuid, Entry)>) -> Tree {
    Tree {
        root: Some(ROOT),
        entries: entries.into_iter().collect(),
        ..Tree::default()
    }
}

fn kinds(tree: &Tree) -> Vec<(Uuid, ConflictKind)> {
    tree.conflicts
        .iter()
        .map(|(block, conflict)| (*block, conflict.kind))
        .collect()
}

/// A note of three lines, which merge line by line: one both sides changed shows both.
fn lines(vault: &Vault<MemoryStore>, manifest: &Manifest) -> Vec<String> {
    let text = String::from_utf8(vault.read(manifest).unwrap().to_vec()).unwrap();
    text.split('\n').map(str::to_owned).collect()
}

fn filled(vault: &Vault<MemoryStore>, mut plan: Plan) -> Tree {
    for merge in std::mem::take(&mut plan.contents) {
        let [base, ours, theirs] = [Side::Base, Side::Ours, Side::Theirs]
            .map(|side| merge.sides.content(side))
            .map(|manifest| manifest.map_or_else(Vec::new, |manifest| lines(vault, manifest)));
        let mut conflicted = false;
        let merged: Vec<String> = (0..ours.len().max(theirs.len()))
            .map(|line| {
                let [base, ours, theirs] =
                    [&base, &ours, &theirs].map(|side| side.get(line).cloned().unwrap_or_default());
                pick(&base, &ours, &theirs).unwrap_or_else(|| {
                    conflicted = true;
                    format!("{ours} / {theirs}")
                })
            })
            .collect();
        let entry = plan.tree.entries.get_mut(&merge.block).unwrap();
        entry.content = Some(manifest(vault, &merged.join("\n")));
        if conflicted {
            plan.tree.conflicts.insert(merge.block, merge.sides);
        }
    }
    plan.tree
}

/// The change `now` makes on `parent`, taken to `onto`.
fn switched(vault: &Vault<MemoryStore>, parent: &Tree, now: &Tree, onto: &Tree) -> Tree {
    let mut carry = Carry::new(parent, now);
    while let Some(plan) = carry.behind() {
        carry.caught_up(&filled(vault, plan));
    }
    let tree = filled(vault, carry.onto(onto));
    carry.landed(tree, onto)
}

/// What a tree holds, without what its change was elsewhere.
fn plain(tree: &Tree) -> Tree {
    Tree {
        carried: BTreeMap::new(),
        ..tree.clone()
    }
}

fn write(vault: &Vault<MemoryStore>, tree: &mut Tree, block: Uuid, text: &str) {
    tree.entries.get_mut(&block).unwrap().content = Some(manifest(vault, text));
}
