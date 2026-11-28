//! Analyze returned choice questionnaires. All respondents see the frozen design.
//! Model estimation uses counts for identical observations within each split.
use crate::{
    Result,
    data::{Alternative, Case, split_groups},
    evaluate::{Shares, score},
    model::{ChoiceModel, LinearChoice, fit},
    price_test::{Offer, PriceTest},
};
use serde::{
    Deserialize, Serialize,
    de::{self, MapAccess, Visitor},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub const MAX_RESPONSES: usize = 5000;
const SPLIT_SEED: u64 = 42;
const MIN_PARTICIPANTS: usize = 10;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub schema_version: u32,
    pub title: String,
    pub audience: String,
    pub question: String,
    pub features: Vec<String>,
    pub tasks: Vec<Task>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub options: Vec<OptionCard>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionCard {
    pub id: String,
    pub label: String,
    pub description: String,
    pub features: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub schema_version: u32,
    pub design_id: String,
    pub participant_id: String,
    #[serde(deserialize_with = "parse_choices")]
    pub choices: BTreeMap<String, String>,
}

fn parse_choices<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<String, String>, D::Error> {
    struct ChoiceMap;
    impl<'de> Visitor<'de> for ChoiceMap {
        type Value = BTreeMap<String, String>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("one choice per task ID")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut choices = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if choices.insert(key, value).is_some() {
                    return Err(de::Error::custom("duplicate task in returned choices"));
                }
            }
            Ok(choices)
        }
    }
    d.deserialize_map(ChoiceMap)
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn check_text(name: &str, s: &str, limit: usize, required: bool) -> Result<()> {
    if (required && s.trim().is_empty())
        || s.len() > limit
        || s.chars()
            .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return Err(format!("invalid {name} (limit {limit} UTF-8 bytes)").into());
    }
    Ok(())
}

pub fn design_id(spec: &Spec) -> Result<String> {
    if spec.schema_version != 1 {
        return Err("field design schema_version must be 1".into());
    }
    check_text("title", &spec.title, 200, true)?;
    check_text("audience", &spec.audience, 1024, true)?;
    check_text("question", &spec.question, 1024, true)?;
    if !(1..=16).contains(&spec.features.len()) || !(1..=24).contains(&spec.tasks.len()) {
        return Err("a field study requires 1..16 features and 1..24 tasks".into());
    }
    let mut names = BTreeSet::new();
    for name in &spec.features {
        check_text("feature name", name, 64, true)?;
        if !names.insert(name.trim()) {
            return Err("duplicate feature name".into());
        }
    }
    let mut tasks = BTreeSet::new();
    for task in &spec.tasks {
        if !valid_id(&task.id) || !tasks.insert(&task.id) || !(2..=8).contains(&task.options.len())
        {
            return Err("each task needs a unique ID and 2..8 options".into());
        }
        let mut ids = BTreeSet::new();
        for card in &task.options {
            if !valid_id(&card.id) || !ids.insert(card.id.as_str()) {
                return Err("each option needs a unique ID within its task".into());
            }
            check_text("option label", &card.label, 160, true)?;
            check_text("option description", &card.description, 1024, false)?;
            if card.features.len() != spec.features.len()
                || card
                    .features
                    .iter()
                    .any(|x| !x.is_finite() || x.abs() > 1e9)
            {
                return Err(
                    "option features must match the design and contain finite values within ±1e9"
                        .into(),
                );
            }
        }
        if !ids.contains("none") {
            return Err("each task requires an opt-out option with id 'none'".into());
        }
    }
    // Browsers serialize -0.0 as zero. Both represent the same modeled feature.
    let mut canonical = spec.clone();
    for task in &mut canonical.tasks {
        for option in &mut task.options {
            for value in &mut option.features {
                if *value == 0.0 {
                    *value = 0.0;
                }
            }
        }
    }
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&canonical)?)
    ))
}

#[derive(Debug, Serialize)]
pub struct FieldReport {
    pub schema_version: u32,
    pub engine_version: &'static str,
    pub design_id: String,
    pub title: String,
    pub audience: String,
    pub question: String,
    pub features: Vec<String>,
    pub participant_count: usize,
    pub choice_count: usize,
    pub status: &'static str,
    pub observed_tasks: Vec<ObservedTask>,
    pub price_effects: Vec<PriceDifference>,
    pub validation: Option<Validation>,
    pub limitations: Vec<String>,
}

/// Within-respondent differences in questionnaire choice at the two own prices.
#[derive(Debug, Serialize)]
pub struct PriceDifference {
    pub id: String,
    pub label: String,
    pub currency: String,
    pub low_price: f64,
    pub high_price: f64,
    pub comparisons_per_price: usize,
    pub low_count: usize,
    pub high_count: usize,
    pub low_share: f64,
    pub high_share: f64,
    pub change_pp: f64,
}

