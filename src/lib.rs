//! Auditable choice modeling. No network, telemetry, or global state in the core.
pub mod ballot;
pub mod data;
pub mod evaluate;
pub mod field;
pub mod intake;
pub mod llm;
pub mod market;
pub mod model;
pub mod price_test;
pub mod simulate;
pub mod study;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Stable SplitMix64 for replayable simulation, not cryptography.
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }
    pub fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = (self.next_u64() % (i + 1) as u64) as usize;
            values.swap(i, j);
        }
    }
    pub fn categorical(&mut self, p: &[f64]) -> usize {
        let u = self.uniform();
        let mut total = 0.;
        for (i, value) in p.iter().enumerate() {
            total += value;
            if u < total {
                return i;
            }
        }
        p.len() - 1
    }
}
