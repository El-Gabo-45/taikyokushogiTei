pub(super) struct SplitMix(pub(super) u64);
impl SplitMix {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Pick an index with probability proportional to `exp(score / temperature)`.
///
/// `temperature <= 0` (or fewer than two candidates) is greedy. The
/// subtraction of the maximum score keeps the exponentials in range for
/// mate-sized labels (`|score|` up to ~1e6).
pub(super) fn sample_softmax(scores: &[i32], temperature: f64, rng: &mut SplitMix) -> usize {
    if scores.len() <= 1 || temperature <= 0.0 {
        return 0;
    }
    let max = f64::from(*scores.iter().max().unwrap_or(&0));
    let mut total = 0.0;
    let mut weights = Vec::with_capacity(scores.len());
    for &score in scores {
        let w = ((f64::from(score) - max) / temperature).exp();
        total += w;
        weights.push(w);
    }
    if total <= 0.0 || !total.is_finite() {
        return 0;
    }
    let mut draw = (rng.next() as f64 / u64::MAX as f64) * total;
    for (i, w) in weights.iter().enumerate() {
        draw -= w;
        if draw <= 0.0 {
            return i;
        }
    }
    weights.len() - 1
}