#[derive(Debug, Serialize)]
pub struct ObservedTask {
    pub task_id: String,
    pub options: Vec<ObservedOption>,
}

#[derive(Debug, Serialize)]
pub struct ObservedOption {
    pub id: String,
    pub label: String,
    pub description: String,
    pub features: Vec<f64>,
    pub count: usize,
    pub share: f64,
}

#[derive(Debug, Serialize)]
pub struct Validation {
    pub seed: u64,
    pub train_participants: usize,
    pub validation_participants: usize,
    pub test_participants: usize,
    pub accuracy_tie_rule: &'static str,
    pub ridge: f64,
    pub converged: bool,
    pub model: LinearChoice,
    pub conditional_logit: Scores,
    pub historical_share: Scores,
    pub uniform: Scores,
    pub tasks: Vec<HoldoutTask>,
}

#[derive(Debug, Serialize, Default)]
pub struct Scores {
    pub accuracy: f64,
    pub log_loss: f64,
    pub brier: f64,
    /// Mean over tasks of mean absolute option-share errors, in percentage points.
    pub share_mae_pp: f64,
}

#[derive(Debug, Serialize)]
pub struct HoldoutTask {
    pub task_id: String,
    pub options: Vec<HoldoutOption>,
}

#[derive(Debug, Serialize)]
pub struct HoldoutOption {
    pub id: String,
    pub label: String,
    pub count: usize,
    pub observed_share: f64,
    pub predicted_share: f64,
    pub historical_share: f64,
    pub uniform_share: f64,
}

/// Reduced rank of within-task contrasts means at least one feature effect
/// cannot be separated from another (or disappears from the choice odds).
fn contrast_rank(spec: &Spec) -> usize {
    let mut matrix = Vec::new();
    let dimensions = spec.features.len();
    for task in &spec.tasks {
        let reference = &task.options[0].features;
        for offer in &task.options[1..] {
            matrix.push(
                offer
                    .features
                    .iter()
                    .zip(reference)
                    .map(|(a, b)| a - b)
                    .collect::<Vec<_>>(),
            );
        }
    }
    // Normalize columns first, since an attribute may be expressed in cents or dollars.
    for j in 0..dimensions {
        let scale = matrix.iter().map(|row| row[j].abs()).fold(0.0, f64::max);
        if scale > 0.0 {
            for row in &mut matrix {
                row[j] /= scale;
            }
        }
    }
    let mut rank = 0;
    for j in 0..dimensions {
        let Some(pivot) =
            (rank..matrix.len()).max_by(|&a, &b| matrix[a][j].abs().total_cmp(&matrix[b][j].abs()))
        else {
            break;
        };
        if matrix[pivot][j].abs() <= 1e-9 {
            continue;
        }
        matrix.swap(rank, pivot);
        let (pivots, remainder) = matrix.split_at_mut(rank + 1);
        let basis = &pivots[rank];
        for row in remainder {
            let factor = row[j] / basis[j];
            for k in j..dimensions {
                row[k] -= factor * basis[k];
            }
        }
        rank += 1;
    }
    rank
}

// Each returned file contributes one option index for each task, in design order.
// Sorting by participant ID makes the split reproducible across import order.
fn rows(spec: &Spec, id: &str, responses: &[Response]) -> Result<Vec<Vec<usize>>> {
    let mut people = BTreeMap::new();
    for response in responses {
        if response.schema_version != 1 || response.design_id != id {
            return Err(
                "response version or design fingerprint differs from this field study".into(),
            );
        }
        if !valid_id(&response.participant_id) {
            return Err("invalid participant ID (use up to 64 ASCII letters, digits, hyphens or underscores)".into());
        }
        if response.choices.len() != spec.tasks.len() {
            return Err("each response must contain exactly one choice for every task".into());
        }
        let mut selected = Vec::with_capacity(spec.tasks.len());
        for task in &spec.tasks {
            let choice = response
                .choices
                .get(&task.id)
                .and_then(|id| task.options.iter().position(|offer| &offer.id == id))
                .ok_or_else(|| format!("missing or unknown choice in task '{}'", task.id))?;
            selected.push(choice);
        }
        if people.insert(&response.participant_id, selected).is_some() {
            return Err("duplicate participant ID in returned responses".into());
        }
    }
    Ok(people.into_values().collect())
}

fn counts(spec: &Spec, rows: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut totals: Vec<_> = spec
        .tasks
        .iter()
        .map(|task| vec![0; task.options.len()])
        .collect();
    for row in rows {
        for (options, &selected) in totals.iter_mut().zip(row) {
            options[selected] += 1;
        }
    }
    totals
}

