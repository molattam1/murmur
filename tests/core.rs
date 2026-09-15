use counterfactual::{
    Rng,
    data::{Alternative, Case, Dataset, split},
    evaluate::{Shares, predict, score},
    model::{ChoiceModel, LinearChoice, fit, objective, softmax},
    simulate::{self, Study},
};
use std::collections::BTreeSet;

fn binary_cases(n: usize) -> Vec<Case> {
    let mut rng = Rng(1024);
    (0..n)
        .map(|i| {
            let x = rng.uniform() * 4. - 2.;
            let p = 1. / (1. + (-1.7 * x).exp());
            Case {
                id: i.to_string(),
                group: (i / 2).to_string(),
                alternatives: vec![
                    Alternative {
                        id: "a".into(),
                        features: vec![x],
                    },
                    Alternative {
                        id: "b".into(),
                        features: vec![0.],
                    },
                ],
                chosen: if rng.uniform() < p { 0 } else { 1 },
                weight: 1.,
                context: "".into(),
            }
        })
        .collect()
}

#[test]
fn softmax_stays_stable_at_extreme_utilities() {
    let p = softmax(&[1000., 1001., -1000.]).unwrap();
    assert!((p.iter().sum::<f64>() - 1.).abs() < 1e-12);
    assert!((p[1] - 0.7310585786).abs() < 1e-9);
    assert!(softmax(&[f64::NAN]).is_err());
}

#[test]
fn analytic_gradient_matches_finite_difference() {
    let cases = binary_cases(100);
    let model = LinearChoice {
        coefficients: vec![0.6],
        scales: vec![1.2],
        temperature: 1.,
    };
    let (_, gradient) = objective(&cases, &model, 0.01).unwrap();
    let mut plus = model.clone();
    plus.coefficients[0] += 1e-6;
    let mut minus = model.clone();
    minus.coefficients[0] -= 1e-6;
    let finite = (objective(&cases, &plus, 0.01).unwrap().0
        - objective(&cases, &minus, 0.01).unwrap().0)
        / 2e-6;
    assert!((finite - gradient[0]).abs() < 1e-7);
}

#[test]
fn fit_recovers_a_known_effect_and_beats_frequency_baseline() {
    let cases = binary_cases(2000);
    let (train, _, test) = split(&cases, 42).unwrap();
    let fitted = fit(&train, 1, 0.001).unwrap();
    let coefficient = fitted.model.coefficients[0] / fitted.model.scales[0];
    assert!((coefficient - 1.7).abs() < 0.35, "{coefficient}");
    assert!(fitted.converged);
    let model = score(&test, &predict(&fitted.model, &test).unwrap()).unwrap();
    let baseline = score(&test, &predict(&Shares::train(&train), &test).unwrap()).unwrap();
    assert!(model.log_loss < baseline.log_loss - 0.15);
}

#[test]
fn split_keeps_repeated_people_together() {
    let cases = binary_cases(100);
    let (a, b, c) = split(&cases, 10).unwrap();
    let groups = |v: &Vec<Case>| v.iter().map(|c| c.group.clone()).collect::<BTreeSet<_>>();
    assert!(groups(&a).is_disjoint(&groups(&b)));
    assert!(groups(&a).is_disjoint(&groups(&c)));
    assert!(groups(&b).is_disjoint(&groups(&c)));
    assert_eq!(a.len() + b.len() + c.len(), 100);
    let (again, _, _) = split(&cases, 10).unwrap();
    assert_eq!(
        a.iter().map(|c| &c.id).collect::<Vec<_>>(),
        again.iter().map(|c| &c.id).collect::<Vec<_>>()
    );
}

#[test]
fn probability_metrics_are_properly_weighted() {
    let mut cases = binary_cases(2);
    cases[0].chosen = 0;
    cases[1].chosen = 1;
    cases[0].weight = 3.;
    let m = score(&cases, &[vec![0.8, 0.2], vec![0.8, 0.2]]).unwrap();
    assert_eq!(m.accuracy, 0.75);
    assert!((m.log_loss - (-(3. * 0.8f64.ln() + 0.2f64.ln()) / 4.)).abs() < 1e-12);
    assert!((m.brier - 0.38).abs() < 1e-12);
    assert!(score(&cases, &[vec![0.9, 0.9], vec![0.5, 0.5]]).is_err());
}

#[test]
fn invalid_datasets_and_models_fail_closed() {
    let mut data = Dataset {
        name: "t".into(),
        provenance: "test".into(),
        feature_names: vec!["x".into()],
        cases: binary_cases(20),
    };
    data.validate().unwrap();
    data.cases[0].chosen = 7;
    assert!(data.validate().is_err());
    data.cases[0].chosen = 0;
    data.cases[1].id = data.cases[0].id.clone();
    assert!(data.validate().is_err());
    let bad = LinearChoice {
        coefficients: vec![1.],
        scales: vec![0.],
        temperature: 1.,
    };
    assert!(bad.probabilities(&data.cases[0].alternatives).is_err());
}

