pub struct RowMetrics {
    estimated: f32,
    lengths: Vec<f32>,
    counts: Vec<u32>,
    sums: Vec<f64>,
    measured: f32,
    measured_rows: usize,
}

impl RowMetrics {
    pub fn new(count: usize, estimated: f32) -> Self {
        let mut metrics = Self {
            estimated: estimated.max(0.0),
            lengths: Vec::with_capacity(count),
            counts: vec![0],
            sums: vec![0.0],
            measured: 0.0,
            measured_rows: 0,
        };
        metrics.reorder(0, &vec![None; count]);
        metrics
    }

    /// The rows from `first` on are those that were at `before`, or new ones. What is before them
    /// is not looked at.
    pub fn reorder(&mut self, first: usize, before: &[Option<usize>]) {
        let lengths: Vec<Option<f32>> = (before.iter())
            .map(|at| at.and_then(|at| self.length(at)))
            .collect();
        self.lengths.truncate(first);
        self.counts.truncate(first + 1);
        self.sums.truncate(first + 1);
        for length in lengths {
            let at = self.lengths.len() + 1;
            let mut count = u32::from(length.is_some());
            let mut sum = f64::from(length.unwrap_or_default());
            let (mut within, start) = (at - 1, at & (at - 1));
            while within > start {
                count += self.counts[within];
                sum += self.sums[within];
                within &= within - 1;
            }
            self.lengths.push(length.unwrap_or(f32::NAN));
            self.counts.push(count);
            self.sums.push(sum);
        }
        let (rows, sum) = self.measured_before(self.count());
        self.measured_rows = rows;
        self.measured = sum as f32;
    }

    /// How many of the rows before `index` were measured, and how long those are together.
    fn measured_before(&self, index: usize) -> (usize, f64) {
        let (mut rows, mut sum) = (0, 0.0);
        let mut at = index.min(self.count());
        while at > 0 {
            rows += self.counts[at] as usize;
            sum += self.sums[at];
            at &= at - 1;
        }
        (rows, sum)
    }

    pub fn count(&self) -> usize {
        self.lengths.len()
    }

    pub fn estimated(&self) -> f32 {
        self.estimated
    }

    pub fn length(&self, index: usize) -> Option<f32> {
        self.lengths
            .get(index)
            .copied()
            .filter(|length| !length.is_nan())
    }

    pub fn record(&mut self, index: usize, length: f32) -> bool {
        if index >= self.count() {
            return false;
        }
        let length = length.max(0.0);
        let (added, change) = match self.length(index) {
            Some(stored) if stored == length => return false,
            Some(stored) => {
                self.measured += length - stored;
                (0, f64::from(length) - f64::from(stored))
            }
            None => {
                self.measured += length;
                self.measured_rows += 1;
                (1, f64::from(length))
            }
        };
        self.lengths[index] = length;
        let mut at = index + 1;
        while at <= self.count() {
            self.counts[at] += added;
            self.sums[at] += change;
            at += at.isolate_lowest_one();
        }
        true
    }

    pub fn guess(&self) -> f32 {
        match self.measured_rows {
            0 => self.estimated,
            measured => self.measured / measured as f32,
        }
    }

    pub fn height(&self, index: usize) -> f32 {
        self.length(index).unwrap_or_else(|| self.guess())
    }

    pub fn position(&self, index: usize) -> f32 {
        let index = index.min(self.count());
        let (measured, sum) = self.measured_before(index);
        (index - measured) as f32 * self.guess() + sum as f32
    }

    pub fn total(&self) -> f32 {
        (self.count() - self.measured_rows) as f32 * self.guess() + self.measured
    }

    pub fn index_at(&self, position: f32) -> usize {
        if self.count() == 0 {
            return 0;
        }
        let (mut low, mut high) = (0, self.count() - 1);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            match self.position(mid) <= position {
                true => low = mid,
                false => high = mid - 1,
            }
        }
        low
    }
}

#[cfg(test)]
mod tests;
