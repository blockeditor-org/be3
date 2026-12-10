//! Which editor handles what another asks of the shell (a block to open, a dialog): be-host's
//! own editors (by id), a root's host and the stack's instance (by the root's instance and the
//! editor) route it alike.

/// The editor `from` closes, asking to close the editor showing `block` that is not its own:
/// one it placed (`placer_of`), or, for the `shell`, any showing it, the one placed by none (a
/// tab of the shell's own) before those another placed, as be-host lets its own editors close
/// another's (`may_close`). `showing` lists each editor open and the block it shows.
pub fn closed_by<K: Copy + PartialEq, B: PartialEq>(
    from: K,
    shell: Option<K>,
    block: &B,
    showing: impl IntoIterator<Item = (K, B)>,
    placer_of: impl Fn(&K) -> Option<K>,
) -> Option<K> {
    let mut closed = None;
    for (key, shows) in showing {
        if shows != *block {
            continue;
        }
        let placer = placer_of(&key);
        // How near a match it is: placed by `from` first, then the shell's own tab, then any
        // other the shell may close.
        let rank = match (placer == Some(from), placer.is_none(), Some(from) == shell) {
            (true, _, _) => 0,
            (false, true, true) => 1,
            (false, false, true) => 2,
            (false, _, false) => continue,
        };
        if closed.is_none_or(|(_, best)| rank < best) {
            closed = Some((key, rank));
        }
    }
    closed.map(|(key, _)| key)
}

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