fn task_cases(alternatives: &[Alternative], counts: &[usize]) -> Vec<Case> {
    counts
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(chosen, &n)| Case {
            id: String::new(),
            group: String::new(),
            context: String::new(),
            alternatives: alternatives.to_vec(),
            chosen,
            weight: n as f64,
        })
        .collect()
}

fn scores(cases: &[Vec<Case>], tables: &[Vec<f64>]) -> Result<Scores> {
    let mut summary = Scores::default();
    for (task, table) in cases.iter().zip(tables) {
        let m = score(task, &vec![table.clone(); task.len()])?;
        let weight = 1.0 / cases.len() as f64;
        // A uniform forecast earns its expected chance accuracy whatever order
        // the questionnaire author used for the cards.
        let top = table.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let ties = table.iter().filter(|&&p| p == top).count();
        let chosen_top = task
            .iter()
            .filter(|case| table[case.chosen] == top)
            .map(|case| case.weight)
            .sum::<f64>();
        summary.accuracy += weight * chosen_top / (m.weight * ties as f64);
        summary.log_loss += weight * m.log_loss;
        summary.brier += weight * m.brier;
        summary.share_mae_pp += 100.0 * weight * m.share_mae;
    }
    Ok(summary)
}

fn predict_tasks(model: &LinearChoice, tasks: &[Vec<Alternative>]) -> Result<Vec<Vec<f64>>> {
    tasks.iter().map(|task| model.probabilities(task)).collect()
}

fn evaluate(
    spec: &Spec,
    rows: Vec<Vec<usize>>,
    limitations: &mut Vec<String>,
) -> Result<Validation> {
    let (train, validation, test) = split_groups(rows, SPLIT_SEED)?;
    let alternatives: Vec<Vec<_>> = spec
        .tasks
        .iter()
        .map(|t| {
            t.options
                .iter()
                .map(|o| Alternative {
                    id: o.id.clone(),
                    features: o.features.clone(),
                })
                .collect()
        })
        .collect();
    let pack = |counts: &[Vec<usize>]| {
        alternatives
            .iter()
            .zip(counts)
            .map(|(alts, n)| task_cases(alts, n))
            .collect::<Vec<_>>()
    };
    let train_cases = pack(&counts(spec, &train));
    let validation_cases = pack(&counts(spec, &validation));
    let test_counts = counts(spec, &test);
    let test_cases = pack(&test_counts);
    if train_cases.iter().all(|task| task.len() == 1) {
        limitations.push("Training respondents agreed on every task. Feature estimates can be sensitive to regularization.".into());
    }
    let historical: Vec<_> = train_cases
        .iter()
        .zip(&alternatives)
        .map(|(cases, alts)| Shares::train(cases).probabilities(alts))
        .collect::<Result<_>>()?;
    let train_cases = train_cases.into_iter().flatten().collect::<Vec<_>>();
    let mut best = None;
    for ridge in [1., 0.1, 0.01] {
        let fitted = fit(&train_cases, spec.features.len(), ridge)?;
        let predictions = predict_tasks(&fitted.model, &alternatives)?;
        let loss = scores(&validation_cases, &predictions)?.log_loss;
        if best.as_ref().is_none_or(|(prior, _, _)| loss < *prior) {
            best = Some((loss, ridge, fitted));
        }
    }
    let (_, ridge, fit) = best.expect("the regularization grid has candidates");
    let predictions = predict_tasks(&fit.model, &alternatives)?;
    let uniform: Vec<_> = alternatives
        .iter()
        .map(|a| vec![1.0 / a.len() as f64; a.len()])
        .collect();
    let tasks = spec
        .tasks
        .iter()
        .enumerate()
        .map(|(t, task)| HoldoutTask {
            task_id: task.id.clone(),
            options: task
                .options
                .iter()
                .enumerate()
                .map(|(i, option)| HoldoutOption {
                    id: option.id.clone(),
                    label: option.label.clone(),
                    count: test_counts[t][i],
                    observed_share: test_counts[t][i] as f64 / test.len() as f64,
                    predicted_share: predictions[t][i],
                    historical_share: historical[t][i],
                    uniform_share: uniform[t][i],
                })
                .collect(),
        })
        .collect();
    if !fit.converged {
        limitations.push("The estimator stopped before its convergence tolerance. Interpret fitted parameters cautiously.".into());
    }
    limitations.push("The holdout measures predictions for other participants answering the same offers. New tasks and purchasing behavior require separate evaluations.".into());
    Ok(Validation {
        seed: SPLIT_SEED,
        train_participants: train.len(),
        validation_participants: validation.len(),
        test_participants: test.len(),
        accuracy_tie_rule: "Tied top choices receive equal fractional credit.",
        ridge,
        converged: fit.converged,
        model: fit.model,
        conditional_logit: scores(&test_cases, &predictions)?,
        historical_share: scores(&test_cases, &historical)?,
        uniform: scores(&test_cases, &uniform)?,
        tasks,
    })
}

