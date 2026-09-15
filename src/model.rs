use crate::{
    Result,
    data::{Alternative, Case, validate_alternatives},
};
use serde::{Deserialize, Serialize};

/// Extension boundary: return one normalized probability per alternative.
pub trait ChoiceModel {
    fn probabilities(&self, alternatives: &[Alternative]) -> Result<Vec<f64>>;
}

pub fn softmax(logits: &[f64]) -> Result<Vec<f64>> {
    if logits.is_empty() || logits.iter().any(|x| !x.is_finite()) {
        return Err("non-finite or empty utility vector".into());
    }
    let max = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut p: Vec<f64> = logits.iter().map(|x| (x - max).exp()).collect();
    let sum: f64 = p.iter().sum();
    for v in &mut p {
        *v /= sum;
    }
    Ok(p)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinearChoice {
    pub coefficients: Vec<f64>,
    pub scales: Vec<f64>,
    pub temperature: f64,
}
impl ChoiceModel for LinearChoice {
    fn probabilities(&self, alternatives: &[Alternative]) -> Result<Vec<f64>> {
        self.validate()?;
        validate_alternatives(alternatives, self.coefficients.len())?;
        softmax(
            &alternatives
                .iter()
                .map(|a| {
                    a.features
                        .iter()
                        .zip(&self.coefficients)
                        .zip(&self.scales)
                        .map(|((x, b), s)| x * b / s)
                        .sum::<f64>()
                        / self.temperature
                })
                .collect::<Vec<_>>(),
        )
    }
}
impl LinearChoice {
    pub fn validate(&self) -> Result<()> {
        if self.coefficients.is_empty()
            || self.coefficients.len() != self.scales.len()
            || self.coefficients.iter().any(|x| !x.is_finite())
            || self.scales.iter().any(|x| !x.is_finite() || *x <= 0.)
            || !self.temperature.is_finite()
            || self.temperature <= 0.
        {
            return Err("invalid model coefficients/scales/temperature".into());
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Fit {
    pub model: LinearChoice,
    pub iterations: usize,
    pub converged: bool,
    pub gradient_norm: f64,
    pub objective: f64,
}

/// Weighted conditional logit, train-only RMS scaling, ridge penalty.
/// Backtracking gradient descent on a convex objective; convergence is reported.
pub fn fit(cases: &[Case], dimensions: usize, ridge: f64) -> Result<Fit> {
    if cases.is_empty() || dimensions == 0 || !ridge.is_finite() || ridge <= 0. {
        return Err("invalid fit arguments".into());
    }
    for c in cases {
        validate_alternatives(&c.alternatives, dimensions)?;
        if c.chosen >= c.alternatives.len() || !c.weight.is_finite() || c.weight <= 0. {
            return Err("invalid training case".into());
        }
    }
    let mut scales = vec![0.; dimensions];
    let mut count = 0.;
    for c in cases {
        for a in &c.alternatives {
            for (s, x) in scales.iter_mut().zip(&a.features) {
                *s += c.weight * x * x;
            }
            count += c.weight;
        }
    }
    for s in &mut scales {
        *s = (*s / count).sqrt().max(1e-8);
    }
    let mut model = LinearChoice {
        coefficients: vec![0.; dimensions],
        scales,
        temperature: 1.,
    };
    let mut iterations = 0;
    for iteration in 0..2000 {
        iterations = iteration + 1;
        let (loss, gradient) = objective(cases, &model, ridge)?;
        let norm_sq: f64 = gradient.iter().map(|g| g * g).sum();
        if norm_sq.sqrt() < 1e-6 {
            break;
        }
        let mut step = 8.;
        let mut accepted = false;
        for _ in 0..40 {
            let mut candidate = model.clone();
            for (b, g) in candidate.coefficients.iter_mut().zip(&gradient) {
                *b -= step * g;
            }
            let (next, _) = objective(cases, &candidate, ridge)?;
            if next <= loss - 1e-4 * step * norm_sq {
                model = candidate;
                accepted = true;
                break;
            }
            step *= 0.5;
        }
        if !accepted {
            break;
        }
    }
    let (value, gradient) = objective(cases, &model, ridge)?;
    let gradient_norm = gradient.iter().map(|g| g * g).sum::<f64>().sqrt();
    Ok(Fit {
        model,
        iterations,
        converged: gradient_norm < 1e-5,
        gradient_norm,
        objective: value,
    })
}

pub fn objective(cases: &[Case], model: &LinearChoice, ridge: f64) -> Result<(f64, Vec<f64>)> {
    let mut loss = 0.;
    let mut gradient = vec![0.; model.coefficients.len()];
    let total: f64 = cases.iter().map(|c| c.weight).sum();
    for c in cases {
        let logits: Vec<f64> = c
            .alternatives
            .iter()
            .map(|a| {
                a.features
                    .iter()
                    .zip(&model.coefficients)
                    .zip(&model.scales)
                    .map(|((x, b), s)| x * b / s)
                    .sum()
            })
            .collect();
        let p = softmax(&logits)?;
        let max = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let lse = max + logits.iter().map(|x| (x - max).exp()).sum::<f64>().ln();
        loss += c.weight * (lse - logits[c.chosen]) / total;
        for (j, a) in c.alternatives.iter().enumerate() {
            let residual = p[j] - if j == c.chosen { 1. } else { 0. };
            for ((g, x), s) in gradient.iter_mut().zip(&a.features).zip(&model.scales) {
                *g += c.weight * residual * x / s / total;
            }
        }
    }
    for (g, b) in gradient.iter_mut().zip(&model.coefficients) {
        loss += 0.5 * ridge * b * b;
        *g += ridge * b;
    }
    Ok((loss, gradient))
}
