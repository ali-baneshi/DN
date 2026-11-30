pub mod rules;

use anyhow::{anyhow, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: String,
    pub source: String,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportMetadata {
    pub root: String,
    pub profile: String,
    pub profile_source: String,
    pub command: String,
    pub duration_ms: u128,
    pub truncated: bool,
    pub summary_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationStatus {
    pub enabled: bool,
    pub mode: String,
    pub used: bool,
    pub strict: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Integrations {
    pub worker: IntegrationStatus,
    pub provider: IntegrationStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanStats {
    pub findings_total: usize,
    pub files_discovered: usize,
    pub files_scanned: usize,
    pub files_selected: usize,
    pub files_skipped: usize,
    pub severity_breakdown: SeverityStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    pub profile_name: String,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default)]
    pub include_content: bool,
    #[serde(default)]
    pub max_files: usize,
    #[serde(default)]
    pub summary_only: bool,
    #[serde(default)]
    pub fast: bool,
    #[serde(default)]
    pub format: OutputFormat,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            profile_name: "quick".to_string(),
            include_hidden: false,
            include_content: false,
            max_files: 10_000,
            summary_only: false,
            fast: false,
            format: OutputFormat::Text,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    size: u64,
    modified: u64,
    content_hash: String,
    findings: Vec<Finding>,
    content_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ScanCache {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    trusted: bool,
    files: std::collections::HashMap<String, CacheEntry>,
}

const SCAN_CACHE_VERSION: u32 = 5;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
    Markdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScanLimits {
    #[serde(default = "default_max_file_size")]
    pub max_file_size_bytes: u64,
    #[serde(default = "default_read_size")]
    pub max_file_read_bytes: usize,
    #[serde(default = "default_max_total_bytes")]
    pub max_total_bytes: u64,
    #[serde(default = "default_max_files")]
    pub max_files: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileSelectionConfig {
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default)]
    pub include_globs: Vec<String>,
    #[serde(default)]
    pub exclude_globs: Vec<String>,
    #[serde(default)]
    pub include_binary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalyzerConfig {
    #[serde(default = "default_detectors")]
    pub deterministic_rules: Vec<String>,
    #[serde(default)]
    pub prioritize: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputConfig {
    #[serde(default)]
    pub include_content_preview: bool,
    #[serde(default)]
    pub severity_threshold: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeProfile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub rules: AnalyzerConfig,
    #[serde(default)]
    pub file_selection: FileSelectionConfig,
    #[serde(default)]
    pub limits: ScanLimits,
    #[serde(default)]
    pub output: OutputConfig,
    #[serde(default)]
    pub inherits: Option<String>,
    #[serde(default)]
    pub include_hidden: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectiveProfile {
    pub name: String,
    pub description: String,
    pub enabled_rules: Vec<String>,
    pub prioritize_rules: Vec<String>,
    pub include_hidden: bool,
    pub include_globs: Vec<String>,
    pub exclude_globs: Vec<String>,
    pub include_binary: bool,
    pub limits: ScanLimits,
    pub include_content_preview: bool,
    pub severity_threshold: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProfileSelection {
    pub root: String,
    pub chosen_profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub severity: String,
    pub rule: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub findings: Vec<Finding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeverityStats {
    pub info: usize,
    pub low: usize,
    pub medium: usize,
    pub high: usize,
    pub critical: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub schema_version: String,
    pub metadata: ReportMetadata,
    pub integrations: Integrations,
    pub stats: ScanStats,
    pub root: String,
    pub profile: String,
    pub provider: String,
    pub worker: String,
    pub profile_source: String,
    pub files_discovered: usize,
    pub files_scanned: usize,
    pub files_selected: usize,
    pub files_skipped: usize,
    pub total_files: usize,
    pub total_bytes: u64,
    pub skipped_large_files: usize,
    pub truncated: bool,
    pub errors: Vec<String>,
    pub files: Vec<FileEntry>,
    pub severity_breakdown: SeverityStats,
    pub duration_ms: u128,
    pub summary: String,
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
pub enum ProfileSource {
    Builtin,
    Loaded(PathBuf),
}

pub fn registered_rule_names() -> Vec<&'static str> {
    rules::registered_rule_names()
}

pub fn rule_specs() -> &'static [rules::RuleSpec] {
    rules::rule_specs()
}

pub fn apply_safe_fixes(content: &str, fixes: &[rules::RuleFix]) -> String {
    rules::apply_safe_fixes(content, fixes)
}

pub fn available_profile_entries(root: &Path) -> Vec<(String, String)> {
    let profile_dir = root.join(".dn/profiles");
    available_profiles(root)
        .into_iter()
        .map(|name| {
            let source = profile_path_candidates(&profile_dir, &name)
                .into_iter()
                .find(|path| path.exists())
                .map(|path| format!("file:{}", path.display()))
                .unwrap_or_else(|| "builtin".to_string());
            (name, source)
        })
        .collect()
}

pub fn effective_profile(
    name_or_path: &str,
    root: &Path,
) -> Result<(EffectiveProfile, String, Vec<Diagnostic>)> {
    let (profile, source) = load_profile(name_or_path, root)?;
    let source_label = match source {
        ProfileSource::Builtin => "builtin".to_string(),
        ProfileSource::Loaded(path) => format!("file:{}", path.display()),
    };
    Ok((profile.to_effective(), source_label, Vec::new()))
}

fn default_max_file_size() -> u64 {
    1024 * 1024
}

fn default_read_size() -> usize {
    32 * 1024
}

fn default_max_total_bytes() -> u64 {
    50 * 1024 * 1024
}

fn default_max_files() -> usize {
    20_000
}

fn default_detectors() -> Vec<String> {
    vec![
        "todo-comment".to_string(),
        "unsafe-usage".to_string(),
        "possible-secret".to_string(),
    ]
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_file_size_bytes: default_max_file_size(),
            max_file_read_bytes: default_read_size(),
            max_total_bytes: default_max_total_bytes(),
            max_files: default_max_files(),
        }
    }
}

impl Default for FileSelectionConfig {
    fn default() -> Self {
        Self {
            include_hidden: false,
            include_globs: Vec::new(),
            exclude_globs: vec![
                ".git/**".to_string(),
                "target/**".to_string(),
                "node_modules/**".to_string(),
            ],
            include_binary: false,
        }
    }
}

impl Default for AnalyzerConfig {
    fn default() -> Self {
        Self {
            deterministic_rules: default_detectors(),
            prioritize: vec!["possible-secret".to_string(), "unsafe-usage".to_string()],
        }
    }
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            include_content_preview: false,
            severity_threshold: "info".to_string(),
        }
    }
}

impl Default for RuntimeProfile {
    fn default() -> Self {
        Self {
            name: "quick".to_string(),
            description: "Quick local-only baseline scan".to_string(),
            rules: AnalyzerConfig::default(),
            file_selection: FileSelectionConfig::default(),
            limits: ScanLimits::default(),
            output: OutputConfig::default(),
            inherits: None,
            include_hidden: None,
        }
    }
}

impl RuntimeProfile {
    fn merge(self, parent: &RuntimeProfile) -> RuntimeProfile {
        RuntimeProfile {
            name: self.name,
            include_hidden: if self.include_hidden.is_some() {
                self.include_hidden
            } else {
                parent.include_hidden
            },
            description: if self.description.is_empty() {
                parent.description.clone()
            } else {
                self.description
            },
            rules: if self.rules.deterministic_rules.is_empty() {
                parent.rules.clone()
            } else {
                AnalyzerConfig {
                    deterministic_rules: if self.rules.deterministic_rules.is_empty() {
                        parent.rules.deterministic_rules.clone()
                    } else {
                        self.rules.deterministic_rules.clone()
                    },
                    prioritize: if self.rules.prioritize.is_empty() {
                        parent.rules.prioritize.clone()
                    } else {
                        self.rules.prioritize.clone()
                    },
                }
            },
            file_selection: FileSelectionConfig {
                include_hidden: if self.file_selection.include_hidden
                    || self.include_hidden.unwrap_or(false)
                {
                    true
                } else {
                    parent.file_selection.include_hidden
                },
                include_globs: if self.file_selection.include_globs.is_empty() {
                    parent.file_selection.include_globs.clone()
                } else {
                    self.file_selection.include_globs.clone()
                },
                exclude_globs: if self.file_selection.exclude_globs.is_empty() {
                    parent.file_selection.exclude_globs.clone()
                } else {
                    self.file_selection.exclude_globs.clone()
                },
                include_binary: self.file_selection.include_binary
                    || parent.file_selection.include_binary,
            },
            limits: ScanLimits {
                max_file_size_bytes: if self.limits.max_file_size_bytes == 0 {
                    parent.limits.max_file_size_bytes
                } else {
                    self.limits.max_file_size_bytes
                },
                max_file_read_bytes: if self.limits.max_file_read_bytes == 0 {
                    parent.limits.max_file_read_bytes
                } else {
                    self.limits.max_file_read_bytes
                },
                max_total_bytes: if self.limits.max_total_bytes == 0 {
                    parent.limits.max_total_bytes
                } else {
                    self.limits.max_total_bytes
                },
                max_files: if self.limits.max_files == 0 {
                    parent.limits.max_files
                } else {
                    self.limits.max_files
                },
            },
            output: OutputConfig {
                include_content_preview: if self.output.include_content_preview {
                    true
                } else {
                    parent.output.include_content_preview
                },
                severity_threshold: if self.output.severity_threshold.is_empty() {
                    parent.output.severity_threshold.clone()
                } else {
                    self.output.severity_threshold.clone()
                },
            },
            inherits: None,
        }
    }

    fn to_effective(&self) -> EffectiveProfile {
        EffectiveProfile {
            name: self.name.clone(),
            description: self.description.clone(),
            enabled_rules: self.rules.deterministic_rules.clone(),
            prioritize_rules: self.rules.prioritize.clone(),
            include_hidden: self
                .include_hidden
                .unwrap_or(self.file_selection.include_hidden),
            include_globs: self.file_selection.include_globs.clone(),
            exclude_globs: self.file_selection.exclude_globs.clone(),
            include_binary: self.file_selection.include_binary,
            limits: self.limits.clone(),
            include_content_preview: self.output.include_content_preview,
            severity_threshold: self.output.severity_threshold.clone(),
        }
    }
}

fn is_path_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

fn load_ignore_rules(root: &Path) -> Vec<String> {
    let path = root.join(".dn/ignore");
    fs::read_to_string(path)
        .ok()
        .map(|raw| {
            raw.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn is_ignored_by_rules(path: &Path, rules: &[String]) -> bool {
    let mut candidates = Vec::new();
    let text = path.to_string_lossy().replace('\\', "/");
    candidates.push(text.clone());
    if !text.starts_with('/') {
        candidates.push(format!("/{text}"));
    }

    rules.iter().any(|rule| {
        let glob = Glob::new(rule).or_else(|_| Glob::new(&format!("**/{rule}")));
        match glob {
            Ok(glob) => {
                let matcher = glob.compile_matcher();
                candidates.iter().any(|c| matcher.is_match(c))
            }
            Err(_) => false,
        }
    })
}

fn cache_path(root: &Path) -> PathBuf {
    root.join(".dn-cache")
}

fn load_cache(root: &Path) -> ScanCache {
    let mut cache: ScanCache = fs::read_to_string(cache_path(root))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if cache.version != SCAN_CACHE_VERSION {
        cache = ScanCache {
            version: SCAN_CACHE_VERSION,
            ..Default::default()
        };
    }
    // Only use cache if it's marked as trusted (written by us)
    if !cache.trusted {
        cache = ScanCache {
            version: SCAN_CACHE_VERSION,
            ..Default::default()
        };
    }
    cache
}

fn save_cache(root: &Path, cache: &ScanCache) {
    if let Some(parent) = cache_path(root).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut cache = cache.clone();
    cache.version = SCAN_CACHE_VERSION;
    cache.trusted = true; // Mark cache as trusted when we write it
    if let Ok(raw) = serde_json::to_string(&cache) {
        // Write to temporary file first, then atomically rename
        let temp_path = cache_path(root).with_extension("tmp");
        if fs::write(&temp_path, raw).is_ok() {
            // Try to sync to disk for durability
            let _ = fs::File::open(&temp_path).and_then(|file| file.sync_all());
            let _ = fs::rename(&temp_path, cache_path(root));
        }
    }
}

fn content_cache_hash(content: &str) -> String {
    let bytes = content.as_bytes();
    let slice = if bytes.len() > 4096 {
        &bytes[..4096]
    } else {
        bytes
    };
    let mut hasher = Sha256::new();
    hasher.update(slice);
    format!("{:x}", hasher.finalize())
}

fn builtin_profile(name: &str) -> Option<RuntimeProfile> {
    let base = RuntimeProfile {
        name: name.to_string(),
        description: "Local-first profile".to_string(),
        ..RuntimeProfile::default()
    };

    match name {
        "quick" => Some(RuntimeProfile {
            name: name.to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 512 * 1024,
                max_file_read_bytes: 8 * 1024,
                max_total_bytes: 10 * 1024 * 1024,
                max_files: 500,
            },
            ..base
        }),
        "security" => {
            let mut profile = base;
            profile.name = "security".to_string();
            profile.description = "Security-sensitive review profile".to_string();
            profile
                .rules
                .deterministic_rules
                .push("possible-secret".to_string());
            Some(profile)
        }
        "architecture" => Some(RuntimeProfile {
            description: "Architecture review profile".to_string(),
            rules: AnalyzerConfig {
                deterministic_rules: vec![
                    "todo-comment".to_string(),
                    "large-file".to_string(),
                    "hard-to-read-function".to_string(),
                ],
                prioritize: vec!["large-file".to_string(), "todo-comment".to_string()],
            },
            ..base
        }),
        "deep" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Deep local analysis profile".to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 2 * 1024 * 1024,
                max_file_read_bytes: 64 * 1024,
                max_total_bytes: 120 * 1024 * 1024,
                max_files: 20000,
            },
            ..base
        }),
        "performance" => Some(RuntimeProfile {
            description: "Performance-focused review profile".to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 2 * 1024 * 1024,
                max_file_read_bytes: 32 * 1024,
                max_total_bytes: 80 * 1024 * 1024,
                max_files: 15_000,
            },
            ..base
        }),
        "maintainability" => Some(RuntimeProfile {
            description: "Maintainability-focused review profile".to_string(),
            rules: AnalyzerConfig {
                deterministic_rules: vec![
                    "todo-comment".to_string(),
                    "possible-secret".to_string(),
                    "hardcoded-value".to_string(),
                ],
                prioritize: vec!["todo-comment".to_string()],
            },
            ..base
        }),
        "kernel-c" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Linux kernel C review profile".to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 2 * 1024 * 1024,
                max_file_read_bytes: 64 * 1024,
                max_total_bytes: 250 * 1024 * 1024,
                max_files: 25_000,
            },
            file_selection: FileSelectionConfig {
                include_hidden: false,
                include_globs: vec![
                    "drivers/**".to_string(),
                    "fs/**".to_string(),
                    "include/**".to_string(),
                    "ipc/**".to_string(),
                    "kernel/**".to_string(),
                    "mm/**".to_string(),
                    "net/**".to_string(),
                ],
                exclude_globs: vec![
                    ".git/**".to_string(),
                    "Documentation/**".to_string(),
                    "samples/**".to_string(),
                    "tools/**".to_string(),
                ],
                include_binary: false,
            },
            rules: AnalyzerConfig {
                deterministic_rules: vec!["unsafe-usage".to_string(), "kernel-style".to_string()],
                prioritize: vec![
                    "goto-out-without-cleanup".to_string(),
                    "return-without-unlock".to_string(),
                    "null-deref-before-check".to_string(),
                    "missing-__init-__exit".to_string(),
                    "RCU-missing-annotation".to_string(),
                    "sleeping-in-atomic".to_string(),
                    "BUG_ON-usage".to_string(),
                    "printk-without-level".to_string(),
                ],
            },
            ..base
        }),
        "legacy-modernization" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Legacy modernization profile".to_string(),
            rules: AnalyzerConfig {
                deterministic_rules: vec![
                    "todo-comment".to_string(),
                    "deprecated-api".to_string(),
                    "possible-secret".to_string(),
                ],
                prioritize: vec!["deprecated-api".to_string(), "possible-secret".to_string()],
            },
            ..base
        }),
        "pre-merge" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Pre-merge quality gate profile".to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 512 * 1024,
                max_file_read_bytes: 16 * 1024,
                max_total_bytes: 40 * 1024 * 1024,
                max_files: 5000,
            },
            output: OutputConfig {
                include_content_preview: false,
                severity_threshold: "medium".to_string(),
            },
            ..base
        }),
        "strict" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Strict policy profile".to_string(),
            output: OutputConfig {
                include_content_preview: true,
                severity_threshold: "low".to_string(),
            },
            ..base
        }),
        "educational" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Educational profile with guidance focus".to_string(),
            ..base
        }),
        "production-readiness" => Some(RuntimeProfile {
            name: name.to_string(),
            description: "Production readiness checks".to_string(),
            limits: ScanLimits {
                max_file_size_bytes: 2 * 1024 * 1024,
                max_file_read_bytes: 16 * 1024,
                max_total_bytes: 80 * 1024 * 1024,
                max_files: 15000,
            },
            rules: AnalyzerConfig {
                deterministic_rules: vec![
                    "todo-comment".to_string(),
                    "possible-secret".to_string(),
                    "unsafe-usage".to_string(),
                ],
                prioritize: vec!["possible-secret".to_string()],
            },
            ..base
        }),
        _ => None,
    }
}

