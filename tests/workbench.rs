use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
};
use tempfile::tempdir;

fn murmur() -> Command {
    Command::new(env!("CARGO_BIN_EXE_murmur"))
}

fn output_json(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn exported_report_replays_without_inputs_or_credentials() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("reports/test.json");
    let mut child = murmur()
        .args([
            "study",
            "-",
            "--mode",
            "hyperdynamic",
            "--seed",
            "82",
            "--value",
            "0.62",
            "--out",
        ])
        .arg(&path)
        .arg("--json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(
        child.stdin.take().unwrap(),
        "Coffee on a train\nRelative value: 0.8"
    )
    .unwrap();
    let study = output_json(child.wait_with_output().unwrap());
    assert_eq!(
        study,
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()
    );
    assert_eq!(study["source"]["initial_value"], 0.8);
    assert_eq!(study["profile"]["relative_value"], 0.62);
    assert_eq!(study["source"]["overrides"]["value"], 0.62);
    let replay = output_json(
        murmur()
            .arg("replay")
            .arg(&path)
            .arg("--json")
            .output()
            .unwrap(),
    );
    assert_eq!(replay, study);

    let changed = output_json(
        murmur()
            .arg("replay")
            .arg(&path)
            .args(["--mode", "static", "--friction", "0", "--json"])
            .output()
            .unwrap(),
    );
    assert_eq!(changed["points"].as_array().unwrap().len(), 1);
    assert_eq!(
        changed["source"]["overrides"],
        json!({"value":0.62,"friction":0.0})
    );
    assert_eq!(changed["profile"]["friction"], 0.0);
}

#[test]
fn invalid_input_never_replaces_an_existing_output() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("report.json");
    fs::write(&file, "preserve me").unwrap();
    for args in [
        vec!["study", "--out"],
        vec!["study", "Bike", "--value", "2", "--out"],
        vec!["study", "Bike", "--mode", "invalid", "--out"],
    ] {
        assert!(
            !murmur()
                .args(args)
                .arg(&file)
                .output()
                .unwrap()
                .status
                .success()
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "preserve me");
    }
}
