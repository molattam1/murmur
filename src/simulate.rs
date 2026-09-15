use crate::{
    Result, Rng,
    data::{Alternative, validate_alternatives},
    model::{ChoiceModel, LinearChoice},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub weight: f64,
    pub coefficients: Vec<f64>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub name: String,
    pub alternatives: Vec<Alternative>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub name: String,
    pub evidence: String,
    pub feature_names: Vec<String>,
    pub segments: Vec<Segment>,
    pub scenarios: Vec<Scenario>,
}
#[derive(Serialize)]
pub struct ScenarioResult {
    pub name: String,
    pub alternative_ids: Vec<String>,
    pub expected_shares: Vec<f64>,
    pub sampled_shares: Vec<f64>,
    pub monte_carlo_standard_errors: Vec<f64>,
    pub segment_shares: Vec<Vec<f64>>,
}
#[derive(Serialize)]
pub struct Simulation {
    pub schema_version: u32,
    pub study: Study,
    pub seed: u64,
    pub draws: usize,
    pub interpretation: String,
    pub scenarios: Vec<ScenarioResult>,
    pub elapsed_ms: u128,
}
pub fn run(study: Study, draws: usize, seed: u64) -> Result<Simulation> {
    if draws == 0 || draws > 100_000_000 {
        return Err("draws must be 1..100000000".into());
    }
    if study.evidence.is_empty()
        || study.name.is_empty()
        || study.segments.is_empty()
        || study.scenarios.is_empty()
        || study.feature_names.is_empty()
    {
        return Err("study metadata, segments and scenarios required".into());
    }
    let mut names = BTreeSet::new();
    let mut weight = 0.;
    for s in &study.segments {
        if s.name.is_empty()
            || !names.insert(&s.name)
            || !s.weight.is_finite()
            || s.weight <= 0.
            || s.coefficients.len() != study.feature_names.len()
            || s.coefficients.iter().any(|b| !b.is_finite())
        {
            return Err("invalid segment".into());
        }
        weight += s.weight;
    }
    if !weight.is_finite() {
        return Err("invalid total segment weight".into());
    }
    let weights: Vec<_> = study.segments.iter().map(|s| s.weight / weight).collect();
    let mut scenario_names = BTreeSet::new();
    let start = std::time::Instant::now();
    let mut results = vec![];
    for scenario in &study.scenarios {
        if scenario.name.is_empty() || !scenario_names.insert(&scenario.name) {
            return Err("duplicate/empty scenario name".into());
        }
        validate_alternatives(&scenario.alternatives, study.feature_names.len())?;
        let probabilities = study
            .segments
            .iter()
            .map(|s| {
                LinearChoice {
                    coefficients: s.coefficients.clone(),
                    scales: vec![1.; s.coefficients.len()],
                    temperature: 1.,
                }
                .probabilities(&scenario.alternatives)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut expected = vec![0.; scenario.alternatives.len()];
        for (p, w) in probabilities.iter().zip(&weights) {
            for (e, p) in expected.iter_mut().zip(p) {
                *e += w * p;
            }
        }
        let mut counts = vec![0; expected.len()];
        // Common random numbers across scenarios reduce noise in comparisons.
        let mut rng = Rng(seed);
        for _ in 0..draws {
            let s = rng.categorical(&weights);
            counts[rng.categorical(&probabilities[s])] += 1;
        }
        results.push(ScenarioResult {
            name: scenario.name.clone(),
            alternative_ids: scenario.alternatives.iter().map(|a| a.id.clone()).collect(),
            sampled_shares: counts.iter().map(|c| *c as f64 / draws as f64).collect(),
            monte_carlo_standard_errors: expected
                .iter()
                .map(|p| (p * (1. - p) / draws as f64).sqrt())
                .collect(),
            expected_shares: expected,
            segment_shares: probabilities,
        });
    }
    Ok(Simulation { schema_version: 1, study, seed, draws,
        interpretation: "ASSUMPTION-DRIVEN scenario, not a validated market forecast. Standard errors measure simulation noise only; no human sample size or real-world confidence is implied.".into(), scenarios: results, elapsed_ms: start.elapsed().as_millis() })
}