fn is_text_by_name(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => matches!(
            ext,
            "rs" | "toml"
                | "md"
                | "txt"
                | "json"
                | "yaml"
                | "yml"
                | "py"
                | "js"
                | "ts"
                | "tsx"
                | "jsx"
                | "java"
                | "c"
                | "h"
                | "cpp"
                | "hpp"
                | "go"
                | "rb"
                | "php"
                | "sh"
                | "html"
                | "css"
                | "sql"
                | "Dockerfile"
        ),
        None => false,
    }
}

fn can_read_text_preview(path: &Path, max_bytes: usize) -> bool {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };

    let mut buffer = vec![0u8; max_bytes.max(1)];
    let read = file.read(&mut buffer).unwrap_or(0);
    if read == 0 {
        return true;
    }
    buffer.truncate(read);
    std::str::from_utf8(&buffer).is_ok()
}

fn detect_language(path: &Path) -> Option<String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("py") => Some("python".to_string()),
        Some("rs") => Some("rust".to_string()),
        Some("java") => Some("java".to_string()),
        Some("js") => Some("javascript".to_string()),
        Some("ts") => Some("typescript".to_string()),
        Some("tsx") => Some("typescript".to_string()),
        Some("jsx") => Some("javascript".to_string()),
        Some("json") => Some("json".to_string()),
        Some("toml") => Some("toml".to_string()),
        Some("md") => Some("markdown".to_string()),
        Some("mdx") => Some("markdown".to_string()),
        _ => None,
    }
}

