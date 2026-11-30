use std::io::Write;
use std::path::Path;
use std::process;

use clap::{Args, Parser, Subcommand, ValueEnum};
use dn_runtime::{available_profiles, rule_specs, scan_repository, OutputFormat, ScanOptions};

#[derive(Parser, Debug)]
#[command(name = "dn-cli")]
#[command(version)]
#[command(about = "Terminal code review and repository audit assistant")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan a repository path and emit a repository review.
    Scan(ScanCommand),
    /// Inspect the built-in deterministic rule registry.
    Rules(RulesCommand),
}

#[derive(Args, Debug, Clone)]
struct ScanCommand {
    /// Path to scan (repository root or folder)
    path: String,
    #[arg(long, default_value = "quick")]
    profile: String,
    #[arg(long, conflicts_with = "markdown")]
    json: bool,
    #[arg(long, alias = "md", conflicts_with = "json")]
    markdown: bool,
    #[arg(long)]
    content: bool,
    #[arg(long)]
    hidden: bool,
    #[arg(long)]
    fast: bool,
    #[arg(long, value_enum, default_value = "none")]
    fail_on: FailOnSeverity,
    #[arg(long)]
    summary_only: bool,
    #[arg(long)]
    strict_integrations: bool,
    #[arg(long)]
    #[arg(value_parser = parse_positive_usize)]
    max_files: Option<usize>,
}

