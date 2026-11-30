use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

struct TestRoot(PathBuf);

impl TestRoot {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "dn-characterization-{}-{stamp}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn write(&self, name: &str, contents: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn scan(&self, arguments: &[&str]) -> Output {
        scan(&self.0, arguments)
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn scan(path: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .arg("scan")
        .arg(path)
        .args(arguments)
        .output()
        .unwrap()
}

fn json_report(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn noise_root() -> TestRoot {
    let root = TestRoot::new();
    root.write(
        "noise.py",
        include_str!("../../../tests/fixtures/characterization/noise.py"),
    );
    root
}

fn normalize_duration(summary: &str) -> String {
    let (prefix, _) = summary.rsplit_once(" in ").unwrap();
    format!("{prefix} in <DURATION>ms")
}

fn normalize_json(output: &Output) -> Value {
    let mut report = json_report(output);
    report["root"] = json!("<ROOT>");
    report["metadata"]["root"] = json!("<ROOT>");
    report["duration_ms"] = json!(0);
    report["metadata"]["duration_ms"] = json!(0);
    report["summary"] = json!(normalize_duration(report["summary"].as_str().unwrap()));
    report
}

fn normalize_text(output: &Output, root: &Path) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let root = root.canonicalize().unwrap();
    let text = String::from_utf8(output.stdout.clone())
        .unwrap()
        .replace(root.to_str().unwrap(), "<ROOT>");
    text.lines()
        .map(|line| {
            if line.starts_with("summary=") {
                normalize_duration(line)
            } else if line.starts_with("- Duration: ") {
                "- Duration: <DURATION>ms".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn output_goldens_capture_current_rules_and_formatting() {
    let root = noise_root();
    let json = normalize_json(&root.scan(&["--profile", "strict", "--json"]));
    let repeated = normalize_json(&root.scan(&["--profile", "strict", "--json"]));
    assert_eq!(json, repeated);
    let expected: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/characterization/golden/scan.json"
    ))
    .unwrap();
    assert_eq!(json, expected);

    let text = normalize_text(&root.scan(&["--profile", "strict"]), &root.0);
    assert_eq!(
        text,
        include_str!("../../../tests/fixtures/characterization/golden/scan.txt")
    );

    let markdown = normalize_text(&root.scan(&["--profile", "strict", "--markdown"]), &root.0);
    assert_eq!(
        markdown,
        include_str!("../../../tests/fixtures/characterization/golden/scan.md")
    );
}

#[test]
fn scans_do_not_create_or_modify_persistent_cache() {
    let root = noise_root();
    let first = normalize_json(&root.scan(&["--profile", "strict", "--json"]));
    assert!(!root.0.join(".dn-cache").exists());
    root.write(".dn-cache", "user-owned cache data\n");
    let second = normalize_json(&root.scan(&["--profile", "strict", "--json"]));
    assert_eq!(first, second);
    assert_eq!(
        fs::read_to_string(root.0.join(".dn-cache")).unwrap(),
        "user-owned cache data\n"
    );
}

#[test]
fn built_in_profiles_set_severity_without_enabling_content() {
    let root = TestRoot::new();
    root.write("todo.py", "# TODO: follow up\n");
    let default = json_report(&root.scan(&["--json"]));
    assert_eq!(default["profile"], "default");
    assert_eq!(default["stats"]["findings_total"], 0);
    assert!(default["files"][0].get("content_preview").is_none());
    let strict = json_report(&root.scan(&["--profile", "strict", "--json"]));
    assert_eq!(strict["profile"], "strict");
    assert_eq!(strict["stats"]["severity_breakdown"]["info"], 1);
    assert!(strict["files"][0].get("content_preview").is_none());
    let content = json_report(&root.scan(&["--profile", "strict", "--content", "--json"]));
    assert!(content["files"][0]["content_preview"].is_string());
}

#[test]
fn single_file_uses_parent_profile_and_explicit_toml() {
    let root = TestRoot::new();
    root.write("source.py", "# TODO: check\n");
    root.write(
        ".dn/profiles/default.toml",
        "name = 'local-default'\n[output]\nseverity_threshold = 'info'\n",
    );
    let path = root.0.join("source.py");
    let local = json_report(&scan(&path, &["--json"]));
    assert_eq!(local["profile"], "local-default");
    assert_eq!(local["stats"]["severity_breakdown"]["info"], 1);
    let explicit = root.0.join(".dn/profiles/default.toml");
    let named = json_report(&scan(
        &path,
        &["--profile", explicit.to_str().unwrap(), "--json"],
    ));
    assert_eq!(named["profile"], "local-default");
}

#[test]
fn profile_file_limit_is_honored_without_a_cli_override() {
    let root = TestRoot::new();
    root.write("first.py", "pass\n");
    root.write("second.py", "pass\n");
    root.write(
        ".dn/profiles/limited.toml",
        "name = 'limited'\n[limits]\nmax_files = 1\n",
    );
    let report = json_report(&root.scan(&["--profile", "limited", "--json"]));
    assert_eq!(report["files_scanned"], 1);
}

#[test]
fn obsolete_flags_are_rejected_as_argument_errors() {
    let root = noise_root();
    for flag in ["--fast", "--strict-integrations", "--md", "--python-worker"] {
        let output = root.scan(&[flag]);
        assert_eq!(output.status.code(), Some(1), "{flag}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(flag));
    }
}

#[test]
fn prose_still_produces_high_findings_with_lines() {
    let root = TestRoot::new();
    root.write(
        "prose.md",
        include_str!("../../../tests/fixtures/characterization/prose.md"),
    );
    let report = json_report(&root.scan(&["--profile", "strict", "--json"]));
    let findings = report["files"][0]["findings"].as_array().unwrap();
    for rule in ["unsafe-usage", "possible-secret"] {
        assert!(findings.iter().any(|finding| {
            finding["rule"] == rule && finding["severity"] == "high" && finding["line"] == 1
        }));
    }
}

#[test]
fn scan_findings_use_enabled_registry_rules_and_severities() {
    let root = TestRoot::new();
    root.write(
        ".dn/profiles/registry.toml",
        "name = 'registry'\n[rules]\ndeterministic_rules = ['weak-hash-usage', 'sql-string-concatenation', 'shell-command-concatenation', 'empty-error-handler', 'wildcard-import']\n",
    );
    for (name, contents) in [
        (
            "weak.py",
            include_str!("../../../tests/fixtures/characterization/repo/weak.py"),
        ),
        (
            "sql.py",
            include_str!("../../../tests/fixtures/characterization/repo/sql.py"),
        ),
        (
            "shell.py",
            include_str!("../../../tests/fixtures/characterization/repo/shell.py"),
        ),
        (
            "handler.py",
            include_str!("../../../tests/fixtures/characterization/repo/handler.py"),
        ),
        (
            "wildcard.py",
            include_str!("../../../tests/fixtures/characterization/repo/wildcard.py"),
        ),
    ] {
        root.write(name, contents);
    }
    let report = json_report(&root.scan(&["--profile", "registry", "--json"]));
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["rules", "--json"])
        .output()
        .unwrap();
    let specs: Value = serde_json::from_slice(&output.stdout).unwrap();
    let specs = specs.as_array().unwrap();
    let findings: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|file| file["findings"].as_array().unwrap())
        .collect();
    for expected in [
        "weak-hash-usage",
        "sql-string-concatenation",
        "shell-command-concatenation",
        "empty-error-handler",
        "wildcard-import",
    ] {
        assert!(
            findings.iter().any(|finding| finding["rule"] == expected),
            "missing {expected}: {findings:?}"
        );
    }
    for finding in findings {
        let spec = specs
            .iter()
            .find(|spec| spec["name"] == finding["rule"])
            .unwrap();
        assert_eq!(finding["severity"], spec["severity"]);
        assert_eq!(finding["source"], "rule-registry");
        assert!(finding["line"].as_u64().unwrap() > 0);
    }
}

#[test]
fn fixture_tree_covers_code_binary_hidden_and_large_files() {
    let root = TestRoot::new();
    for (name, contents) in [
        (
            "clean.py",
            include_str!("../../../tests/fixtures/characterization/repo/clean.py"),
        ),
        (
            "secret.py",
            include_str!("../../../tests/fixtures/characterization/repo/secret.py"),
        ),
        (
            "sql.py",
            include_str!("../../../tests/fixtures/characterization/repo/sql.py"),
        ),
        (
            "shell.py",
            include_str!("../../../tests/fixtures/characterization/repo/shell.py"),
        ),
        (
            "weak.py",
            include_str!("../../../tests/fixtures/characterization/repo/weak.py"),
        ),
        (
            "handler.py",
            include_str!("../../../tests/fixtures/characterization/repo/handler.py"),
        ),
        (
            "wildcard.py",
            include_str!("../../../tests/fixtures/characterization/repo/wildcard.py"),
        ),
        (
            "todo.py",
            include_str!("../../../tests/fixtures/characterization/repo/todo.py"),
        ),
        (
            ".hidden.py",
            include_str!("../../../tests/fixtures/characterization/repo/.hidden.py"),
        ),
    ] {
        root.write(name, contents);
    }
    let binary = include_str!("../../../tests/fixtures/characterization/binary.hex")
        .split_whitespace()
        .map(|byte| u8::from_str_radix(byte, 16).unwrap())
        .collect::<Vec<_>>();
    root.write("binary.bin", binary);
    root.write("large.txt", "x".repeat(21 * 1024));
    fs::create_dir(root.0.join("empty")).unwrap();

    let report = json_report(&root.scan(&["--profile", "strict", "--json"]));
    let paths = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    for expected in [
        "clean.py",
        "secret.py",
        "sql.py",
        "shell.py",
        "weak.py",
        "handler.py",
        "wildcard.py",
        "todo.py",
        "large.txt",
    ] {
        assert!(paths.contains(&expected), "missing {expected}: {paths:?}");
    }
    assert!(!paths.contains(&"binary.bin"));
    assert!(!paths.contains(&".hidden.py"));
}

#[test]
fn hidden_content_and_file_limits_follow_flags() {
    let root = noise_root();
    root.write(".hidden.py", "password = 'fictional'\n");
    let report =
        json_report(&root.scan(&["--profile", "strict", "--hidden", "--content", "--json"]));
    assert!(report["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| { file["path"] == ".hidden.py" && file["content_preview"].is_string() }));

    let limited = noise_root();
    limited.write("second.py", "pass\n");
    let report = json_report(&limited.scan(&["--profile", "strict", "--max-files", "1", "--json"]));
    assert_eq!(report["files_scanned"], 1);
    assert!(!limited.scan(&["--max-files", "0"]).status.success());
}

#[test]
fn thresholds_also_apply_to_summary_only_reports() {
    for (threshold, expected) in [
        ("none", 0),
        ("info", 2),
        ("low", 2),
        ("medium", 2),
        ("high", 2),
        ("critical", 0),
    ] {
        let root = noise_root();
        let output = root.scan(&["--profile", "strict", "--fail-on", threshold]);
        assert_eq!(output.status.code(), Some(expected), "{threshold}");
    }
    let root = noise_root();
    let output = root.scan(&[
        "--profile",
        "strict",
        "--summary-only",
        "--fail-on",
        "high",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["stats"]["findings_total"], 4);
    assert_eq!(report["stats"]["files_selected"], 1);
    assert_eq!(report["files_selected"], 1);
    assert_eq!(report["files"], json!([]));
}

#[test]
fn empty_missing_single_file_and_invalid_profile_are_characterized() {
    let empty = TestRoot::new();
    let report = json_report(&empty.scan(&["--profile", "strict", "--json"]));
    assert_eq!(report["files_discovered"], 0);
    assert!(report["files"].as_array().unwrap().is_empty());

    let root = noise_root();
    assert_eq!(
        scan(&root.0.join("missing"), &["--json"]).status.code(),
        Some(1)
    );
    assert_eq!(
        root.scan(&["--profile", "not-a-profile"]).status.code(),
        Some(1)
    );
    root.write(
        "bad.toml",
        include_str!("../../../tests/fixtures/characterization/invalid.toml"),
    );
    let invalid_path = root.0.join("bad.toml");
    assert_eq!(
        root.scan(&["--profile", invalid_path.to_str().unwrap()])
            .status
            .code(),
        Some(1)
    );

    let report = json_report(&scan(
        &root.0.join("noise.py"),
        &["--profile", "strict", "--json"],
    ));
    assert_eq!(report["files"][0]["path"], "noise.py");
}

#[test]
fn rules_command_and_output_conflicts_are_characterized() {
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["rules", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rules: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(rules
        .as_array()
        .unwrap()
        .iter()
        .any(|rule| rule["name"] == "todo-comment"));
    assert!(rules
        .as_array()
        .unwrap()
        .iter()
        .all(|rule| rule["supports_fix"].is_boolean()));
    let text = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .arg("rules")
        .output()
        .unwrap();
    assert!(text.status.success());
    assert!(String::from_utf8(text.stdout)
        .unwrap()
        .contains("todo-comment"));
    let root = noise_root();
    assert!(!root.scan(&["--json", "--markdown"]).status.success());
}