fn read_text_preview(path: &Path, max_bytes: usize) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut buffer = vec![0u8; max_bytes];
    let bytes_read = file
        .read(&mut buffer)
        .with_context(|| format!("read {}", path.display()))?;
    buffer.truncate(bytes_read);
    String::from_utf8(buffer)
        .map_err(|err| anyhow!("read text preview {}: {}", path.display(), err))
}

fn is_text_file(
    path: &Path,
    metadata: &std::fs::Metadata,
    include_binary: bool,
    max_read_bytes: usize,
) -> bool {
    if include_binary {
        return true;
    }

    if is_text_by_name(path) {
        return true;
    }

    if is_path_hidden(path)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| !name.trim_start().is_empty())
    {
        return can_read_text_preview(path, max_read_bytes);
    }

    if metadata.len() == 0 {
        return true;
    }

    can_read_text_preview(path, max_read_bytes)
}

fn normalize_severity(severity: &str) -> &str {
    match severity {
        "critical" | "high" | "medium" | "low" | "info" => severity,
        "warn" | "warning" => "medium",
        _ => "info",
    }
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "critical" => 5,
        "high" => 4,
        "medium" => 3,
        "low" => 2,
        _ => 1,
    }
}

fn severity_threshold_met(finding: &Finding, threshold: &str) -> bool {
    let t = severity_rank(normalize_severity(threshold));
    let s = severity_rank(normalize_severity(&finding.severity));
    s >= t
}

