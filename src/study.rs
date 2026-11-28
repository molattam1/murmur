//! Shared orchestration for the CLI and studio. The exported profile is the replay input.
use crate::{
    Result,
    intake::{self, Attachment},
    market::{self, Mode, Profile, Report},
};
use serde::{Deserialize, Serialize};

pub const EXAMPLE: &str = include_str!("../examples/pocket-press.md");

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Overrides {
    pub value: Option<f64>,
    pub friction: Option<f64>,
}

impl Overrides {
    fn validate(&self) -> Result<()> {
        for n in [self.value, self.friction].into_iter().flatten() {
            if !(0.0..=1.0).contains(&n) {
                return Err("value and friction must be between 0 and 1".into());
            }
        }
        Ok(())
    }

    fn apply(&self, profile: &mut Profile) {
        if let Some(v) = self.value {
            profile.relative_value = v;
        }
        if let Some(v) = self.friction {
            profile.friction = v;
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    #[serde(default)]
    pub brief: String,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    pub mode: Mode,
    pub seed: u64,
    #[serde(default)]
    pub ai: bool,
    pub value: Option<f64>,
    pub friction: Option<f64>,
}

#[derive(Serialize, Deserialize)]
pub struct Source {
    pub model: Option<String>,
    pub attachments: Vec<String>,
    pub initial_value: f64,
    pub initial_friction: f64,
    pub overrides: Overrides,
}

impl Source {
    fn validate_for(&self, profile: &Profile) -> Result<()> {
        if self.model.as_ref().is_some_and(|model| {
            model.trim().is_empty() || model.len() > 256 || model.chars().any(char::is_control)
        }) {
            return Err("invalid model name in saved report".into());
        }
        if self.attachments.len() > intake::MAX_ATTACHMENTS
            || self.attachments.iter().any(|name| {
                name.is_empty()
                    || name.len() > 255
                    || name.contains(['/', '\\'])
                    || name.chars().any(char::is_control)
            })
        {
            return Err("invalid attachment metadata in saved report".into());
        }
        if [self.initial_value, self.initial_friction]
            .iter()
            .any(|n| !(0.0..=1.0).contains(n))
        {
            return Err("saved initial assumptions must be between 0 and 1".into());
        }
        self.overrides.validate()?;
        if self.overrides.value.unwrap_or(self.initial_value) != profile.relative_value
            || self.overrides.friction.unwrap_or(self.initial_friction) != profile.friction
        {
            return Err("saved profile disagrees with its recorded assumptions. Use --value or --friction on the original report to change them.".into());
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct StudyReport {
    #[serde(flatten)]
    pub report: Report,
    pub engine_version: &'static str,
    pub source: Source,
}

pub fn execute(request: Request) -> Result<StudyReport> {
    let overrides = Overrides {
        value: request.value,
        friction: request.friction,
    };
    overrides.validate()?;
    let mut profile = intake::prepare(&request.brief, &request.attachments, request.ai)?;
    let source = Source {
        model: if request.ai {
            intake::provider_model()
        } else {
            None
        },
        attachments: request
            .attachments
            .into_iter()
            .map(|file| file.name)
            .collect(),
        initial_value: profile.relative_value,
        initial_friction: profile.friction,
        overrides,
    };
    overrides.apply(&mut profile);
    Ok(StudyReport {
        report: market::run(profile, request.mode, request.seed)?,
        engine_version: env!("CARGO_PKG_VERSION"),
        source,
    })
}

pub fn example() -> Result<StudyReport> {
    execute(Request {
        brief: EXAMPLE.into(),
        attachments: vec![],
        mode: Mode::Hyperdynamic,
        seed: 42,
        ai: false,
        value: None,
        friction: None,
    })
}

/// Ignore derived values on input and recompute them from the effective profile.
#[derive(Deserialize)]
pub struct SavedStudy {
    schema_version: u32,
    mode: Mode,
    seed: u64,
    profile: Profile,
    source: Source,
}

impl SavedStudy {
    pub fn replay(
        mut self,
        mode: Option<Mode>,
        seed: Option<u64>,
        overrides: Overrides,
    ) -> Result<StudyReport> {
        if self.schema_version != 1 {
            return Err("unsupported study report schema".into());
        }
        self.source.validate_for(&self.profile)?;
        overrides.validate()?;
        overrides.apply(&mut self.profile);
        self.source.overrides.value = overrides.value.or(self.source.overrides.value);
        self.source.overrides.friction = overrides.friction.or(self.source.overrides.friction);
        let report = market::run(
            self.profile,
            mode.unwrap_or(self.mode),
            seed.unwrap_or(self.seed),
        )?;
        Ok(StudyReport {
            report,
            engine_version: env!("CARGO_PKG_VERSION"),
            source: self.source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn replay_checks_original_assumptions_before_applying_new_ones() {
        let record = serde_json::to_value(example().unwrap()).unwrap();
        for (field, bad) in [
            ("/source/initial_value", json!(2.0)),
            ("/source/overrides/value", json!(0.5)),
            ("/source/overrides/friction", json!(-0.1)),
            ("/source/model", json!("model\u{1b}")),
            ("/source/attachments", json!(["folder/file.txt"])),
        ] {
            let mut changed = record.clone();
            *changed.pointer_mut(field).unwrap() = bad;
            let saved: SavedStudy = serde_json::from_value(changed).unwrap();
            assert!(
                saved
                    .replay(
                        None,
                        None,
                        Overrides {
                            value: Some(0.5),
                            friction: None
                        }
                    )
                    .is_err()
            );
        }
    }

    #[test]
    fn replay_identifies_the_running_engine_on_earlier_reports() {
        let mut record = serde_json::to_value(example().unwrap()).unwrap();
        assert_eq!(record["engine_version"], env!("CARGO_PKG_VERSION"));
        record.as_object_mut().unwrap().remove("engine_version");
        let saved: SavedStudy = serde_json::from_value(record.clone()).unwrap();
        let replay = saved.replay(None, None, Overrides::default()).unwrap();
        record["engine_version"] = Value::from(env!("CARGO_PKG_VERSION"));
        assert_eq!(serde_json::to_value(replay).unwrap(), record);
    }
}
