use counterfactual::{
    Rng,
    field::{OptionCard, Response, Spec, Task, analyze, design_id},
};
use serde_json::json;

fn offer(id: &str, label: &str, features: &[f64]) -> OptionCard {
    OptionCard {
        id: id.into(),
        label: label.into(),
        description: String::new(),
        features: features.to_vec(),
    }
}

fn design() -> Spec {
    let task = |id: &str, price: f64| Task {
        id: id.into(),
        options: vec![
            offer("folding", "Folding helmet", &[1., price]),
            offer("regular", "Conventional helmet", &[0., 40.]),
            offer("none", "Keep my current helmet", &[0., 0.]),
        ],
    };
    Spec {
        schema_version: 1,
        title: "Commuter helmets".into(),
        audience: "Bike commuters".into(),
        question: "Which would you pick?".into(),
        features: vec!["folds".into(), "price".into()],
        tasks: vec![task("low", 50.), task("high", 90.)],
    }
}

fn responses(spec: &Spec, n: usize) -> Vec<Response> {
    let id = design_id(spec).unwrap();
    (0..n)
        .map(|i| Response {
            schema_version: 1,
            design_id: id.clone(),
            participant_id: format!("r{i:03}"),
            choices: spec
                .tasks
                .iter()
                .enumerate()
                .map(|(t, task)| (task.id.clone(), task.options[(i + t) % 3].id.clone()))
                .collect(),
        })
        .collect()
}

#[test]
fn frozen_instrument_and_small_sample_are_auditable() {
    let s = design();
    let canonical = design_id(&s).unwrap();
    let back = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(canonical, design_id(&back).unwrap());
    let mut normalized = s.clone();
    normalized.tasks[0].options[1].features[0] = -0.0;
    assert_eq!(canonical, design_id(&normalized).unwrap());
    let mut changed = s.clone();
    changed.tasks[0].options[0].label.push('!');
    assert_ne!(canonical, design_id(&changed).unwrap());
    let r = responses(&s, 4);
    let report = analyze(&s, &r).unwrap();
    assert_eq!(report.participant_count, 4);
    assert_eq!(report.choice_count, 8);
    assert_eq!(report.observed_tasks[0].options[0].count, 2);
    assert_eq!(report.observed_tasks[1].options[1].share, 0.5);
    assert_eq!(report.status, "insufficient_participants");
    assert!(report.validation.is_none());
    assert!(analyze(&changed, &r).is_err());
}

#[test]
fn invalid_ballots_and_designs_fail_before_tally() {
    let s = design();
    let r = responses(&s, 1);
    let mut bad = r[0].clone();
    bad.choices.remove("high");
    assert!(analyze(&s, &[bad]).is_err());
    let mut bad = r[0].clone();
    bad.choices.insert("high".into(), "unknown".into());
    assert!(analyze(&s, &[bad]).is_err());
    assert!(analyze(&s, &[r[0].clone(), r[0].clone()]).is_err());
    let duplicate_task_json = r#"{"schema_version":1,"design_id":"1","participant_id":"a","choices":{"low":"a","low":"b"}}"#;
    assert!(serde_json::from_str::<Response>(duplicate_task_json).is_err());
    let mut bad = s.clone();
    bad.tasks[0].options.pop();
    assert!(design_id(&bad).is_err());
    let mut bad = s.clone();
    bad.tasks[0].options[0].features[0] = f64::NAN;
    assert!(design_id(&bad).is_err());
    assert!(analyze(&s, &[]).is_err());
}

#[test]
fn confounding_is_visible_even_with_many_returns() {
    let mut s = design();
    for task in &mut s.tasks {
        for offer in &mut task.options {
            offer.features[1] = offer.features[0] * 80. + 20.;
        }
    }
    let report = analyze(&s, &responses(&s, 20)).unwrap();
    assert_eq!(report.status, "confounded_features");
    assert!(report.validation.is_none());
    assert_eq!(report.observed_tasks.len(), 2);
}

#[test]
fn frozen_split_tests_people_and_keeps_their_labels_out_of_fitting() {
    let s = design();
    let mut r = responses(&s, 20);
    let original = analyze(&s, &r).unwrap().validation.unwrap();
    assert_eq!(
        (
            original.train_participants,
            original.validation_participants,
            original.test_participants
        ),
        (12, 4, 4)
    );
    let mut people = (0..20).collect::<Vec<_>>();
    Rng(42).shuffle(&mut people);
    for &i in &people[16..] {
        for choice in r[i].choices.values_mut() {
            *choice = "none".into();
        }
    }
    let changed = analyze(&s, &r).unwrap().validation.unwrap();
    assert_eq!(json!(original.model), json!(changed.model));
    let mut mae = 0.;
    let mut baseline = 0.;
    for task in &changed.tasks {
        let n = task.options.len() as f64;
        let mut predicted_sum = 0.;
        for answer in &task.options {
            assert_eq!(answer.count, if answer.id == "none" { 4 } else { 0 });
            predicted_sum += answer.predicted_share;
            mae += (answer.observed_share - answer.predicted_share).abs() / n;
            baseline += (answer.observed_share - answer.historical_share).abs() / n;
        }
        assert!((1. - predicted_sum).abs() < 1e-12);
    }
    assert!((changed.conditional_logit.share_mae_pp - 100. * mae / 2.).abs() < 1e-10);
    assert!((changed.historical_share.share_mae_pp - 100. * baseline / 2.).abs() < 1e-10);
    assert!((changed.uniform.accuracy - 1. / 3.).abs() < 1e-10);
    assert!((changed.uniform.log_loss - 3f64.ln()).abs() < 1e-10);
    r.reverse();
    let reordered = analyze(&s, &r).unwrap().validation.unwrap();
    assert_eq!(json!(changed), json!(reordered));
}

#[test]
fn price_effects_require_and_use_the_exact_crossed_price_design() {
    use counterfactual::price_test::{EXAMPLE, PriceTest};
    let spec = serde_json::from_str::<PriceTest>(EXAMPLE)
        .unwrap()
        .design()
        .unwrap();
    let mut r = responses(&spec, 3);
    for row in &mut r {
        for choice in row.choices.values_mut() {
            *choice = "none".into();
        }
    }
    let report = analyze(&spec, &r).unwrap();
    assert_eq!(report.price_effects.len(), 2);
    for effect in &report.price_effects {
        assert_eq!(effect.comparisons_per_price, 6);
        assert_eq!((effect.low_count, effect.high_count), (0, 0));
        assert_eq!(effect.change_pp, 0.);
    }
    for row in &mut r {
        row.choices.insert("task_1".into(), "offer_a".into());
        row.choices.insert("task_2".into(), "offer_a".into());
        row.choices.insert("task_3".into(), "offer_b".into());
        row.choices.insert("task_4".into(), "none".into());
    }
    let effects = analyze(&spec, &r).unwrap().price_effects;
    assert_eq!(
        (
            effects[0].low_share,
            effects[0].high_share,
            effects[0].change_pp
        ),
        (1., 0., -100.)
    );
    assert_eq!(
        (
            effects[1].low_share,
            effects[1].high_share,
            effects[1].change_pp
        ),
        (0.5, 0., -50.)
    );

    let mut custom = spec.clone();
    custom.tasks[1].options[0]
        .description
        .push_str(" · Includes a warranty");
    let r = responses(&custom, 2);
    assert!(analyze(&custom, &r).unwrap().price_effects.is_empty());
    assert!(
        analyze(&design(), &responses(&design(), 2))
            .unwrap()
            .price_effects
            .is_empty()
    );
}
