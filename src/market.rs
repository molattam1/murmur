//! Assumption-driven concept studies. Units of time are decision periods.
//! The seed controls the stress scenarios. There are no individual respondents.
use crate::{Result, Rng, model::softmax};
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Static,
    Dynamic,
    Hyperdynamic,
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Static => "static",
            Self::Dynamic => "dynamic",
            Self::Hyperdynamic => "hyperdynamic",
        })
    }
}

impl FromStr for Mode {
    type Err = &'static str;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "static" => Ok(Self::Static),
            "dynamic" => Ok(Self::Dynamic),
            "hyperdynamic" => Ok(Self::Hyperdynamic),
            _ => Err("mode must be static, dynamic, or hyperdynamic"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub title: String,
    pub audience: String,
    pub benefit: String,
    pub alternative: String,
    pub assumptions: Vec<String>,
    pub relative_value: f64,
    pub friction: f64,
}

impl Profile {
    pub fn validate(&self) -> Result<()> {
        for (label, value) in [
            ("relative value", self.relative_value),
            ("friction", self.friction),
        ] {
            if !(0.0..=1.0).contains(&value) {
                return Err(format!("{label} must be a number between 0 and 1").into());
            }
        }
        if !(1..=16).contains(&self.assumptions.len()) {
            return Err("a profile requires 1 to 16 explicit assumptions".into());
        }
        for (label, field) in [
            ("title", &self.title),
            ("audience", &self.audience),
            ("benefit", &self.benefit),
            ("alternative", &self.alternative),
        ]
        .into_iter()
        .chain(self.assumptions.iter().map(|s| ("assumption", s)))
        {
            if field.trim().is_empty() || field.len() > 4096 {
                return Err(format!("profile {label} must contain 1 to 4096 bytes of text").into());
            }
            if field
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
            {
                return Err(format!("profile {label} contains a control character").into());
            }
        }
        Ok(())
    }
}

/// UTF-8 safe preview, capped in characters. The ellipsis is part of the limit.
fn preview(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let mut prefix: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        prefix.pop();
        prefix.push('…');
    }
    prefix
}

/// Plain prose supplies the concept, while explicitly labeled lines can replace
/// the scenario defaults. No numeric estimate is inferred from the wording.
pub fn offline_profile(brief: &str) -> Profile {
    let mut title = None;
    let mut audience = "People considering the proposed offer".to_string();
    let mut benefit = None;
    let mut alternative = "Current approach".to_string();
    let mut relative_value = None;
    let mut friction = None;
    let mut description = Vec::new();
    for line in brief.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (label, text) = line.split_once(':').unwrap_or(("", line));
        let text = text.trim();
        match label.trim().to_ascii_lowercase().as_str() {
            "title" => title = Some(text.to_owned()),
            "audience" => audience = text.to_owned(),
            "benefit" => benefit = Some(text.to_owned()),
            "alternative" => alternative = text.to_owned(),
            "relative value" => relative_value = Some(text.parse().unwrap_or(f64::NAN)),
            "friction" => friction = Some(text.parse().unwrap_or(f64::NAN)),
            _ => description.push(line),
        }
    }
    let description = description.join(" ");
    let title = title.unwrap_or_else(|| {
        preview(
            if description.is_empty() {
                benefit.as_deref().unwrap_or("")
            } else {
                &description
            },
            80,
        )
    });
    let benefit = benefit.unwrap_or_else(|| {
        preview(
            if description.is_empty() {
                &title
            } else {
                &description
            },
            512,
        )
    });
    let source = |supplied: bool| {
        if supplied {
            "from the brief"
        } else {
            "from the neutral default"
        }
    };
    let assumptions = vec![
        format!("Relative value comes {}. A value of 1 means a large perceived advantage over the current approach.", source(relative_value.is_some())),
        format!("Switching friction comes {}. A value of 1 means a high barrier to trying the offer.", source(friction.is_some())),
        "The offline model takes numbers from labeled inputs and uses fixed scenario assumptions for reach and audience mix.".into(),
    ];
    Profile {
        title,
        audience,
        benefit,
        alternative,
        assumptions,
        relative_value: relative_value.unwrap_or(0.5),
        friction: friction.unwrap_or(0.5),
    }
}

#[derive(Debug, Serialize)]
pub struct Point {
    pub period: usize,
    pub share: f64,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Serialize)]
pub struct Segment {
    pub name: &'static str,
    pub weight: f64,
    pub share: f64,
    pub value_sensitivity: f64,
    pub friction_sensitivity: f64,
}

#[derive(Debug, Serialize)]
pub struct Parameters {
    pub initial_awareness: f64,
    pub reach_per_period: f64,
    pub defer_utility: f64,
    pub referral_strength: f64,
    pub competitor_response: f64,
    pub shock_persistence: f64,
    pub uniform_shock_amplitude: f64,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub profile: Profile,
    pub mode: Mode,
    pub seed: u64,
    pub paths: usize,
    pub points: Vec<Point>,
    pub segments: Vec<Segment>,
    pub parameters: Parameters,
    pub method: String,
    pub interpretation: String,
    pub next_steps: Vec<String>,
}

