use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn write(path: &std::path::Path, name: &str, body: &str) {
    let target = path.join(name);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut file = File::create(target).unwrap();
    file.write_all(body.as_bytes()).unwrap();
}

fn temp_dir(prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("dn-cli-int-{prefix}-{stamp}"));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn cli_unknown_profile_prints_error_and_non_zero() {
    let dir = temp_dir("unknown-profile");
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["scan", dir.to_str().unwrap(), "--profile", "missing"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("unknown profile"));
}

#[test]
fn cli_malformed_profile_is_clean_error() {
    let dir = temp_dir("malformed-profile");
    let profile_dir = dir.join(".dn/profiles");
    fs::create_dir_all(&profile_dir).unwrap();
    fs::write(profile_dir.join("bad.toml"), "name = [\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["scan", dir.to_str().unwrap(), "--profile", "bad"])
        .output()
        .unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("error:"));
}

#[test]
fn cli_fail_on_returns_exit_code_2() {
    let dir = temp_dir("fail-on");
    write(&dir, "secrets.txt", "password = \"prod-123456\"\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "security",
            "--json",
            "--fail-on",
            "high",
        ])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["provider"], "disabled@builtin");
    assert_eq!(report["integrations"]["provider"]["enabled"], false);
    assert_eq!(report["integrations"]["provider"]["used"], false);
    assert_eq!(report["integrations"]["provider"]["mode"], "disabled");
    assert_eq!(report["integrations"]["provider"]["strict"], false);
    assert_eq!(report["worker"], "disabled");
    assert_eq!(report["integrations"]["worker"]["enabled"], false);
    assert_eq!(report["integrations"]["worker"]["used"], false);
    assert_eq!(report["integrations"]["worker"]["mode"], "disabled");
    assert_eq!(report["integrations"]["worker"]["strict"], false);
}

#[test]
fn cli_rejects_removed_worker_flag() {
    let dir = temp_dir("removed-worker");
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["scan", dir.to_str().unwrap(), "--python-worker"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--python-worker"));
}

#[test]
fn cli_rejects_removed_kernel_profile() {
    let dir = temp_dir("removed-kernel");
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["scan", dir.to_str().unwrap(), "--profile", "kernel-c"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown profile"));
}

#[test]
fn cli_summary_only_json_empties_files() {
    let dir = temp_dir("summary-only-cli");
    write(&dir, "secret.txt", "password = \"hello123\"\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "quick",
            "--summary-only",
            "--json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["metadata"]["summary_only"], true);
    assert_eq!(value["files"].as_array().unwrap().len(), 0);
}

#[test]
fn cli_custom_local_profile_loading_from_scan_root() {
    let dir = temp_dir("custom-profile-cli");
    let profile_dir = dir.join(".dn/profiles");
    fs::create_dir_all(&profile_dir).unwrap();

    let profile = r#"
name = "my-security"
inherits = "security"
include_hidden = true
"#;
    fs::write(profile_dir.join("my-security.toml"), profile).unwrap();
    write(&dir, ".env", "token=abc123\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "my-security",
            "--json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["metadata"]["profile"], "my-security");
}

#[test]
fn cli_markdown_output_is_renderable() {
    let dir = temp_dir("markdown-cli");
    write(&dir, "main.rs", "fn main() { println!(\"hello\"); }\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--markdown",
            "--profile",
            "quick",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("dn-kernel Review Report"));
    assert!(text.contains("Execution Summary"));
    assert!(text.contains("Profile: `quick`"));
}

#[test]
fn cli_json_and_markdown_are_mutually_exclusive() {
    let dir = temp_dir("cli-output-modes");
    write(&dir, "main.rs", "fn main() {}\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "quick",
            "--json",
            "--markdown",
        ])
        .output()
        .unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("cannot be used with"));
}

#[test]
fn cli_markdown_reports_empty_findings_cleanly() {
    let dir = temp_dir("markdown-empty");
    write(&dir, "clean.rs", "fn main() {}\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--markdown",
            "--profile",
            "security",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("No findings") || text.contains("dn-kernel Review Report"));
}

#[test]
fn cli_content_preview_is_present_when_requested() {
    let dir = temp_dir("content-preview-cli");
    write(&dir, "hello.rs", "fn main() { println!(\"hello\"); }\n");

    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--content",
            "--profile",
            "quick",
            "--json",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("content_preview"));
}

#[test]
fn cli_hidden_default_skips_hidden_paths() {
    let dir = temp_dir("cli-hidden-default");
    write(&dir, "visible.txt", "TODO\n");
    write(&dir, ".env", "password=shh\n");
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "quick",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!text.contains(".env"));
}

#[test]
fn cli_hidden_flag_includes_hidden_paths() {
    let dir = temp_dir("cli-hidden");
    write(&dir, "visible.txt", "todo");
    write(&dir, ".env", "password=shh\n");
    write(&dir, ".dn/.keep", "keep");
    fs::create_dir_all(dir.join(".hiddendir")).unwrap();
    write(&dir, ".hiddendir/secret.txt", "password\n");

    let hidden = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args([
            "scan",
            dir.to_str().unwrap(),
            "--profile",
            "quick",
            "--hidden",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(hidden.status.success());
    let text = String::from_utf8(hidden.stdout).unwrap();
    assert!(text.contains(".env") || text.contains(".hiddendir"));
}

#[test]
fn cli_rules_lists_registry() {
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["rules", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rules: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = rules.as_array().unwrap();
    assert!(rules.iter().any(|rule| rule["name"] == "debug-print"));
    assert!(rules.iter().any(|rule| rule["name"] == "wildcard-import"));
    assert!(rules.iter().all(|rule| rule["supports_fix"] == false));
}

#[test]
fn cli_rejects_obsolete_commands_without_modifying_files() {
    let dir = temp_dir("removed-commands");
    let original = "print('debug')\n";
    write(&dir, "sample.py", original);
    for command in ["review", "fix", "doctor", "profiles", "validate-profile"] {
        let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
            .args([command, dir.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{command} should be rejected");
        assert_eq!(fs::read_to_string(dir.join("sample.py")).unwrap(), original);
    }
}