#[derive(Args, Debug)]
struct RulesCommand {
    #[arg(long)]
    json: bool,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum FailOnSeverity {
    None,
    Info,
    Low,
    Medium,
    High,
    Critical,
}

fn parse_positive_usize(value: &str) -> Result<usize, String> {
    let parsed = value
        .parse::<usize>()
        .map_err(|_| format!("invalid positive integer: {value}"))?;
    if parsed == 0 {
        return Err("value must be greater than zero".to_string());
    }
    Ok(parsed)
}

fn render_markdown(report: &dn_runtime::ScanReport) -> String {
    let mut output = String::new();
    output.push_str("# dn-kernel Review Report\n\n");
    output.push_str("## Execution Summary\n\n");
    output.push_str(&format!("- Root: `{}`\n", report.root));
    output.push_str(&format!("- Profile: `{}`\n", report.profile));
    output.push_str(&format!("- Profile source: `{}`\n", report.profile_source));
    output.push_str(&format!("- Worker mode: `{}`\n", report.worker));
    output.push_str(&format!("- Duration: {}ms\n", report.duration_ms));
    output.push_str(&format!("- Truncated: {}\n", report.truncated));
    output.push_str("- Summary only: false\n\n");

    output.push_str("## Integration Status\n\n");
    output.push_str(&format!("- Worker: `{}`\n", report.worker));
    output.push_str(&format!("- Provider: `{}`\n\n", report.provider));

    output.push_str("## Severity Breakdown\n\n");
    output.push_str(&format!(
        "- Findings total: {}\n",
        report
            .files
            .iter()
            .map(|file| file.findings.len())
            .sum::<usize>()
    ));
    output.push_str(&format!(
        "- info={} low={} medium={} high={} critical={}\n\n",
        report.severity_breakdown.info,
        report.severity_breakdown.low,
        report.severity_breakdown.medium,
        report.severity_breakdown.high,
        report.severity_breakdown.critical
    ));

    output.push_str("## Findings\n\n");
    let mut found_any = false;
    for file in &report.files {
        if file.findings.is_empty() {
            continue;
        }
        found_any = true;
        output.push_str(&format!("### `{}`\n", file.path));
        for finding in &file.findings {
            let line_suffix = finding
                .line
                .map(|line| format!(" line {}", line))
                .unwrap_or_default();
            output.push_str(&format!(
                "- **{}** [{} / {}{}] {}\n",
                finding.severity,
                finding.source.as_deref().unwrap_or("local"),
                finding.rule,
                line_suffix,
                finding.message
            ));
        }
        output.push('\n');
    }
    if !found_any {
        output.push_str("*No findings were reported for the current profile.*\n\n");
    }

    output.push_str("## Diagnostics\n\n");
    output.push_str("- No diagnostics reported.\n");
    output
}

fn print_report(report: &dn_runtime::ScanReport, want_json: bool, want_markdown: bool) {
    if want_json {
        println!(
            "{}",
            serde_json::to_string_pretty(report).unwrap_or_else(|err| {
                eprintln!("error: failed to serialize report: {err}");
                process::exit(1);
            })
        );
        return;
    }
    if want_markdown {
        print!("{}", render_markdown(report));
        return;
    }

    println!("schema_version=2");
    println!("root={}", report.root);
    println!("profile={}", report.profile);
    println!("profile_source={}", report.profile_source);
    println!("command={}", report.worker);
    println!("worker={}", report.worker);
    println!("provider={}", report.provider);
    println!("files_discovered={}", report.files_discovered);
    println!("files_scanned={}", report.files_scanned);
    println!("files_selected={}", report.files_selected);
    println!(
        "findings={}",
        report
            .files
            .iter()
            .map(|file| file.findings.len())
            .sum::<usize>()
    );
    println!("summary={}", report.summary);
}

fn severity_triggered(report: &dn_runtime::ScanReport, threshold: FailOnSeverity) -> bool {
    if threshold == FailOnSeverity::None {
        return false;
    }
    let rank = match threshold {
        FailOnSeverity::None => 0,
        FailOnSeverity::Info => 1,
        FailOnSeverity::Low => 2,
        FailOnSeverity::Medium => 3,
        FailOnSeverity::High => 4,
        FailOnSeverity::Critical => 5,
    };
    report
        .files
        .iter()
        .flat_map(|file| file.findings.iter())
        .any(|finding| match finding.severity.as_str() {
            "critical" => 5,
            "high" => 4,
            "medium" => 3,
            "low" => 2,
            _ => 1,
        } >= rank)
}

fn run_scan(command: ScanCommand) {
    let output_format = if command.json {
        OutputFormat::Json
    } else if command.markdown {
        OutputFormat::Markdown
    } else {
        OutputFormat::Text
    };
    let options = ScanOptions {
        profile_name: command.profile.clone(),
        include_hidden: command.hidden,
        include_content: command.content,
        max_files: command.max_files.unwrap_or(10_000),
        summary_only: command.summary_only,
        fast: command.fast,
        format: output_format,
    };

    let outcome = match scan_repository(&command.path, &options) {
        Ok(report) => report,
        Err(err) => {
            let has_unknown_profile = err
                .chain()
                .any(|cause| cause.to_string().contains("unknown profile"));
            for (index, cause) in err.chain().enumerate() {
                if index == 0 {
                    eprintln!("error: {cause}");
                } else {
                    eprintln!("  caused by: {cause}");
                }
            }
            if has_unknown_profile {
                let known = available_profiles(Path::new(&command.path));
                if !known.is_empty() {
                    eprintln!("hint: available profiles: {}", known.join(", "));
                    eprintln!("hint: local profiles are loaded from <scan root>/.dn/profiles");
                }
            }
            process::exit(1);
        }
    };

    print_report(&outcome, command.json, command.markdown);
    if severity_triggered(&outcome, command.fail_on) {
        process::exit(2);
    }
}

fn print_json(value: &serde_json::Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|err| {
            eprintln!("error: failed to serialize output: {err}");
            process::exit(1);
        })
    );
}

fn run_rules(json: bool) {
    if json {
        let payload: Vec<_> = rule_specs()
            .iter()
            .map(|rule| {
                serde_json::json!({
                    "name": rule.name,
                    "severity": rule.severity,
                    "category": rule.category,
                    "summary": rule.summary,
                    "supports_fix": rule.supports_fix
                })
            })
            .collect();
        print_json(&serde_json::json!(payload));
        return;
    }

    for rule in rule_specs() {
        println!(
            "{}	{}	{}	fix={}	{}",
            rule.name, rule.severity, rule.category, rule.supports_fix, rule.summary
        );
    }
}

fn main() {
    let cli = Cli::parse();
    let _ = std::io::stdout().lock().flush();

    match cli.command {
        Commands::Scan(command) => run_scan(command),
        Commands::Rules(command) => run_rules(command.json),
    }
}
