use std::process::Command;

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tennis-sim"))
}

#[test]
fn invalid_cli_values_fail_with_a_useful_error() {
    for args in [
        ["--trials", "0"],
        ["--trials", "-1"],
        ["--threads", "0"],
        ["--scenario", "missing"],
        ["--mode", "missing"],
    ] {
        let output = command().args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
    }
}

#[test]
fn compare_csv_reports_both_brackets_and_matching_counts() {
    let output = command()
        .args([
            "--trials",
            "257",
            "--mode",
            "compare",
            "--threads",
            "2",
            "--format",
            "csv",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 33); // header + 2 policies * 2 modes * 8 players
    assert!(lines[0].ends_with("elapsed_seconds"));
    for policy_rows in lines[1..].chunks(16) {
        let counts = |rows: &[&str]| -> Vec<u64> {
            rows.iter()
                .map(|line| {
                    let columns: Vec<_> = line.split(',').collect();
                    assert_eq!(columns.len(), 13);
                    columns[9].parse().unwrap()
                })
                .collect()
        };
        let sequential = counts(&policy_rows[..8]);
        let parallel = counts(&policy_rows[8..]);
        assert_eq!(sequential, parallel);
        assert_eq!(sequential.iter().sum::<u64>(), 257);
    }
}

#[test]
fn table_output_confirms_reproducibility() {
    let output = command()
        .args(["--trials", "10", "--threads", "2", "--bracket", "random"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Counts match exactly."));
    assert!(text.contains("Total: 10 champions"));
    assert!(!text.contains("seeded bracket"));
}

#[test]
fn imported_tournament_defaults_to_historical_and_supports_all_policies() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/tournaments/2026/wimbledon.json"
    );
    let output = command()
        .args(["--tournament", file, "--trials", "257", "--threads", "2"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("historical bracket"));
    assert!(text.contains("Actual champion: Jannik Sinner"));
    assert!(text.contains("Arthur Fery"));
    assert!(!text.contains("seeded bracket"));
    let output = command()
        .args([
            "--tournament",
            file,
            "--trials",
            "257",
            "--threads",
            "2",
            "--bracket",
            "all",
            "--format",
            "csv",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let mut reader = csv::Reader::from_reader(output.stdout.as_slice());
    let records: Vec<_> = reader.records().map(Result::unwrap).collect();
    assert_eq!(records.len(), 48);
    for group in records.chunks(16) {
        let wins = |rows: &[csv::StringRecord]| -> Vec<u64> {
            rows.iter().map(|row| row[9].parse().unwrap()).collect()
        };
        assert_eq!(wins(&group[..8]), wins(&group[8..]));
        assert_eq!(wins(&group[..8]).iter().sum::<u64>(), 257);
    }
}

#[test]
fn conflicting_or_missing_tournament_inputs_are_rejected() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/tournaments/2026/wimbledon.json"
    );
    for args in [
        vec!["--tournament", file, "--scenario", "equal"],
        vec!["--bracket", "historical"],
        vec!["--bracket", "all"],
        vec!["--tournament", "missing-file.json"],
    ] {
        let output = command().args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn imported_names_are_escaped_in_csv() {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("../data/tournaments/2026/wimbledon.json")).unwrap();
    value["name"] = serde_json::json!("Event, with a comma");
    value["players"][0]["name"] = serde_json::json!("Player, \"Ace\"");
    let file = std::env::temp_dir().join(format!("tennis-sim-csv-{}.json", std::process::id()));
    std::fs::write(&file, value.to_string()).unwrap();
    let output = command()
        .args([
            "--tournament",
            file.to_str().unwrap(),
            "--trials",
            "10",
            "--mode",
            "sequential",
            "--format",
            "csv",
        ])
        .output()
        .unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(output.status.success());
    let row = csv::Reader::from_reader(output.stdout.as_slice())
        .records()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(&row[0], "Event, with a comma");
    assert_eq!(&row[7], "Player, \"Ace\"");
}
