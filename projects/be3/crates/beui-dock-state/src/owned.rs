//! A dock's layout at who declares it, while another shows it: what is declared is worked into the
//! layout as that other one has it, which alone tidies it.

use be_lib_stable_hash::HashSet;

use super::{DockSpec, DockSpecEntry, DockSpecNode, DockState, Node, SplitSize, TabId, joined_key};

impl DockState {
    /// Works `spec`, with the docks of `hosts` joined in place of tabs, into this layout as who
    /// shows it has it: tabs come and go and parts are added, but none is taken away or named
    /// anew, since tabs of other docks may lie in it. `was` is what was declared before, if
    /// anything: a split the user resized since keeps its size.
    pub fn work_in(
        &mut self,
        spec: &DockSpec,
        hosts: &[(TabId, DockSpecNode, Option<TabId>)],
        was: Option<&DockSpec>,
    ) {
        let mut spec = spec.clone();
        let outside: HashSet<TabId> = self.outside.iter().map(|outside| outside.tab).collect();
        spec.each_root(&mut |root| leave_out(root, &outside));
        let mut declared = Vec::new();
        if let Some(was) = was {
            was.roots().for_each(|root| sizes(root, &mut declared));
        }
        for root in self.roots_mut() {
            super::spec::visit_splits(root, &mut |split| {
                let before = declared.iter().find(|(key, _)| *key == split.key);
                split.adjusted = before.is_none_or(|(_, size)| size.clamped() != split.size);
            });
        }
        self.untidied = true;
        self.host_docks(hosts);
        self.reconcile(&spec);
        self.untidied = false;
    }

    /// The size of each split of `spec` that was resized since that was declared, by its key.
    pub fn dragged_sizes(&self, spec: &DockSpec) -> Vec<(String, SplitSize)> {
        let mut declared = Vec::new();
        spec.roots().for_each(|root| sizes(root, &mut declared));
        declared.retain_mut(|(key, size)| {
            let held = self.roots().find_map(|root| size_of(root, key));
            let dragged = held.filter(|held| *held != size.clamped());
            dragged.is_some_and(|dragged| {
                *size = dragged;
                true
            })
        });
        declared
    }

    /// Has the docks of `hosts` in place of the tabs they are joined in, and no other.
    pub fn host_docks(&mut self, hosts: &[(TabId, DockSpecNode, Option<TabId>)]) {
        while let Some((group, host)) = self
            .joined_groups()
            .into_iter()
            .find(|(_, joined)| hosts.iter().all(|(host, ..)| host != joined))
        {
            self.unhost_group(group, host);
        }
        for (host, root, focus) in hosts {
            let key = joined_key(*host);
            if self.find_group(&key).is_none() && self.contains(*host) {
                self.host_group(*host, &key, root, *focus);
            }
        }
    }
}

fn leave_out(node: &mut DockSpecNode, outside: &HashSet<TabId>) {
    match node {
        DockSpecNode::Split { first, second, .. } => {
            leave_out(first, outside);
            leave_out(second, outside);
        }
        DockSpecNode::Pane(pane) => {
            let shown = pane.entries.get(pane.active).cloned();
            pane.entries.retain_mut(|entry| match entry {
                DockSpecEntry::Tab(tab) => !outside.contains(tab),
                DockSpecEntry::Group { root, .. } => {
                    leave_out(root, outside);
                    true
                }
            });
            let shown = shown.and_then(|shown| pane.entries.iter().position(|held| *held == shown));
            pane.active = shown.unwrap_or(0);
        }
    }
}

fn size_of(node: &Node, key: &str) -> Option<SplitSize> {
    let Node::Split(split) = node else {
        return None;
    };
    if split.key == key {
        return Some(split.size);
    }
    size_of(&split.first, key).or_else(|| size_of(&split.second, key))
}

fn sizes(node: &DockSpecNode, out: &mut Vec<(String, SplitSize)>) {
    let mut found = Vec::new();
    super::spec::split_sizes(node, &mut found);
    out.extend(found.into_iter().map(|(key, _, size)| (key, size)));
}
