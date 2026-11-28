use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub id: String,
    pub features: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    /// All observations from a respondent/study stay in one split.
    pub group: String,
    pub alternatives: Vec<Alternative>,
    pub chosen: usize,
    #[serde(default = "one")]
    pub weight: f64,
    #[serde(default)]
    pub context: String,
}
fn one() -> f64 {
    1.
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    pub name: String,
    pub provenance: String,
    pub feature_names: Vec<String>,
    pub cases: Vec<Case>,
}

pub fn validate_alternatives(alts: &[Alternative], dimensions: usize) -> Result<()> {
    if alts.len() < 2 {
        return Err("at least two alternatives required".into());
    }
    let mut ids = BTreeSet::new();
    for a in alts {
        if a.id.is_empty() || !ids.insert(&a.id) {
            return Err("empty/duplicate alternative id".into());
        }
        if a.features.len() != dimensions
            || a.features.iter().any(|x| !x.is_finite() || x.abs() > 1e9)
        {
            return Err("invalid feature dimensions or values".into());
        }
    }
    Ok(())
}

impl Dataset {
    pub fn validate(&self) -> Result<()> {
        if self.name.is_empty()
            || self.provenance.is_empty()
            || self.cases.is_empty()
            || self.feature_names.is_empty()
        {
            return Err("dataset name, provenance, features and cases are required".into());
        }
        if self.feature_names.iter().any(|f| f.is_empty())
            || self.feature_names.iter().collect::<BTreeSet<_>>().len() != self.feature_names.len()
        {
            return Err("feature names must be nonempty and unique".into());
        }
        let mut ids = BTreeSet::new();
        for c in &self.cases {
            if c.id.is_empty() || c.group.is_empty() || !ids.insert(&c.id) {
                return Err("case ids must be unique; ids and groups cannot be empty".into());
            }
            validate_alternatives(&c.alternatives, self.feature_names.len())?;
            if c.chosen >= c.alternatives.len()
                || !c.weight.is_finite()
                || c.weight <= 0.
                || c.weight > 1e9
            {
                return Err("invalid chosen index or weight".into());
            }
        }
        Ok(())
    }
}

/// Group-level split. Sorted group ids make it invariant to input row ordering.
pub fn split(cases: &[Case], seed: u64) -> Result<(Vec<Case>, Vec<Case>, Vec<Case>)> {
    let mut groups = BTreeMap::<String, Vec<Case>>::new();
    for c in cases {
        groups.entry(c.group.clone()).or_default().push(c.clone());
    }
    let (train, validation, test) = split_groups(groups.into_values().collect(), seed)?;
    Ok((train.concat(), validation.concat(), test.concat()))
}

/// The caller supplies groups in stable key order. Shuffle groups, keeping all
/// observations from one participant together in the same partition.
pub(crate) fn split_groups<T>(mut groups: Vec<T>, seed: u64) -> Result<(Vec<T>, Vec<T>, Vec<T>)> {
    if groups.len() < 10 {
        return Err("evaluation requires at least ten independent groups".into());
    }
    crate::Rng(seed).shuffle(&mut groups);
    let n = groups.len();
    let test = groups.split_off(n * 8 / 10);
    let validation = groups.split_off(n * 6 / 10);
    Ok((groups, validation, test))
}
