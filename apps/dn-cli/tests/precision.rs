use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use dn_runtime::{rule_specs, scan_repository, ScanOptions};

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn strict_scan(path: PathBuf) -> dn_runtime::ScanReport {
    scan_repository(
        path,
        &ScanOptions {
            profile_name: "strict".into(),
            ..ScanOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn every_rule_meets_precision_on_labeled_corpus() {
    let root = repository_root().join("tests/fixtures/precision");
    let labels = include_str!("../../../tests/fixtures/precision/labels.tsv");
    let mut expected = BTreeSet::new();
    for label in labels.lines() {
        let fields: Vec<_> = label.split('\t').collect();
        assert_eq!(fields.len(), 3, "{label}");
        assert!(expected.insert((
            fields[0].to_string(),
            fields[1].parse::<u32>().unwrap(),
            fields[2].to_string()
        )));
    }

    let report = strict_scan(root);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let mut measured: BTreeMap<String, (usize, usize)> = rule_specs()
        .iter()
        .map(|rule| (rule.name.to_string(), (0, 0)))
        .collect();
    let mut actual = BTreeSet::new();
    for file in report.files {
        for finding in file.findings {
            let key = (
                file.path.clone(),
                finding.line.unwrap(),
                finding.rule.clone(),
            );
            assert!(actual.insert(key.clone()), "duplicate finding: {key:?}");
            let counts = measured.get_mut(&finding.rule).unwrap();
            if expected.contains(&key) {
                counts.0 += 1;
            } else {
                counts.1 += 1;
                eprintln!("false positive: {key:?}");
            }
        }
    }
    for missing in expected.difference(&actual) {
        eprintln!("missing labeled positive: {missing:?}");
    }
    assert!(expected.is_subset(&actual), "labeled positives were missed");
    println!("rule\ttrue positives\tfalse positives\tprecision");
    for (rule, (true_positives, false_positives)) in measured {
        assert!(true_positives > 0, "{rule} has no labeled positive");
        let total = true_positives + false_positives;
        let precision = true_positives as f64 / total as f64;
        println!(
            "{rule}\t{true_positives}\t{false_positives}\t{:.1}%",
            precision * 100.0
        );
        assert!(
            precision >= 0.9,
            "{rule} precision is {:.1}%",
            precision * 100.0
        );
        let documentation = include_str!("../../../docs/rules.md");
        let row = documentation
            .lines()
            .find(|line| line.starts_with(&format!("| `{rule}` |")))
            .unwrap();
        let fields: Vec<_> = row.split('|').collect();
        assert_eq!(fields[4].trim().parse::<usize>().unwrap(), true_positives);
        assert_eq!(fields[5].trim().parse::<usize>().unwrap(), false_positives);
        assert_eq!(fields[6].trim(), format!("{:.0}%", precision * 100.0));
    }
}

#[test]
fn own_prose_and_source_have_no_findings_outside_fixtures() {
    let report = strict_scan(repository_root());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let findings: Vec<_> = report
        .files
        .iter()
        .filter(|file| !file.path.starts_with("tests/fixtures/"))
        .flat_map(|file| {
            file.findings
                .iter()
                .map(move |finding| (&file.path, finding.line, &finding.rule))
        })
        .collect();
    assert!(
        findings.is_empty(),
        "unexpected self-scan findings: {findings:?}"
    );
}

#[test]
fn documented_rules_match_registry_names_and_severities() {
    let documentation = include_str!("../../../docs/rules.md");
    let documented: BTreeMap<_, _> = documentation
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let fields: Vec<_> = line.split('|').collect();
            (
                fields[1].trim().trim_matches('`').to_string(),
                fields[2].trim().to_string(),
            )
        })
        .collect();
    let registered: BTreeMap<_, _> = rule_specs()
        .iter()
        .map(|rule| (rule.name.to_string(), rule.severity.to_string()))
        .collect();
    assert_eq!(documented, registered);
}