impl EffectiveProfile {
    fn rules_enabled(&self, rule: &str) -> bool {
        self.enabled_rules.iter().any(|r| r == rule)
    }
}

fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).context("invalid glob pattern")?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|err| anyhow!("build glob set: {err}"))
}

fn build_selectors(profile: &EffectiveProfile) -> Result<(GlobSet, GlobSet)> {
    let include = if profile.include_globs.is_empty() {
        vec!["**/*".to_string()]
    } else {
        profile.include_globs.clone()
    };
    let include_set = build_globset(&include)?;
    let exclude_set = build_globset(&profile.exclude_globs)?;
    Ok((include_set, exclude_set))
}

fn is_included(path: &Path, include: &GlobSet, exclude: &GlobSet) -> bool {
    let rel = path.to_string_lossy();
    include.is_match(rel.as_ref()) && !exclude.is_match(rel.as_ref())
}

fn adapt_kernel_profile_for_subtree(profile: &mut EffectiveProfile, root: &Path) {
    if profile.name != "kernel-c" {
        return;
    }

    let Some(name) = root.file_name().and_then(|name| name.to_str()) else {
        return;
    };

    let subtree_roots = ["drivers", "fs", "include", "ipc", "kernel", "mm", "net"];
    if subtree_roots.contains(&name) {
        profile.include_globs = vec!["**/*.c".to_string(), "**/*.h".to_string()];
        profile.exclude_globs = vec![
            ".git/**".to_string(),
            "Documentation/**".to_string(),
            "samples/**".to_string(),
            "tools/**".to_string(),
        ];
    }
}

