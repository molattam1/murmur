use counterfactual::market::{Mode, offline_profile, run};

#[test]
fn labeled_brief_overrides_defaults_and_preserves_unicode() {
    let profile = offline_profile(
        "Title: Café pour deux\nAudience: Commuters\nBenefit: A fresh cup on arrival\n\
         Alternative: Station kiosk\nRelative value: 0.8\nFriction: 0.25",
    );
    profile.validate().unwrap();
    assert_eq!(profile.title, "Café pour deux");
    assert_eq!(profile.audience, "Commuters");
    assert_eq!(profile.benefit, "A fresh cup on arrival");
    assert_eq!(profile.alternative, "Station kiosk");
    assert_eq!((profile.relative_value, profile.friction), (0.8, 0.25));

    let default = offline_profile(&"茶".repeat(800));
    default.validate().unwrap();
    assert_eq!(default.title.chars().count(), 80);
    assert_eq!(default.benefit.chars().count(), 512);
    assert_eq!((default.relative_value, default.friction), (0.5, 0.5));
}

#[test]
fn rejects_invalid_study_assumptions() {
    for brief in [
        "",
        "A concept\nFriction: -0.01",
        "A concept\nRelative value: 1.01",
        "A concept\nRelative value: high",
        "A concept\nFriction: NaN",
        "A concept\nAudience: ",
        "A concept\u{1b}",
    ] {
        assert!(run(offline_profile(brief), Mode::Static, 1).is_err());
    }
    let mut profile = offline_profile("A concept");
    profile.assumptions.clear();
    assert!(profile.validate().is_err());
}

#[test]
fn static_reproduces_weighted_three_way_choice() {
    let report = run(offline_profile("A concept"), Mode::Static, 42).unwrap();
    let defer = (-0.25_f64).exp();
    let expected = [(0.25, 0.8_f64), (0.5, 0.1_f64), (0.25, -0.6_f64)]
        .iter()
        .map(|(w, u)| w * 0.25 * u.exp() / (u.exp() + 1.0 + defer))
        .sum::<f64>();
    assert!((report.points[0].share - expected).abs() < 1e-12);
    assert_eq!(report.points.len(), 1);
    assert_eq!(report.paths, 1);
}

#[test]
fn dynamic_reach_compounds_on_remaining_audience() {
    let profile = offline_profile("A concept");
    let launch = run(profile.clone(), Mode::Static, 1).unwrap().points[0].share;
    let report = run(profile, Mode::Dynamic, 1).unwrap();
    assert_eq!(report.points.len(), 12);
    assert_eq!(report.paths, 1);
    for (i, point) in report.points.iter().enumerate() {
        let awareness = 1. - (1. - 0.25) * (1. - 0.13_f64).powi(i as i32);
        assert!((point.share - launch * awareness / 0.25).abs() < 1e-12);
        assert_eq!(point.share, point.low);
        assert_eq!(point.share, point.high);
    }
}

#[test]
fn stress_paths_replay_and_expose_spread() {
    let profile = offline_profile("A concept");
    let first = run(profile.clone(), Mode::Hyperdynamic, 12).unwrap();
    let second = run(profile.clone(), Mode::Hyperdynamic, 12).unwrap();
    let changed = run(profile, Mode::Hyperdynamic, 13).unwrap();
    assert_eq!(first.paths, 128);
    assert_eq!(first.points.len(), 12);
    assert_eq!(
        serde_json::to_value(&first).unwrap(),
        serde_json::to_value(&second).unwrap()
    );
    assert_ne!(first.points[4].share, changed.points[4].share);
    assert!(first.points.iter().all(|p| p.low < p.high));
    for mode in [Mode::Static, Mode::Dynamic] {
        let first = run(offline_profile("A"), mode, 12).unwrap();
        let second = run(offline_profile("A"), mode, 13).unwrap();
        assert_eq!(first.points[0].share, second.points[0].share);
    }
}

#[test]
fn stronger_value_and_lower_friction_improve_initial_choice_in_all_modes() {
    for mode in [Mode::Static, Mode::Dynamic, Mode::Hyperdynamic] {
        let baseline = run(offline_profile("A concept"), mode, 42).unwrap();
        for stronger in ["Relative value: 0.75", "Friction: 0.25"] {
            let scenario = offline_profile(&format!("A concept\n{stronger}"));
            let changed = run(scenario, mode, 42).unwrap();
            assert!(changed.points[0].share > baseline.points[0].share);
        }
    }
}

#[test]
fn bounds_and_aggregation_hold_at_parameter_extremes() {
    for mode in [Mode::Static, Mode::Dynamic, Mode::Hyperdynamic] {
        for value in [0., 1.] {
            for friction in [0., 1.] {
                let mut profile = offline_profile("A concept");
                profile.relative_value = value;
                profile.friction = friction;
                let report = run(profile, mode, u64::MAX).unwrap();
                let weighted: f64 = report.segments.iter().map(|s| s.weight * s.share).sum();
                assert!((weighted - report.points.last().unwrap().share).abs() < 1e-12);
                for (i, point) in report.points.iter().enumerate() {
                    assert_eq!(point.period, i + 1);
                    assert!((0.0..=1.0).contains(&point.share));
                    assert!((0.0..=point.high).contains(&point.low));
                    assert!(point.high <= 1.0);
                }
            }
        }
    }
}
