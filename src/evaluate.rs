use crate::{
    Result,
    data::{Alternative, Case, Dataset, split},
    model::{ChoiceModel, LinearChoice, fit},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Metrics {
    pub cases: usize,
    pub weight: f64,
    pub accuracy: f64,
    pub log_loss: f64,
    /// Sum over classes, then weighted mean over cases (range 0..2).
    pub brier: f64,
    pub share_mae: f64,
    /// Ten fixed bins of top-choice confidence; descriptive on small samples.
    pub ece: f64,
}

pub fn score(cases: &[Case], predictions: &[Vec<f64>]) -> Result<Metrics> {
    if cases.is_empty() || cases.len() != predictions.len() {
        return Err("prediction/case mismatch".into());
    }
    let mut m = Metrics {
        cases: cases.len(),
        weight: 0.,
        accuracy: 0.,
        log_loss: 0.,
        brier: 0.,
        share_mae: 0.,
        ece: 0.,
    };
    let mut shares = BTreeMap::<String, (f64, f64)>::new();
    let mut bins = [(0., 0., 0.); 10];
    for (c, p) in cases.iter().zip(predictions) {
        if c.chosen >= c.alternatives.len() || !c.weight.is_finite() || c.weight <= 0. {
            return Err("invalid evaluation label or weight".into());
        }
        if p.len() != c.alternatives.len()
            || p.iter().any(|v| !v.is_finite() || *v < 0. || *v > 1.)
            || (p.iter().sum::<f64>() - 1.).abs() > 1e-6
        {
            return Err("invalid probability vector (must sum to one)".into());
        }
        let best = p
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| b.0.cmp(&a.0)))
            .unwrap()
            .0;
        let correct = if best == c.chosen { 1. } else { 0. };
        m.weight += c.weight;
        m.accuracy += correct * c.weight;
        m.log_loss -= c.weight * p[c.chosen].max(1e-15).ln();
        for (j, a) in c.alternatives.iter().enumerate() {
            let y = if j == c.chosen { 1. } else { 0. };
            m.brier += c.weight * (p[j] - y).powi(2);
            let pair = shares.entry(a.id.clone()).or_default();
            pair.0 += c.weight * p[j];
            pair.1 += c.weight * y;
        }
        let bin = ((p[best] * 10.) as usize).min(9);
        bins[bin].0 += c.weight;
        bins[bin].1 += c.weight * p[best];
        bins[bin].2 += c.weight * correct;
    }
    m.accuracy /= m.weight;
    m.log_loss /= m.weight;
    m.brier /= m.weight;
    m.share_mae = shares
        .values()
        .map(|(p, y)| (p - y).abs() / m.weight)
        .sum::<f64>()
        / shares.len() as f64;
    m.ece = bins
        .iter()
        .filter(|b| b.0 > 0.)
        .map(|b| (b.1 - b.2).abs() / m.weight)
        .sum();
    Ok(m)
}

pub fn predict(model: &dyn ChoiceModel, cases: &[Case]) -> Result<Vec<Vec<f64>>> {
    cases
        .iter()
        .map(|c| model.probabilities(&c.alternatives))
        .collect()
}

pub struct Shares(BTreeMap<String, f64>);
impl Shares {
    pub fn train(cases: &[Case]) -> Self {
        let mut map = BTreeMap::new();
        for c in cases {
            for a in &c.alternatives {
                map.entry(a.id.clone()).or_insert(1.);
            }
            *map.entry(c.alternatives[c.chosen].id.clone()).or_insert(1.) += c.weight;
        }
        Self(map)
    }
}
impl ChoiceModel for Shares {
    fn probabilities(&self, alts: &[Alternative]) -> Result<Vec<f64>> {
        let mut p: Vec<f64> = alts
            .iter()
            .map(|a| *self.0.get(&a.id).unwrap_or(&1.))
            .collect();
        let sum: f64 = p.iter().sum();
        for x in &mut p {
            *x /= sum;
        }
        Ok(p)
    }
}

#[derive(Serialize)]
pub struct Trial {
    pub seed: u64,
    pub train_cases: usize,
    pub validation_cases: usize,
    pub test_case_ids: Vec<String>,
    pub ridge: f64,
    pub optimizer_converged: bool,
    pub optimizer_gradient_norm: f64,
    pub model: LinearChoice,
    pub uniform: Metrics,
    pub historical_share: Metrics,
    pub conditional_logit: Metrics,
    pub test_predictions: Vec<Vec<f64>>,
}

pub fn trial(data: &Dataset, seed: u64) -> Result<Trial> {
    data.validate()?;
    let (train, validation, test) = split(&data.cases, seed)?;
    let mut best: Option<(f64, f64, crate::model::Fit)> = None;
    for ridge in [0.0001, 0.001, 0.01, 0.1] {
        let mut fitted = fit(&train, data.feature_names.len(), ridge)?;
        let mut best_temp = (f64::INFINITY, 1.);
        for temperature in [0.5, 0.75, 1., 1.25, 1.5, 2.] {
            fitted.model.temperature = temperature;
            let loss = score(&validation, &predict(&fitted.model, &validation)?)?.log_loss;
            if loss < best_temp.0 {
                best_temp = (loss, temperature);
            }
        }
        fitted.model.temperature = best_temp.1;
        if best.as_ref().is_none_or(|b| best_temp.0 < b.0) {
            best = Some((best_temp.0, ridge, fitted));
        }
    }
    let (_, ridge, fitted) = best.unwrap();
    let test_predictions = predict(&fitted.model, &test)?;
    let uniform: Vec<_> = test
        .iter()
        .map(|c| vec![1. / c.alternatives.len() as f64; c.alternatives.len()])
        .collect();
    Ok(Trial {
        seed,
        train_cases: train.len(),
        validation_cases: validation.len(),
        test_case_ids: test.iter().map(|c| c.id.clone()).collect(),
        ridge,
        optimizer_converged: fitted.converged,
        optimizer_gradient_norm: fitted.gradient_norm,
        uniform: score(&test, &uniform)?,
        historical_share: score(&test, &predict(&Shares::train(&train), &test)?)?,
        conditional_logit: score(&test, &test_predictions)?,
        model: fitted.model,
        test_predictions,
    })
}

#[derive(Serialize)]
pub struct Evaluation {
    pub schema_version: u32,
    pub dataset: String,
    pub provenance: String,
    pub feature_names: Vec<String>,
    pub protocol: String,
    pub trials: Vec<Trial>,
    pub elapsed_ms: u128,
}
pub fn benchmark(data: &Dataset, seeds: &[u64]) -> Result<Evaluation> {
    if seeds.is_empty() {
        return Err("at least one seed required".into());
    }
    let start = std::time::Instant::now();
    let trials = seeds
        .iter()
        .map(|seed| trial(data, *seed))
        .collect::<Result<_>>()?;
    Ok(Evaluation { schema_version: 1, dataset: data.name.clone(), provenance: data.provenance.clone(), feature_names: data.feature_names.clone(),
        protocol: "60/20/20 group split; train-only RMS scaling; ridge and temperature selected on validation log loss; untouched test; repeated splits overlap and are NOT independent replications".into(),
        trials, elapsed_ms: start.elapsed().as_millis() })
}