fn profile_path_candidates(root: &Path, name: &str) -> Vec<PathBuf> {
    [("toml"), ("yaml"), ("yml")]
        .into_iter()
        .map(|ext| root.join(format!("{name}.{ext}")))
        .collect()
}

fn is_profile_name_safe(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let trimmed = name.trim();
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    if trimmed.contains("..") {
        return false;
    }
    if trimmed.contains('/') || trimmed.contains('\\') {
        return false;
    }
    true
}

fn is_profile_path_safe(path: &Path) -> bool {
    use std::path::Component;
    !path.components().any(|c| matches!(c, Component::ParentDir))
}

fn load_profile_file(path: &Path) -> Result<RuntimeProfile> {
    let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext == "toml")
    {
        let profile = toml::from_str::<RuntimeProfile>(&raw)
            .with_context(|| format!("parse toml profile {}", path.display()))?;
        return Ok(profile);
    }

    let profile = serde_yaml::from_str::<RuntimeProfile>(&raw)
        .with_context(|| format!("parse yaml profile {}", path.display()))?;
    Ok(profile)
}

const MAX_PROFILE_INHERITANCE_DEPTH: usize = 8;

fn resolve_profile_from_file(
    path: &Path,
    root: &Path,
    seen: &mut HashSet<PathBuf>,
    seen_names: &mut HashSet<String>,
    visited: usize,
) -> Result<(RuntimeProfile, ProfileSource)> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("canonicalize profile {}", path.display()))?;
    if seen.contains(&canonical) || seen_names.contains(&canonical.to_string_lossy().to_string()) {
        return Err(anyhow!(
            "circular profile inheritance involving '{}'",
            path.display()
        ));
    }
    if visited >= MAX_PROFILE_INHERITANCE_DEPTH {
        return Err(anyhow!(
            "profile inheritance depth exceeded (max {}): '{}'",
            MAX_PROFILE_INHERITANCE_DEPTH,
            path.display()
        ));
    }

    let manifest = load_profile_file(&canonical)?;
    let mut profile = manifest;

    if profile.name.trim().is_empty() {
        return Err(anyhow!(
            "profile {} is missing required 'name' field",
            canonical.display()
        ));
    }

    seen.insert(canonical.clone());
    seen_names.insert(profile.name.clone());

    if let Some(ref inherits) = profile.inherits {
        if !is_profile_name_safe(inherits) {
            return Err(anyhow!(
                "profile inheritance '{}' contains unsafe path characters",
                inherits
            ));
        }
    }

    if let Some(inherits) = profile.inherits.clone() {
        let base_profile = if let Some(base_path) =
            profile_path_candidates(&root.join(".dn/profiles"), &inherits)
                .into_iter()
                .find(|candidate| candidate.exists())
        {
            let (base, _) =
                resolve_profile_from_file(&base_path, root, seen, seen_names, visited + 1)?;
            base
        } else if let Some(profile) = builtin_profile(&inherits) {
            profile
        } else {
            return Err(anyhow!("unknown inherited profile '{inherits}'"));
        };

        profile = profile.merge(&base_profile);
    }
    Ok((profile, ProfileSource::Loaded(canonical)))
}

