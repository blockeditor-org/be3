//! Which editor handles what another asks of the shell (a block to open, a dialog): be-host's
//! own editors (by id), a root's host and the stack's instance (by the root's instance and the
//! editor) route it alike.

/// The editor that handles a request from `from`: the nearest of it and the editors placing it
/// (`placer_of`), up to the `shell`, that `accepts` the request, else the shell. A chain of
/// placers that loops back on itself ends at the shell.
pub fn handler<K: Copy + PartialEq>(
    from: Option<K>,
    shell: Option<K>,
    accepts: impl Fn(&K) -> bool,
    placer_of: impl Fn(&K) -> Option<K>,
) -> Option<K> {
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