#[test]
fn option_order_does_not_change_mathematical_predictions() {
    let model = LinearChoice {
        coefficients: vec![1.],
        scales: vec![1.],
        temperature: 1.,
    };
    let mut case = binary_cases(1).remove(0);
    let p = model.probabilities(&case.alternatives).unwrap();
    case.alternatives.reverse();
    let q = model.probabilities(&case.alternatives).unwrap();
    assert!((p[0] - q[1]).abs() < 1e-12);
}

#[test]
fn discount_increases_own_share_and_simulation_replays() {
    let study: Study = serde_json::from_str(include_str!("../examples/retail.json")).unwrap();
    let a = simulate::run(study.clone(), 100_000, 42).unwrap();
    let b = simulate::run(study, 100_000, 42).unwrap();
    assert!(a.scenarios[1].expected_shares[0] > a.scenarios[0].expected_shares[0]);
    assert_eq!(a.scenarios[0].sampled_shares, b.scenarios[0].sampled_shares);
    for s in &a.scenarios {
        for (observed, exact) in s.sampled_shares.iter().zip(&s.expected_shares) {
            assert!((observed - exact).abs() < 0.01);
        }
    }
}

#[test]
fn llm_parser_rejects_invalid_and_missing_probabilities() {
    let c = binary_cases(1).remove(0);
    assert_eq!(
        counterfactual::llm::parse_probabilities(r#"{"a":0.7,"b":0.3}"#, &c).unwrap(),
        vec![0.7, 0.3]
    );
    for raw in [
        r#"{"a":0.7}"#,
        "I think a",
        r#"{"a":0.7,"b":0.7}"#,
        r#"{"a":-0.1,"b":1.1}"#,
    ] {
        assert!(counterfactual::llm::parse_probabilities(raw, &c).is_err());
    }
}

#[test]
fn prompts_do_not_expose_observed_labels_or_row_ids() {
    let mut c = binary_cases(1).remove(0);
    c.id = "SECRET_ROW_ID".into();
    c.group = "SECRET_GROUP".into();
    let data = Dataset {
        name: "x".into(),
        provenance: "x".into(),
        feature_names: vec!["cost".into()],
        cases: vec![c.clone()],
    };
    let a = counterfactual::llm::prompt(&data, &c, true, false);
    c.chosen = 1 - c.chosen;
    let b = counterfactual::llm::prompt(&data, &c, true, false);
    assert_eq!(a, b);
    assert!(!a.contains("SECRET"));
}

#[test]
fn cli_error_has_nonzero_exit() {
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_counterfactual"))
        .args(["simulate", "missing.json", "out.json"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Error:"));
}

#[test]
fn relative_scores_normalize_without_claiming_calibration() {
    let c = binary_cases(1).remove(0);
    assert_eq!(
        counterfactual::llm::parse_scores(r#"{"a":30,"b":10}"#, &c).unwrap(),
        vec![0.75, 0.25]
    );
    assert!(counterfactual::llm::parse_scores(r#"{"a":0,"b":0}"#, &c).is_err());
    assert!(counterfactual::llm::parse_scores(r#"{"a":101,"b":10}"#, &c).is_err());
    assert!(counterfactual::llm::parse_scores(r#"{"a":-1,"b":10}"#, &c).is_err());
}

#[test]
fn local_http_study_suppresses_invalid_aggregate() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!(
        "http://127.0.0.1:{}/v1/chat/completions",
        listener.local_addr().unwrap().port()
    );
    let server = std::thread::spawn(move || {
        for i in 0..6 {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            let mut headers = vec![];
            while !headers.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                headers.push(byte[0]);
            }
            let headers = String::from_utf8(headers).unwrap();
            let length = headers
                .lines()
                .find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|s| s.parse::<usize>().ok())
                })
                .unwrap();
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let request: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(request["temperature"], 0);
            let content = if i == 5 {
                r#"{"standard":0,"express":0,"premium":0,"buy_nothing":0}"#
            } else {
                r#"{"standard":30,"express":20,"premium":10,"buy_nothing":40}"#
            };
            let response =
                serde_json::json!({"choices":[{"message":{"content":content}}]}).to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
        }
    });
    let study: Study = serde_json::from_str(include_str!("../examples/retail.json")).unwrap();
    let result = counterfactual::llm::study(study, &endpoint, "test-model", 42).unwrap();
    server.join().unwrap();
    assert!(result["scenarios"][0]["weighted_probabilities"].is_array());
    assert!(result["scenarios"][1]["weighted_probabilities"].is_null());
    assert!(result["scenarios"][1]["records"][2]["error"].is_string());
}

#[test]
fn model_adapter_rejects_remote_endpoints() {
    let study: Study = serde_json::from_str(include_str!("../examples/retail.json")).unwrap();
    let result = counterfactual::llm::study(
        study,
        "https://example.com/v1/chat/completions",
        "unused",
        42,
    );
    assert!(result.unwrap_err().to_string().contains("127.0.0.1"));
}