pub fn available_profiles(root: &Path) -> Vec<String> {
    let mut names = vec![
        "quick",
        "security",
        "architecture",
        "deep",
        "performance",
        "maintainability",
        "legacy-modernization",
        "pre-merge",
        "strict",
        "educational",
        "production-readiness",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();

    let profile_dir = root.join(".dn/profiles");
    if let Ok(entries) = fs::read_dir(profile_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
            if ext == "toml" || ext == "yml" || ext == "yaml" {
                if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                    names.push(name.to_string());
                }
            }
        }
    }

    names.sort_unstable();
    names.dedup();
    names
}

pub fn load_profile(name_or_path: &str, root: &Path) -> Result<(RuntimeProfile, ProfileSource)> {
    // Validate path safety first to avoid leaking existence information
    if Path::new(name_or_path).exists() {
        let path = Path::new(name_or_path);
        if !is_profile_path_safe(path) {
            return Err(anyhow!(
                "profile path '{}' is not allowed; use a plain profile name or a file under the scan root",
                name_or_path
            ));
        }
        let mut seen = HashSet::new();
        let mut seen_names = HashSet::new();
        return resolve_profile_from_file(path, root, &mut seen, &mut seen_names, 0);
    }

    if !is_profile_name_safe(name_or_path) {
        return Err(anyhow!(
            "profile name '{}' contains unsafe path characters",
            name_or_path
        ));
    }

    let profile_dir = root.join(".dn/profiles");
    if let Some(file) = profile_path_candidates(&profile_dir, name_or_path)
        .into_iter()
        .find(|file| file.exists())
    {
        let mut seen = HashSet::new();
        let mut seen_names = HashSet::new();
        return resolve_profile_from_file(&file, root, &mut seen, &mut seen_names, 0);
    }

    if let Some(profile) = builtin_profile(name_or_path) {
        return Ok((profile, ProfileSource::Builtin));
    }

    Err(anyhow!("unknown profile '{}'", name_or_path))
}

