use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::process;

use clap::{Args, Parser, Subcommand, ValueEnum};
use dn_runtime::{
    available_profiles, rule_specs, scan_repository, OutputFormat, ScanOptions, ScanReport,
    SeverityStats,
};

#[derive(Parser, Debug)]
#[command(name = "dn-cli")]
#[command(version)]
#[command(about = "Local deterministic repository scanner")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan a repository directory or individual file.
    Scan(ScanCommand),
    /// Inspect the built-in deterministic rule registry.
    Rules(RulesCommand),
}

#[derive(Args, Debug, Clone)]
struct ScanCommand {
    /// Directory or file to scan.
    path: String,
    /// Built-in profile name or TOML profile path.
    #[arg(long, default_value = "default")]
    profile: String,
    /// Emit schema-v2 JSON.
    #[arg(long, conflicts_with = "markdown")]
    json: bool,
    /// Emit a Markdown report.
    #[arg(long, conflicts_with = "json")]
    markdown: bool,
    /// Include bounded file previews in JSON.
    #[arg(long)]
    content: bool,
    /// Include hidden paths subject to ignore rules.
    #[arg(long)]
    hidden: bool,
    /// Return exit code 2 for findings at or above this severity.
    #[arg(long, value_enum, default_value = "none")]
    fail_on: FailOnSeverity,
    /// Omit individual file entries while retaining totals.
    #[arg(long)]
    summary_only: bool,
    /// Maximum number of files to scan.
    #[arg(long, value_parser = parse_positive_usize)]
    max_files: Option<usize>,
}

