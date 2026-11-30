use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

struct TestRoot(PathBuf);

impl TestRoot {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dn-contract-{}-{stamp}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn scan(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dn-cli"))
            .arg("scan")
            .arg(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut options = args.to_vec();
        options.push("--json");
        let output = self.scan(&options);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn long_flags(text: &str) -> BTreeSet<&str> {
    text.split(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
        .filter(|word| word.starts_with("--"))
        .collect()
}

#[test]
fn scan_help_and_readme_document_the_same_flags() {
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .args(["scan", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    let mut help_flags = long_flags(&help);
    help_flags.remove("--help");
    let readme = include_str!("../../../README.md");
    let options = readme
        .split_once("`scan` accepts these options:")
        .unwrap()
        .1
        .split_once("Use `dn-cli --help`")
        .unwrap()
        .0;
    assert_eq!(help_flags, long_flags(options));
    for arguments in [&["--help"][..], &["rules", "--help"][..]] {
        let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success());
        let help = String::from_utf8(output.stdout).unwrap();
        for flag in long_flags(&help) {
            assert!(readme.contains(flag), "undocumented {flag}");
        }
    }
}

#[test]
fn documented_toml_profile_example_works() {
    let root = TestRoot::new();
    let readme = include_str!("../../../README.md");
    let example = readme
        .split_once("```toml\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    root.write(".dn/profiles/focused.toml", example);
    root.write("hash.py", "digest = hashlib.md5(data)\n");
    let report = root.json(&["--profile", "focused"]);
    assert_eq!(report["profile"], "focused");
    assert_eq!(report["files"][0]["findings"][0]["rule"], "weak-hash-usage");
}

#[test]
fn version_flag_succeeds_and_matches_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("dn-cli {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn profile_selectors_priorities_and_binary_option_apply() {
    let root = TestRoot::new();
    root.write(
        ".dn/profiles/selected.toml",
        "name = 'selected'\n[rules]\ndeterministic_rules = ['todo-comment']\nprioritize = ['todo-comment']\n[file_selection]\ninclude_hidden = true\ninclude_binary = true\ninclude_globs = ['**/*.py']\nexclude_globs = ['excluded.py']\n[output]\nseverity_threshold = 'high'\n",
    );
    root.write(".hidden.py", "# TODO: follow up\n");
    root.write("binary.py", b"# TODO: follow up\n\0");
    root.write("excluded.py", "# TODO: follow up\n");
    root.write("ignored.txt", "# TODO: follow up\n");
    let report = root.json(&["--profile", "selected"]);
    let files = report["files"].as_array().unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, [".hidden.py", "binary.py"]);
    assert!(files.iter().all(|file| {
        file["findings"][0]["rule"] == "todo-comment" && file["findings"][0]["severity"] == "info"
    }));
}

#[test]
fn output_formats_and_summary_only_agree_on_counts() {
    let root = TestRoot::new();
    root.write("a.py", "# TODO: follow up\n");
    root.write("b.py", "password = 'gT9kM2qR8xY4zN6v'\n");
    for summary in [false, true] {
        let mut args = vec!["--profile", "strict"];
        if summary {
            args.push("--summary-only");
        }
        let report = root.json(&args);
        let text = root.scan(&args);
        assert!(text.status.success());
        let text = String::from_utf8(text.stdout).unwrap();
        args.push("--markdown");
        let markdown = root.scan(&args);
        assert!(markdown.status.success());
        let markdown = String::from_utf8(markdown.stdout).unwrap();
        let count = report["stats"]["findings_total"].as_u64().unwrap();
        let selected = report["stats"]["files_selected"].as_u64().unwrap();
        let scanned = report["stats"]["files_scanned"].as_u64().unwrap();
        assert!(text.contains("command=scan\n"));
        assert!(text.contains(&format!("files_scanned={scanned}\n")));
        assert!(text.contains(&format!("files_selected={selected}\n")));
        assert!(text.contains(&format!("findings={count}\n")));
        assert!(markdown.contains("- Command: `scan`\n"));
        assert!(markdown.contains(&format!("- Files scanned: {scanned}\n")));
        assert!(markdown.contains(&format!("- Files selected: {selected}\n")));
        assert!(markdown.contains(&format!("- Findings total: {count}\n")));
        assert!(markdown.contains(&format!("- Summary only: {summary}\n")));
        assert_eq!(report["files_selected"], selected);
        if summary {
            assert!(report["files"].as_array().unwrap().is_empty());
            assert!(markdown.contains("Individual findings omitted"));
        }
    }
}

#[test]
fn sorted_traversal_applies_file_limit_before_selection() {
    let root = TestRoot::new();
    root.write("z.py", "pass\n");
    root.write("a/b.py", "pass\n");
    root.write("a/a.py", "pass\n");
    let report = root.json(&["--max-files", "1"]);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["files"][0]["path"], "a/a.py");
    assert_eq!(report["truncated"], true);
    let repeated = root.json(&["--max-files", "1"]);
    assert_eq!(repeated["files"], report["files"]);
    assert_eq!(root.scan(&["--max-files", "0"]).status.code(), Some(1));
}

#[test]
fn equal_severity_findings_are_ordered_by_line_and_rule() {
    let root = TestRoot::new();
    root.write(
        "query.py",
        "query = subprocess.run(\"SELECT * FROM users WHERE id = \" + user, shell=True)\n",
    );
    let report = root.json(&[]);
    let findings = report["files"][0]["findings"].as_array().unwrap();
    let names: Vec<_> = findings
        .iter()
        .map(|finding| finding["rule"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["shell-command-concatenation", "sql-string-concatenation"]
    );
    assert!(findings.iter().all(|finding| finding["line"] == 1));
}

#[test]
fn gitignore_and_local_ignore_apply_to_directories_without_git() {
    let root = TestRoot::new();
    root.write(".gitignore", "ignored.py\n");
    root.write(".dn/ignore", "local.py\n");
    root.write("ignored.py", "pass\n");
    root.write("local.py", "pass\n");
    root.write("kept.py", "pass\n");
    let report = root.json(&[]);
    let files = report["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["path"], "kept.py");
}

#[test]
fn exact_file_and_byte_limits_are_inclusive() {
    let root = TestRoot::new();
    root.write(
        ".dn/profiles/limited.toml",
        "name = 'limited'\n[limits]\nmax_file_size_bytes = 10\nmax_file_read_bytes = 10\nmax_total_bytes = 10\n",
    );
    root.write("equal.txt", "0123456789");
    root.write("over.txt", "01234567890");
    let report = root.json(&["--profile", "limited"]);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["files"][0]["path"], "equal.txt");
    assert_eq!(report["total_bytes"], 10);
    assert_eq!(report["skipped_large_files"], 1);
    assert_eq!(report["truncated"], false);
}

#[test]
fn binary_invalid_utf8_and_partial_characters_are_handled() {
    let root = TestRoot::new();
    root.write("binary.py", b"pass\0password = 'bad'\n");
    root.write("invalid.py", [0xff, 0xfe, 0xfd]);
    root.write("valid.py", "pass\n");
    let report = root.json(&[]);
    let paths: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["valid.py"]);
    assert_eq!(report["files_skipped"], 2);

    let utf8 = TestRoot::new();
    utf8.write(
        ".dn/profiles/short.toml",
        "name = 'short'\n[limits]\nmax_file_read_bytes = 3\n",
    );
    utf8.write("utf8.txt", "ééé");
    let report = utf8.json(&["--profile", "short", "--content"]);
    assert_eq!(report["files"][0]["content_preview"], "é");
}

#[cfg(unix)]
#[test]
fn symlink_loops_are_not_followed() {
    use std::os::unix::fs::symlink;

    let root = TestRoot::new();
    root.write("dir/clean.py", "pass\n");
    symlink(&root.0, root.0.join("dir/loop")).unwrap();
    let report = root.json(&[]);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["files"][0]["path"], "dir/clean.py");
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_reported_as_runtime_failure() {
    use std::os::unix::fs::PermissionsExt;

    let root = TestRoot::new();
    root.write("unreadable.py", "pass\n");
    let path = root.0.join("unreadable.py");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if File::open(&path).is_ok() {
        return;
    }
    let output = root.scan(&["--json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["files_scanned"], 0);
    assert!(report["errors"][0]
        .as_str()
        .unwrap()
        .contains("unreadable.py"));
    assert_eq!(report["diagnostics"][0]["code"], "runtime");
}

#[cfg(target_os = "linux")]
#[test]
fn json_output_failure_returns_runtime_exit() {
    let root = TestRoot::new();
    let output = Command::new(env!("CARGO_BIN_EXE_dn-cli"))
        .arg("scan")
        .arg(&root.0)
        .arg("--json")
        .stdout(Stdio::from(File::create(Path::new("/dev/full")).unwrap()))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("failed to write report"));
}

#[test]
fn truncated_scan_can_succeed_before_reaching_a_finding() {
    let root = TestRoot::new();
    root.write("a.py", "pass\n");
    root.write("b.py", "password = 'gT9kM2qR8xY4zN6v'\n");
    let output = root.scan(&["--max-files", "1", "--fail-on", "high", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["truncated"], true);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["stats"]["findings_total"], 0);
    assert_eq!(report["files"][0]["path"], "a.py");

    let output = root.scan(&["--max-files", "1"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(!String::from_utf8(output.stdout)
        .unwrap()
        .contains("truncated="));
}

#[test]
fn read_prefix_can_hide_findings_without_truncation() {
    let root = TestRoot::new();
    root.write(
        ".dn/profiles/short.toml",
        "name = 'short'\n[limits]\nmax_file_read_bytes = 5\n",
    );
    root.write("code.py", "pass\npassword = 'gT9kM2qR8xY4zN6v'\n");

    let limited = root.json(&["--profile", "short"]);
    assert_eq!(limited["truncated"], false);
    assert_eq!(limited["files_skipped"], 0);
    assert_eq!(limited["files_scanned"], 1);
    assert_eq!(limited["stats"]["findings_total"], 0);

    let complete = root.json(&[]);
    assert_eq!(complete["stats"]["findings_total"], 1);
    assert_eq!(
        complete["files"][0]["findings"][0]["rule"],
        "hardcoded-value"
    );
}

#[test]
fn unsupported_files_are_counted_without_rule_analysis() {
    let root = TestRoot::new();
    let content = "# TODO: follow up\npassword = 'gT9kM2qR8xY4zN6v'\n";
    root.write("README.md", content);
    let report = root.json(&["--profile", "strict"]);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["stats"]["findings_total"], 0);
    assert_eq!(report["files"][0]["path"], "README.md");

    root.write("code.py", content);
    let report = root.json(&["--profile", "strict"]);
    assert_eq!(report["files_scanned"], 2);
    assert_eq!(report["stats"]["findings_total"], 2);
    assert!(report["files"][0]["findings"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(report["files"][1]["path"], "code.py");
}

#[test]
fn content_previews_appear_only_in_json_reports() {
    let root = TestRoot::new();
    let content = "value = 'private preview marker'\n";
    root.write("code.py", content);
    let report = root.json(&["--content"]);
    assert_eq!(report["files"][0]["content_preview"], content);

    for args in [&["--content"][..], &["--content", "--markdown"][..]] {
        let output = root.scan(args);
        assert_eq!(output.status.code(), Some(0));
        assert!(!String::from_utf8(output.stdout)
            .unwrap()
            .contains("private preview marker"));
    }
}

#[test]
fn credential_length_is_measured_in_utf8_bytes() {
    let root = TestRoot::new();
    root.write(
        "code.py",
        "first_password = 'ééééé'\nsecond_password = 'éééééé'\n",
    );
    let report = root.json(&[]);
    assert_eq!(report["stats"]["findings_total"], 1);
    assert_eq!(report["files"][0]["findings"][0]["rule"], "hardcoded-value");
    assert_eq!(report["files"][0]["findings"][0]["line"], 2);
}

#[test]
fn documented_file_types_have_applicable_rules() {
    for (path, marker) in [
        ("code.rs", "//"),
        ("code.py", "#"),
        ("code.js", "//"),
        ("code.jsx", "//"),
        ("code.ts", "//"),
        ("code.tsx", "//"),
        ("code.java", "//"),
        ("code.go", "//"),
        ("code.php", "//"),
        ("code.rb", "#"),
        ("code.sh", "#"),
        ("code.bash", "#"),
        ("settings.toml", "#"),
        (".env", "#"),
        (".env.local", "#"),
    ] {
        let content = format!("{marker} TODO: follow up\n");
        let findings = dn_runtime::rules::analyze_registered_rules(path, None, &content);
        assert_eq!(findings.len(), 1, "{path}");
        assert_eq!(findings[0].rule, "todo-comment", "{path}");
    }
}

#[test]
fn custom_file_selection_does_not_inherit_builtin_exclusions() {
    let root = TestRoot::new();
    root.write(
        ".dn/profiles/selection.toml",
        "name = 'selection'\n[file_selection]\ninclude_hidden = true\n",
    );
    let (builtin, _) = dn_runtime::load_profile("default", &root.0).unwrap();
    assert_eq!(
        builtin.file_selection.exclude_globs,
        [".git/**", "target/**", "node_modules/**"]
    );
    let (custom, _) = dn_runtime::load_profile("selection", &root.0).unwrap();
    assert!(custom.file_selection.include_hidden);
    assert!(custom.file_selection.exclude_globs.is_empty());
}

#[test]
fn local_ignore_has_no_reinclusion_or_invalid_pattern_diagnostic() {
    let root = TestRoot::new();
    root.write(".dn/ignore", "*.py\n!kept.py\n[invalid\n");
    root.write("kept.py", "# TODO: follow up\n");
    root.write("other.rs", "// TODO: follow up\n");
    let report = root.json(&["--profile", "strict"]);
    assert_eq!(report["files_scanned"], 1);
    assert_eq!(report["files"][0]["path"], "other.rs");
    assert!(report["diagnostics"].as_array().unwrap().is_empty());
    assert!(report["errors"].as_array().unwrap().is_empty());
}