pub fn scan_repository(root: impl AsRef<Path>, options: &ScanOptions) -> Result<ScanReport> {
    let start = Instant::now();
    let root = root.as_ref();
    let root_path = root
        .canonicalize()
        .with_context(|| format!("canonicalize {}", root.display()))?;

    let (base_profile, source) =
        load_profile(&options.profile_name, root).context("load profile")?;
    let mut profile = base_profile.to_effective();
    adapt_kernel_profile_for_subtree(&mut profile, &root_path);
    if options.include_hidden {
        profile.include_hidden = true;
    }
    if options.max_files != 0 {
        profile.limits.max_files = options.max_files;
    }
    let profile_source = match source {
        ProfileSource::Builtin => "builtin".to_string(),
        ProfileSource::Loaded(path) => format!("file:{}", path.display()),
    };
    let ignore_rules = load_ignore_rules(&root_path);
    let mut cache = load_cache(&root_path);

    let (include_set, exclude_set) = build_selectors(&profile).context("build selector")?;
    let mut walk = WalkBuilder::new(&root_path);
    walk.hidden(!profile.include_hidden)
        .git_ignore(true)
        .git_global(true)
        .parents(true);

    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let mut total_files_scanned = 0usize;
    let mut files_discovered = 0usize;
    let mut skipped_large_files = 0usize;
    let mut truncated = false;
    let mut errors = Vec::new();
    for entry in walk.build() {
        if total_files_scanned >= profile.limits.max_files
            || total_bytes >= profile.limits.max_total_bytes
        {
            truncated = true;
            break;
        }

        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                errors.push(format!("walk error: {err}"));
                continue;
            }
        };

        let path = entry.path();
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(err) => {
                errors.push(format!("metadata {}: {err}", path.display()));
                continue;
            }
        };

        if metadata.is_dir() {
            continue;
        }

        if !metadata.is_file() {
            continue;
        }

        let path = path.to_path_buf();
        let relative = match path.strip_prefix(&root_path) {
            Ok(rel) => rel,
            Err(_) => path.as_path(),
        };

        if !is_included(relative, &include_set, &exclude_set) {
            continue;
        }
        if is_ignored_by_rules(relative, &ignore_rules) {
            continue;
        }

        files_discovered += 1;

        if !is_text_file(
            &path,
            &metadata,
            profile.include_binary,
            profile.limits.max_file_read_bytes,
        ) {
            continue;
        }

        let size = metadata.len();
        if size > profile.limits.max_file_size_bytes {
            skipped_large_files += 1;
            continue;
        }

        if total_files_scanned >= profile.limits.max_files {
            truncated = true;
            break;
        }

        if total_bytes.saturating_add(size) > profile.limits.max_total_bytes {
            truncated = true;
            break;
        }

        total_files_scanned += 1;
        total_bytes = total_bytes.saturating_add(size);

        let rel_path = relative.to_string_lossy().to_string();
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs())
            .unwrap_or(0);

        match read_text_preview(&path, profile.limits.max_file_read_bytes) {
            Ok(content) => {
                let content_hash = content_cache_hash(&content);
                if let Some(entry) = cache.files.get(&rel_path) {
                    if entry.size == size
                        && entry.modified == modified
                        && entry.content_hash == content_hash
                    {
                        files.push(FileEntry {
                            path: rel_path.clone(),
                            size,
                            findings: entry.findings.clone(),
                            content_preview: entry.content_preview.clone(),
                        });
                        continue;
                    }
                }

                let language = detect_language(&path);
                let mut findings: Vec<Finding> = rules::analyze_registered_rules(
                    &path.to_string_lossy(),
                    language.as_deref(),
                    &content,
                )
                .into_iter()
                .map(|rule_match| rule_match.finding)
                .filter(|finding| {
                    profile.rules_enabled(&finding.rule)
                        && (!options.fast
                            || matches!(finding.rule.as_str(), "todo-comment" | "unsafe-usage"))
                })
                .collect();
                let file_index = files.len();
                findings.retain(|finding| {
                    profile.prioritize_rules.contains(&finding.rule)
                        || severity_threshold_met(finding, &profile.severity_threshold)
                });

                let content_preview = if options.include_content || profile.include_content_preview
                {
                    Some(content.chars().take(1024).collect())
                } else {
                    None
                };

                files.push(FileEntry {
                    path: rel_path.clone(),
                    size,
                    findings,
                    content_preview,
                });

                files[file_index].findings.sort_by(|a, b| {
                    severity_rank(normalize_severity(&b.severity))
                        .cmp(&severity_rank(normalize_severity(&a.severity)))
                });
                cache.files.insert(
                    rel_path,
                    CacheEntry {
                        size,
                        modified,
                        content_hash,
                        findings: files[file_index].findings.clone(),
                        content_preview: files[file_index].content_preview.clone(),
                    },
                );
            }
            Err(err) => errors.push(format!("read {}: {err}", rel_path)),
        }
    }

    save_cache(&root_path, &cache);

    let files_selected = files.len();
    let mut severity = SeverityStats {
        info: 0,
        low: 0,
        medium: 0,
        high: 0,
        critical: 0,
    };
    for file in &files {
        for finding in &file.findings {
            match normalize_severity(&finding.severity) {
                "critical" => severity.critical += 1,
                "high" => severity.high += 1,
                "medium" => severity.medium += 1,
                "low" => severity.low += 1,
                _ => severity.info += 1,
            }
        }
    }

    let total_findings: usize =
        severity.info + severity.low + severity.medium + severity.high + severity.critical;
    let files_skipped = files_discovered.saturating_sub(files_selected);
    let diagnostics: Vec<Diagnostic> = errors
        .iter()
        .map(|message| Diagnostic {
            level: "warning".to_string(),
            source: "scan".to_string(),
            code: "runtime".to_string(),
            message: message.clone(),
            path: None,
        })
        .collect();

    Ok(ScanReport {
        schema_version: "2".to_string(),
        metadata: ReportMetadata {
            root: root_path.to_string_lossy().to_string(),
            profile: profile.name.clone(),
            profile_source: profile_source.clone(),
            command: "scan".to_string(),
            duration_ms: start.elapsed().as_millis(),
            truncated,
            summary_only: options.summary_only,
        },
        integrations: Integrations {
            worker: IntegrationStatus {
                enabled: false,
                mode: "disabled".to_string(),
                used: false,
                strict: false,
            },
            provider: IntegrationStatus {
                enabled: false,
                mode: "disabled".to_string(),
                used: false,
                strict: false,
            },
        },
        stats: ScanStats {
            findings_total: total_findings,
            files_discovered,
            files_scanned: total_files_scanned,
            files_selected,
            files_skipped,
            severity_breakdown: severity.clone(),
        },
        root: root_path.to_string_lossy().to_string(),
        profile: profile.name.clone(),
        provider: format!("disabled@{}", profile_source),
        worker: "disabled".to_string(),
        profile_source: profile_source.clone(),
        files_discovered,
        files_scanned: total_files_scanned,
        files_selected: if options.summary_only { 0 } else { files_selected },
        files_skipped,
        total_files: files_discovered,
        total_bytes,
        skipped_large_files,
        truncated,
        errors,
        files: if options.summary_only { Vec::new() } else { files },
        severity_breakdown: severity,
        duration_ms: start.elapsed().as_millis(),
        summary: format!(
            "Scanned {files_discovered} files ({total_files_scanned} scanned), {total_findings} findings in {}ms",
            start.elapsed().as_millis()
        ),
        diagnostics,
    })
}

