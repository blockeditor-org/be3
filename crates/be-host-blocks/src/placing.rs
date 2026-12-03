//! Which editor shows a block another asks to open (`open-block`), as be-host routes show
//! requests (`shell_route::handler`): a root's host and the stack's instance route them alike.

/// The editor, by the root's instance and the editor, that handles a show request from `from`:
/// the nearest of it and the editors placing it (`placer_of`), up to the `shell`, that
/// `accepts` show requests, else the shell.
pub fn handler(
    from: Option<(u64, u64)>,
    shell: Option<(u64, u64)>,
    accepts: impl Fn(&(u64, u64)) -> bool,
    placer_of: impl Fn(&(u64, u64)) -> Option<(u64, u64)>,
) -> Option<(u64, u64)> {
    let mut visited = Vec::new();
    let mut current = from;
    while let Some(key) = current {
        if Some(key) == shell || visited.contains(&key) {
            break;
        }
        if accepts(&key) {
            return Some(key);
        }
        visited.push(key);
        current = placer_of(&key);
    }
    shell
}

#[cfg(test)]
mod tests;
