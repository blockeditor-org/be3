use super::*;

mod a_changed_index_is_rebuilt_as_declared;
mod a_column_that_changed_or_cannot_be_added_is_a_mismatch;
mod a_guests_database_killed_in_a_commit_opens_as_the_one_before_left_it;
mod a_new_table_index_and_defaulted_column_are_added_in_place;
mod wal_refuses_rather_than_spins_while_a_reader_holds_the_old_journal;
mod wal_waits_out_another_connection_writing_the_new_database;

const FIRST: &str = "
    CREATE TABLE notes (id TEXT PRIMARY KEY, body TEXT NOT NULL);
";