impl EffectiveProfile {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs::{self, File};
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_tmp_root(prefix: &str) -> PathBuf {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let root = env::temp_dir().join(format!("dn_runtime_{prefix}_{millis}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".dn/profiles")).unwrap();
        root
    }

    fn write_file(path: &Path, name: &str, body: &str) {
        let file = path.join(name);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut f = File::create(file).unwrap();
        f.write_all(body.as_bytes()).unwrap();
    }

    #[test]
    fn builtin_profile_exists() {
        let (profile, _) = load_profile("quick", Path::new(".")).unwrap();
        assert_eq!(profile.name, "quick");
        assert!(profile.limits.max_files > 0);
    }

    #[test]
    fn old_provider_cache_is_not_replayed() {
        let repo = make_tmp_root("old-provider-cache");
        write_file(
            &repo,
            ".dn-cache",
            r#"{"version":3,"trusted":true,"files":{"sample.py":{"size":1,"modified":0,"content_hash":"old","findings":[{"severity":"high","rule":"mock-ai-review","message":"old"}],"content_preview":null}}}"#,
        );
        let cache = load_cache(&repo);
        assert_eq!(cache.version, SCAN_CACHE_VERSION);
        assert!(cache.files.is_empty());
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn can_load_local_profile() {
        let repo = make_tmp_root("local");
        let content = r#"
name = "custom"
inherits = "security"
include_hidden = true
"#;
        fs::write(repo.join(".dn/profiles/custom.toml"), content).unwrap();

        let (profile, source) = load_profile("custom", &repo).unwrap();
        assert_eq!(profile.name, "custom");
        assert!(profile.include_hidden.unwrap_or(false));
        match source {
            ProfileSource::Loaded(path) => assert!(path.ends_with("custom.toml")),
            _ => panic!("expected file profile"),
        }
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn invalid_inherited_profile_reports_error() {
        let repo = make_tmp_root("bad-parent");
        fs::write(
            repo.join(".dn/profiles/child.toml"),
            r#"
name = "child"
inherits = "missing_parent"
"#,
        )
        .unwrap();

        let err = load_profile("child", &repo).unwrap_err();
        assert!(err.to_string().contains("unknown inherited profile"));
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn detects_circular_profile_inheritance() {
        let repo = make_tmp_root("circular");
        fs::write(
            repo.join(".dn/profiles/alpha.toml"),
            r#"
name = "alpha"
inherits = "beta"
"#,
        )
        .unwrap();
        fs::write(
            repo.join(".dn/profiles/beta.toml"),
            r#"
name = "beta"
inherits = "alpha"
"#,
        )
        .unwrap();

        let err = load_profile("alpha", &repo).unwrap_err();
        assert!(err.to_string().contains("circular profile inheritance"));
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn can_fail_unknown_profile() {
        let repo = make_tmp_root("unknown");
        let err = load_profile("definitely_missing", &repo).unwrap_err();
        let message = err.to_string();
        assert!(message.contains("unknown profile"));
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn rejects_malformed_local_profile() {
        let repo = make_tmp_root("malformed");
        fs::write(repo.join(".dn/profiles/bad.toml"), "name = bad").unwrap();
        let err = load_profile("bad", &repo).unwrap_err();
        assert!(err.to_string().contains("parse toml profile"));
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn rejects_unknown_field_in_local_profile() {
        let repo = make_tmp_root("unknown-field");
        fs::write(
            repo.join(".dn/profiles/bad-fields.toml"),
            r#"
name = "bad-fields"
unknown_top_level_field = true
"#,
        )
        .unwrap();

        let err = load_profile("bad-fields", &repo).unwrap_err();
        let message = err.to_string().to_lowercase();
        assert!(!message.is_empty());
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn hidden_files_follow_hidden_flag() {
        let repo = make_tmp_root("hidden");
        write_file(&repo, "visible.txt", "todo");
        write_file(&repo, ".env", "secret");
        write_file(&repo, ".hiddendir/secret.txt", "password");

        let default = scan_repository(
            &repo,
            &ScanOptions {
                profile_name: "quick".into(),
                ..ScanOptions::default()
            },
        )
        .unwrap();
        assert_eq!(default.files_discovered, 1);
        assert!(!default
            .files
            .iter()
            .any(|entry| entry.path.starts_with(".env")));

        let hidden = scan_repository(
            &repo,
            &ScanOptions {
                profile_name: "quick".into(),
                include_hidden: true,
                ..ScanOptions::default()
            },
        )
        .unwrap();
        assert!(hidden.files_discovered >= 2);
        assert!(hidden.files.iter().any(|entry| entry.path == ".env"));
        assert!(hidden
            .files
            .iter()
            .any(|entry| entry.path == ".hiddendir/secret.txt"));
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn report_counts_reflect_skips_and_scan_counts() {
        let repo = make_tmp_root("counts");
        write_file(&repo, "good.txt", "todo");
        write_file(&repo, "big.txt", &"a".repeat(2048));
        fs::write(
            repo.join(".dn/profiles/counts.toml"),
            r#"
name = "counts"
inherits = "quick"
[limits]
max_file_size_bytes = 1024
"#,
        )
        .unwrap();

        let report = scan_repository(
            &repo,
            &ScanOptions {
                profile_name: "counts".into(),
                ..ScanOptions::default()
            },
        )
        .unwrap();
        assert_eq!(report.files_discovered, 2);
        assert_eq!(report.files_scanned, 1);
        assert_eq!(report.files_skipped, 1);
        assert_eq!(report.skipped_large_files, 1);
        assert!(report.total_files >= 2);
        let _ = fs::remove_dir_all(repo);
    }

    #[test]
    fn scan_repository_runs_with_profile() {
        let root = make_tmp_root("scan");
        write_file(&root, "a.py", "print('hello')\\n");
        let options = ScanOptions {
            profile_name: "quick".to_string(),
            include_content: true,
            ..ScanOptions::default()
        };
        let report = scan_repository(&root, &options).unwrap();
        assert_eq!(report.profile, "quick");
        let _ = fs::remove_dir_all(root);
    }
}