#[derive(Args, Debug)]
struct RulesCommand {
    /// Emit the registry as JSON.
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

fn render_markdown(report: &ScanReport) -> String {
    let mut output = String::new();
    output.push_str("# dn-kernel Review Report\n\n");
    output.push_str("## Execution Summary\n\n");
    output.push_str(&format!("- Root: `{}`\n", report.root));
    output.push_str(&format!("- Profile: `{}`\n", report.profile));
    output.push_str(&format!("- Profile source: `{}`\n", report.profile_source));
    output.push_str(&format!("- Command: `{}`\n", report.metadata.command));
    output.push_str(&format!(
        "- Files discovered: {}\n",
        report.files_discovered
    ));
    output.push_str(&format!("- Files scanned: {}\n", report.files_scanned));
    output.push_str(&format!("- Files selected: {}\n", report.files_selected));
    output.push_str(&format!("- Duration: {}ms\n", report.duration_ms));
    output.push_str(&format!("- Truncated: {}\n", report.truncated));
    output.push_str(&format!(
        "- Summary only: {}\n\n",
        report.metadata.summary_only
    ));

    output.push_str("## Integration Status\n\n");
    output.push_str(&format!("- Worker: `{}`\n", report.worker));
    output.push_str(&format!("- Provider: `{}`\n\n", report.provider));

    output.push_str("## Severity Breakdown\n\n");
    output.push_str(&format!(
        "- Findings total: {}\n",
        report.stats.findings_total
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
    if report.metadata.summary_only {
        output.push_str("*Individual findings omitted by --summary-only.*\n\n");
    } else if report.stats.findings_total == 0 {
        output.push_str("*No findings were reported for the current profile.*\n\n");
    } else {
        for file in &report.files {
            if file.findings.is_empty() {
                continue;
            }
            output.push_str(&format!("### `{}`\n", file.path));
            for finding in &file.findings {
                let line_suffix = finding
                    .line
                    .map(|line| format!(" line {line}"))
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
    }

    output.push_str("## Diagnostics\n\n");
    if report.diagnostics.is_empty() {
        output.push_str("- No diagnostics reported.\n");
    } else {
        for diagnostic in &report.diagnostics {
            output.push_str(&format!("- {}: {}\n", diagnostic.level, diagnostic.message));
        }
    }
    output
}

fn write_report<W: Write>(
    writer: &mut W,
    report: &ScanReport,
    want_json: bool,
    want_markdown: bool,
) -> Result<(), Box<dyn Error>> {
    if want_json {
        serde_json::to_writer_pretty(&mut *writer, report)?;
        writeln!(writer)?;
    } else if want_markdown {
        write!(writer, "{}", render_markdown(report))?;
    } else {
        writeln!(writer, "schema_version=2")?;
        writeln!(writer, "root={}", report.root)?;
        writeln!(writer, "profile={}", report.profile)?;
        writeln!(writer, "profile_source={}", report.profile_source)?;
        writeln!(writer, "command={}", report.metadata.command)?;
        writeln!(writer, "worker={}", report.worker)?;
        writeln!(writer, "provider={}", report.provider)?;
        writeln!(writer, "files_discovered={}", report.files_discovered)?;
        writeln!(writer, "files_scanned={}", report.files_scanned)?;
        writeln!(writer, "files_selected={}", report.files_selected)?;
        writeln!(writer, "findings={}", report.stats.findings_total)?;
        writeln!(writer, "summary={}", report.summary)?;
        for diagnostic in &report.diagnostics {
            writeln!(
                writer,
                "diagnostic={}: {}",
                diagnostic.level, diagnostic.message
            )?;
        }
    }
    Ok(())
}

fn severity_triggered(stats: &SeverityStats, threshold: FailOnSeverity) -> bool {
    match threshold {
        FailOnSeverity::None => false,
        FailOnSeverity::Info => {
            stats.info + stats.low + stats.medium + stats.high + stats.critical > 0
        }
        FailOnSeverity::Low => stats.low + stats.medium + stats.high + stats.critical > 0,
        FailOnSeverity::Medium => stats.medium + stats.high + stats.critical > 0,
        FailOnSeverity::High => stats.high + stats.critical > 0,
        FailOnSeverity::Critical => stats.critical > 0,
    }
}

fn run_scan<W: Write>(command: ScanCommand, writer: &mut W) -> i32 {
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
        max_files: command.max_files.unwrap_or(0),
        summary_only: command.summary_only,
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
            return 1;
        }
    };

    if let Err(err) = write_report(writer, &outcome, command.json, command.markdown) {
        eprintln!("error: failed to write report: {err}");
        return 1;
    }
    if !outcome.errors.is_empty() {
        return 1;
    }
    if severity_triggered(&outcome.stats.severity_breakdown, command.fail_on) {
        return 2;
    }
    0
}

fn run_rules<W: Write>(json: bool, writer: &mut W) -> Result<(), Box<dyn Error>> {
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
        serde_json::to_writer_pretty(&mut *writer, &payload)?;
        writeln!(writer)?;
    } else {
        for rule in rule_specs() {
            writeln!(
                writer,
                "{}\t{}\t{}\tfix={}\t{}",
                rule.name, rule.severity, rule.category, rule.supports_fix, rule.summary
            )?;
        }
    }
    Ok(())
}

fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let help = matches!(
                error.kind(),
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
            );
            if let Err(write_error) = error.print() {
                eprintln!("error: failed to write argument help: {write_error}");
                process::exit(1);
            }
            process::exit(if help { 0 } else { 1 });
        }
    };

    let mut writer = io::stdout().lock();
    let mut status = match cli.command {
        Commands::Scan(command) => run_scan(command, &mut writer),
        Commands::Rules(command) => match run_rules(command.json, &mut writer) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("error: failed to write rules: {error}");
                1
            }
        },
    };
    if let Err(error) = writer.flush() {
        eprintln!("error: failed to flush output: {error}");
        status = 1;
    }
    process::exit(status);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "output closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn json_serialization_propagates_output_errors() {
        let error = run_rules(true, &mut FailingWriter).unwrap_err();
        assert!(error.to_string().contains("output closed"));
    }

    #[test]
    fn each_threshold_includes_its_own_and_higher_severities() {
        let thresholds = [
            FailOnSeverity::Info,
            FailOnSeverity::Low,
            FailOnSeverity::Medium,
            FailOnSeverity::High,
            FailOnSeverity::Critical,
        ];
        for (index, _) in thresholds.iter().enumerate() {
            let mut stats = SeverityStats {
                info: 0,
                low: 0,
                medium: 0,
                high: 0,
                critical: 0,
            };
            match index {
                0 => stats.info = 1,
                1 => stats.low = 1,
                2 => stats.medium = 1,
                3 => stats.high = 1,
                _ => stats.critical = 1,
            }
            assert!(!severity_triggered(&stats, FailOnSeverity::None));
            for (threshold_index, threshold) in thresholds.iter().enumerate() {
                assert_eq!(
                    severity_triggered(&stats, *threshold),
                    threshold_index <= index,
                    "finding {index}, threshold {threshold:?}"
                );
            }
        }
    }
}
