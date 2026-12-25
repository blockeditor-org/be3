use super::*;

/// Freed memory below something still held, which free alone does not give back.
#[test]
fn what_malloc_holds_of_freed_memory_is_given_back() {
    const PIECE: usize = 64 << 10;
    let pieces: Vec<Vec<u8>> = (0..2048).map(|_| vec![1; PIECE]).collect();
    let held = vec![1_u8; PIECE];
    drop(pieces);
    let before = resident();
    cache::give_back_freed_memory();
    let after = resident();
    assert!(
        after + (64 << 20) < before,
        "{} MB resident after {} MB",
        after >> 20,
        before >> 20
    );
    drop(held);
}

/// The process's resident anonymous memory, in bytes.
fn resident() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"))
        .unwrap();
    line.trim()
        .trim_end_matches(" kB")
        .parse::<usize>()
        .unwrap()
        << 10
}