// Regenerate the complete factorial instrument, including the visible prices.
// A custom design with the same feature names can describe different offers.
fn matched_price_design(spec: &Spec) -> Option<String> {
    if spec.tasks.len() != 4 || spec.features.len() != 3 {
        return None;
    }
    let currency = spec.features[2].strip_prefix("price_")?;
    let offer = |i: usize| -> Option<Offer> {
        let card = spec.tasks[0].options.get(i)?;
        let low = *card.features.get(2)?;
        let high = *spec.tasks[3].options.get(i)?.features.get(2)?;
        let suffix = format!(" · {currency} {low:.2}");
        Some(Offer {
            name: card.label.clone(),
            description: card.description.strip_suffix(&suffix)?.into(),
            low,
            high,
        })
    };
    let reconstructed = PriceTest {
        title: spec.title.clone(),
        audience: spec.audience.clone(),
        question: spec.question.clone(),
        currency: currency.into(),
        offers: [offer(0)?, offer(1)?],
    }
    .design()
    .ok()?;
    (reconstructed == *spec).then(|| currency.to_owned())
}

fn price_differences(
    spec: &Spec,
    totals: &[Vec<usize>],
    participants: usize,
) -> Vec<PriceDifference> {
    let Some(currency) = matched_price_design(spec) else {
        return Vec::new();
    };
    let comparisons_per_price = 2 * participants;
    (0..2)
        .map(|i| {
            let card = &spec.tasks[0].options[i];
            let low_price = card.features[2];
            let high_price = spec.tasks[3].options[i].features[2];
            let mut low_count = 0;
            let mut high_count = 0;
            for (task, counts) in spec.tasks.iter().zip(totals) {
                if task.options[i].features[2] == low_price {
                    low_count += counts[i];
                } else {
                    high_count += counts[i];
                }
            }
            let low_share = low_count as f64 / comparisons_per_price as f64;
            let high_share = high_count as f64 / comparisons_per_price as f64;
            PriceDifference {
                id: card.id.clone(),
                label: card.label.clone(),
                currency: currency.clone(),
                low_price,
                high_price,
                comparisons_per_price,
                low_count,
                high_count,
                low_share,
                high_share,
                change_pp: 100. * (high_share - low_share),
            }
        })
        .collect()
}

pub fn analyze(spec: &Spec, responses: &[Response]) -> Result<FieldReport> {
    let id = design_id(spec)?;
    if !(1..=MAX_RESPONSES).contains(&responses.len()) {
        return Err(format!("provide 1..{MAX_RESPONSES} completed responses").into());
    }
    let rows = rows(spec, &id, responses)?;
    let totals = counts(spec, &rows);
    let price_effects = price_differences(spec, &totals, responses.len());
    let observed_tasks = spec
        .tasks
        .iter()
        .zip(totals)
        .map(|(task, counts)| ObservedTask {
            task_id: task.id.clone(),
            options: task
                .options
                .iter()
                .zip(counts)
                .map(|(o, count)| ObservedOption {
                    id: o.id.clone(),
                    label: o.label.clone(),
                    description: o.description.clone(),
                    features: o.features.clone(),
                    count,
                    share: count as f64 / responses.len() as f64,
                })
                .collect(),
        })
        .collect();
    let mut limitations = vec![
        "Counts describe submitted questionnaire choices. Recruitment, participant identity and actual purchases require independent evidence.".into(),
    ];
    let rank = contrast_rank(spec);
    if rank < spec.features.len() {
        limitations.push(format!("The design identifies {rank} independent feature contrasts across {} columns. Vary these attributes independently before fitting.",spec.features.len()));
    }
    let (status, validation) = if responses.len() < MIN_PARTICIPANTS {
        limitations.push("Held-out evaluation requires at least ten distinct participant IDs. Precision and population coverage depend on sample size and recruitment.".into());
        ("insufficient_participants", None)
    } else if rank < spec.features.len() {
        ("confounded_features", None)
    } else {
        ("evaluated", Some(evaluate(spec, rows, &mut limitations)?))
    };
    Ok(FieldReport {
        schema_version: 1,
        engine_version: env!("CARGO_PKG_VERSION"),
        design_id: id,
        title: spec.title.clone(),
        audience: spec.audience.clone(),
        question: spec.question.clone(),
        features: spec.features.clone(),
        participant_count: responses.len(),
        choice_count: responses.len() * spec.tasks.len(),
        status,
        observed_tasks,
        price_effects,
        validation,
        limitations,
    })
}
