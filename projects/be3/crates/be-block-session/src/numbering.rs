use be_wasm_schema::Schema;

/// What a replica's local edits are numbered, which its entries in the order say
/// (`first` and `through`): one after another, and after the device stopped in a run of their
/// own, above any number an edit had that it lost as it did. An edit typed since never takes the
/// number of one the order may hold.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Numbering {
    /// Those before the first edit given are gone: in what the replica opens on, or given up.
    before: u64,
    /// After how many of the edits given each run began, and the number before its first.
    runs: Vec<(u64, u64)>,
}

/// A run's number is the high half of its edits' numbers.
const RUN: u32 = 32;

impl Numbering {
    /// The number of the edit given as the `taken`th; for none, the last number gone.
    pub fn number(&self, taken: u64) -> u64 {
        let run = self.runs.iter().rfind(|(after, _)| *after < taken);
        let (after, before) = run.copied().unwrap_or((0, self.before));
        before + (taken - after)
    }

    /// How many of the edits given are numbered at most `number`.
    pub fn taken(&self, number: u64) -> u64 {
        let starts = std::iter::once((0, self.before)).chain(self.runs.iter().copied());
        let ends = self.runs.iter().map(|(after, _)| *after);
        starts
            .zip(ends.chain([u64::MAX]))
            .map(|((after, before), end)| number.saturating_sub(before).min(end - after))
            .sum()
    }

    /// The first `taken` edits given are gone, and are given no more.
    pub fn give_up(&mut self, taken: u64) {
        self.before = self.number(taken);
        let begun = self.runs.iter().rposition(|(after, _)| *after < taken);
        self.runs.drain(..begun.map_or(0, |at| at + 1));
        for (after, _) in &mut self.runs {
            *after -= taken;
        }
    }

    /// What it goes on from after the device stopped with `given` edits left to give again.
    pub fn next_run(mut self, given: u64) -> Self {
        let last = self.runs.last().map_or(self.before, |(_, before)| *before);
        let next = (last.max(self.number(given)) >> RUN) + 1;
        self.runs.retain(|(after, _)| *after < given);
        self.runs.push((given, next << RUN));
        self
    }
}