// Archetypes are deliberately fixed across concepts. Each tuple contains name,
// population weight, sensitivity to the offer's value and sensitivity to friction.
const COHORTS: [(&str, f64, f64, f64); 3] = [
    ("Early adopters", 0.25, 2.4, 0.8),
    ("Pragmatists", 0.50, 1.8, 1.6),
    ("Cautious buyers", 0.25, 1.2, 2.4),
];
const PERIODS: usize = 12;
const STRESS_PATHS: usize = 128;

pub fn run(profile: Profile, mode: Mode, seed: u64) -> Result<Report> {
    profile.validate()?;
    let (periods, paths, method) = match mode {
        Mode::Static => (
            1,
            1,
            "One launch-period snapshot with fixed awareness and three weighted choice segments.",
        ),
        Mode::Dynamic => (
            PERIODS,
            1,
            "Awareness grows each period as the launch reaches a fixed fraction of the remaining audience.",
        ),
        Mode::Hyperdynamic => (
            PERIODS,
            STRESS_PATHS,
            "Awareness grows through launch reach and referrals. The incumbent responds to the previous period’s share. Persistent preference shocks vary across seeded paths.",
        ),
    };
    let stress = mode == Mode::Hyperdynamic;
    let parameters = Parameters {
        initial_awareness: 0.25,
        reach_per_period: if mode == Mode::Static { 0.0 } else { 0.13 },
        defer_utility: -0.25,
        referral_strength: if stress { 0.22 } else { 0.0 },
        competitor_response: if stress { 1.4 } else { 0.0 },
        shock_persistence: if stress { 0.65 } else { 0.0 },
        uniform_shock_amplitude: if stress { 0.65 } else { 0.0 },
    };
    // Conditional choice among the offer, incumbent and deferral. Only people
    // aware of the offer can choose it. This measures period choice, not a
    // cumulative count of unique adopters.
    let baseline = COHORTS
        .iter()
        .map(|(_, _, value, friction)| {
            let offer = value * profile.relative_value - friction * profile.friction;
            softmax(&[offer, 0., parameters.defer_utility])
        })
        .collect::<Result<Vec<_>>>()?;
    let mut rng = Rng(seed);
    let mut observations: Vec<_> = (0..periods).map(|_| Vec::with_capacity(paths)).collect();
    let mut terminal_shares = [0.0; COHORTS.len()];
    for _ in 0..paths {
        let mut awareness = parameters.initial_awareness;
        let mut previous_share = 0.0;
        let mut shock = 0.0;
        for (period, samples) in observations.iter_mut().enumerate() {
            if period > 0 {
                let reach =
                    parameters.reach_per_period + parameters.referral_strength * previous_share;
                awareness += (1.0 - awareness) * reach;
            }
            if stress {
                shock = parameters.shock_persistence * shock
                    + parameters.uniform_shock_amplitude * (2.0 * rng.uniform() - 1.0);
            }
            // Additive logit changes multiply baseline choice odds. The two
            // factors are shared across cohorts, so calculate them once.
            let offer_multiplier = shock.exp();
            let incumbent_multiplier = (parameters.competitor_response * previous_share).exp();
            let mut aggregate = 0.;
            for (i, (_, weight, _, _)) in COHORTS.iter().enumerate() {
                let offer = baseline[i][0] * offer_multiplier;
                let incumbent = baseline[i][1] * incumbent_multiplier;
                let share = awareness * offer / (offer + incumbent + baseline[i][2]);
                aggregate += weight * share;
                if period + 1 == periods {
                    terminal_shares[i] += share / paths as f64;
                }
            }
            samples.push(aggregate);
            previous_share = aggregate;
        }
    }
    let points = observations
        .into_iter()
        .enumerate()
        .map(|(idx, mut samples)| {
            let share = samples.iter().sum::<f64>() / paths as f64;
            samples.sort_unstable_by(f64::total_cmp);
            // Nearest-rank empirical deciles, including the one-path case.
            Point {
                period: idx + 1,
                share,
                low: samples[paths.div_ceil(10) - 1],
                high: samples[(9 * paths).div_ceil(10) - 1],
            }
        })
        .collect();
    let segments = COHORTS
        .iter()
        .zip(terminal_shares)
        .map(|(&(name, weight, value, friction), share)| Segment {
            name,
            weight,
            share,
            value_sensitivity: value,
            friction_sensitivity: friction,
        })
        .collect();

    let spread = if stress {
        "The band spans the 10th to 90th percentiles across simulated paths."
    } else {
        "The fixed assumptions give one exact trajectory."
    };
    let interpretation = format!(
        "Each share is the modeled fraction of the assumed audience choosing the offer in that period. {spread} All weights and dynamics are scenario assumptions. Estimating actual demand requires observations from prospective customers."
    );
    let mut next_steps = vec![
        format!(
            "Recruit members of the proposed audience ({}) and ask how they last solved this problem.",
            profile.audience
        ),
        format!(
            "Offer a choice between the concept, {} and deferring. Record choices and the reason each person gives.",
            profile.alternative
        ),
    ];
    if profile.friction >= profile.relative_value {
        next_steps.push("Try a low-commitment trial. Measure how many people start and finish onboarding to test the switching-friction assumption.".into());
    } else {
        next_steps.push("Show the proposed benefit in a prototype and ask participants to make a concrete commitment. Record how many people saw the offer and how many took it.".into());
    }

    Ok(Report {
        schema_version: 1,
        profile,
        mode,
        seed,
        paths,
        points,
        segments,
        parameters,
        method: method.into(),
        interpretation,
        next_steps,
    })
}
