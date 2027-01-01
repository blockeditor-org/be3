use super::*;

mod a_handoff_without_the_token_or_cut_short_is_refused;
mod a_second_start_hands_over_what_it_was_opened_with;
mod a_second_start_in_the_same_directory_finds_the_first_running;

fn directory(test: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("beui-instance-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the directory is made");
    directory
}
