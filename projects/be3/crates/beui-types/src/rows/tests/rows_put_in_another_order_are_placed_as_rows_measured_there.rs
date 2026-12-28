use super::*;

#[test]
fn rows_put_in_another_order_are_placed_as_rows_measured_there() {
    let mut random = 11_u64;
    let mut next = |below: usize| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (random >> 33) as usize % below
    };
    let mut metrics = RowMetrics::new(40, 10.0);
    let mut lengths: Vec<Option<f32>> = vec![None; 40];
    for _ in 0..500 {
        for _ in 0..next(3) {
            let at = next(lengths.len());
            let length = next(200) as f32 / 4.0;
            metrics.record(at, length);
            lengths[at] = Some(length);
        }
        let first = next(lengths.len());
        let before: Vec<Option<usize>> = (0..1 + next(30))
            .map(|_| Some(next(lengths.len() + 10)).filter(|at| *at < lengths.len()))
            .collect();
        metrics.reorder(first, &before);
        let moved: Vec<Option<f32>> = before.iter().map(|at| lengths[(*at)?]).collect();
        lengths.truncate(first);
        lengths.extend(moved);

        let mut fresh = RowMetrics::new(lengths.len(), 10.0);
        for (at, length) in lengths.iter().enumerate() {
            if let Some(length) = length {
                fresh.record(at, *length);
            }
        }
        assert_eq!(metrics.count(), fresh.count());
        assert_eq!(metrics.total(), fresh.total());
        for at in 0..=lengths.len() {
            assert_eq!(metrics.length(at), fresh.length(at));
            assert_eq!(metrics.position(at), fresh.position(at));
        }
    }
}
