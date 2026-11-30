use crate::Finding;
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct RuleSpec {
    pub name: &'static str,
    pub severity: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub supports_fix: bool,
}

pub const RULE_REGISTRY: &[RuleSpec] = &[
    RuleSpec {
        name: "todo-comment",
        severity: "info",
        category: "maintainability",
        summary: "TODO marker in a source-code comment",
        supports_fix: false,
    },
    RuleSpec {
        name: "unsafe-usage",
        severity: "high",
        category: "safety",
        summary: "Rust unsafe construct",
        supports_fix: false,
    },
    RuleSpec {
        name: "hardcoded-value",
        severity: "high",
        category: "security",
        summary: "Credential assigned a non-placeholder literal",
        supports_fix: false,
    },
    RuleSpec {
        name: "wildcard-import",
        severity: "medium",
        category: "maintainability",
        summary: "Python or Java wildcard import",
        supports_fix: false,
    },
    RuleSpec {
        name: "empty-error-handler",
        severity: "medium",
        category: "reliability",
        summary: "Empty exception handler",
        supports_fix: false,
    },
    RuleSpec {
        name: "weak-hash-usage",
        severity: "high",
        category: "security",
        summary: "MD5 or SHA-1 hash API call",
        supports_fix: false,
    },
    RuleSpec {
        name: "insecure-random",
        severity: "high",
        category: "security",
        summary: "Non-cryptographic random value assigned to a credential",
        supports_fix: false,
    },
    RuleSpec {
        name: "shell-command-concatenation",
        severity: "high",
        category: "security",
        summary: "Shell command assembled dynamically",
        supports_fix: false,
    },
    RuleSpec {
        name: "sql-string-concatenation",
        severity: "high",
        category: "security",
        summary: "SQL query assembled dynamically",
        supports_fix: false,
    },
    RuleSpec {
        name: "dangerous-deserialization",
        severity: "high",
        category: "security",
        summary: "Unsafe deserialization API call",
        supports_fix: false,
    },
];

fn push(matches: &mut Vec<Finding>, rule: &str, message: &str, line: usize) {
    let spec = RULE_REGISTRY
        .iter()
        .find(|spec| spec.name == rule)
        .expect("detectors must use a registered rule");
    matches.push(Finding {
        rule: rule.to_string(),
        severity: spec.severity.to_string(),
        message: message.to_string(),
        category: Some(spec.category.to_string()),
        line: Some(line as u32),
        source: Some("rule-registry".to_string()),
    });
}

#[derive(Default)]
struct LexerState {
    block_comment: bool,
    triple_quote: Option<u8>,
    raw_string_hashes: Option<usize>,
    template_string: bool,
}

struct SourceLine<'a> {
    original: &'a str,
    code: String,
    comment: Option<usize>,
}

fn source_lines<'a>(language: &str, content: &'a str) -> Vec<SourceLine<'a>> {
    let mut state = LexerState::default();
    content
        .lines()
        .map(|line| {
            let bytes = line.as_bytes();
            let mut code = vec![b' '; bytes.len()];
            let mut comment = None;
            let mut index = 0;
            while index < bytes.len() {
                if state.block_comment {
                    if bytes[index..].starts_with(b"*/") {
                        state.block_comment = false;
                        index += 2;
                    } else {
                        index += 1;
                    }
                    continue;
                }
                if let Some(quote) = state.triple_quote {
                    if bytes[index..].starts_with(&[quote, quote, quote]) {
                        state.triple_quote = None;
                        index += 3;
                    } else {
                        index += 1;
                    }
                    continue;
                }
                if let Some(hashes) = state.raw_string_hashes {
                    if bytes[index] == b'"'
                        && bytes[index + 1..]
                            .iter()
                            .take(hashes)
                            .all(|byte| *byte == b'#')
                        && bytes.len() - index > hashes
                    {
                        state.raw_string_hashes = None;
                        index += hashes + 1;
                    } else {
                        index += 1;
                    }
                    continue;
                }
                if state.template_string {
                    if bytes[index] == b'\\' {
                        index = (index + 2).min(bytes.len());
                    } else if bytes[index] == b'`' {
                        state.template_string = false;
                        index += 1;
                    } else {
                        index += 1;
                    }
                    continue;
                }

                let hash_comment = matches!(language, "python" | "ruby" | "shell" | "toml" | "env")
                    && bytes[index] == b'#';
                let slash_comment =
                    !matches!(language, "python" | "ruby" | "shell" | "toml" | "env")
                        && bytes[index..].starts_with(b"//");
                if hash_comment || slash_comment {
                    comment = Some(index);
                    break;
                }
                if !matches!(language, "python" | "ruby" | "shell" | "toml" | "env")
                    && bytes[index..].starts_with(b"/*")
                {
                    state.block_comment = true;
                    index += 2;
                    continue;
                }
                if language == "rust" && bytes[index] == b'r' {
                    let mut quote = index + 1;
                    while quote < bytes.len() && bytes[quote] == b'#' {
                        quote += 1;
                    }
                    if quote < bytes.len() && bytes[quote] == b'"' {
                        state.raw_string_hashes = Some(quote - index - 1);
                        index = quote + 1;
                        continue;
                    }
                }
                let quote = bytes[index];
                if language == "python"
                    && (quote == b'\'' || quote == b'"')
                    && bytes[index..].starts_with(&[quote, quote, quote])
                {
                    state.triple_quote = Some(quote);
                    index += 3;
                    continue;
                }
                if matches!(language, "javascript" | "typescript") && quote == b'`' {
                    state.template_string = true;
                    index += 1;
                    continue;
                }
                if quote == b'\'' || quote == b'"' {
                    if language == "rust"
                        && quote == b'\''
                        && bytes.get(index + 1).is_some_and(u8::is_ascii_alphabetic)
                        && bytes.get(index + 2) != Some(&b'\'')
                    {
                        code[index] = quote;
                        index += 1;
                        continue;
                    }
                    index += 1;
                    while index < bytes.len() {
                        if bytes[index] == b'\\' {
                            index = (index + 2).min(bytes.len());
                        } else if bytes[index] == quote {
                            index += 1;
                            break;
                        } else {
                            index += 1;
                        }
                    }
                    continue;
                }
                code[index] = bytes[index];
                index += 1;
            }
            SourceLine {
                original: line,
                code: String::from_utf8(code).expect("mask preserves UTF-8"),
                comment,
            }
        })
        .collect()
}

fn sensitive_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["password", "secret", "token", "api_key", "secret_key"]
        .iter()
        .any(|suffix| name == *suffix || name.ends_with(&format!("_{suffix}")))
}

fn assignment(line: &SourceLine<'_>) -> Option<(String, usize)> {
    let position = line.code.find('=')?;
    let bytes = line.code.as_bytes();
    if position > 0 && matches!(bytes[position - 1], b'=' | b'!' | b'<' | b'>')
        || bytes.get(position + 1) == Some(&b'=')
    {
        return None;
    }
    let lhs = line.code[..position].trim();
    if lhs.contains(['(', ')', '[', ']', ',']) {
        return None;
    }
    let name = lhs
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .rfind(|part| !part.is_empty())?;
    Some((name.to_string(), position))
}

fn assigned_literal(line: &SourceLine<'_>, position: usize, language: &str) -> Option<String> {
    let value = line.original[position + 1..].trim_start();
    let value = if let Some(quote) = value
        .chars()
        .next()
        .filter(|quote| *quote == '\'' || *quote == '"')
    {
        let tail = &value[quote.len_utf8()..];
        tail.split_once(quote)?.0
    } else if language == "env" {
        value.split('#').next()?.trim()
    } else {
        return None;
    };
    let lower = value.to_ascii_lowercase();
    let placeholders = [
        "example",
        "fictional",
        "placeholder",
        "replace",
        "redact",
        "changeme",
        "your_",
        "dummy",
        "sample",
        "fake",
        "test",
        "<",
        ">",
        "*",
    ];
    if value.len() < 12 || placeholders.iter().any(|word| lower.contains(word)) {
        return None;
    }
    Some(value.to_string())
}

fn has_dynamic_concat(line: &SourceLine<'_>) -> bool {
    for (position, byte) in line.code.bytes().enumerate() {
        if byte != b'+' {
            continue;
        }
        let left = line.original[..position].trim_end();
        let right = line.original[position + 1..].trim_start();
        let left_quote = left.ends_with(['\'', '"', '`']);
        let right_quote = right.starts_with(['\'', '"', '`']);
        let left_variable = left.chars().next_back().is_some_and(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == ')'
        });
        let right_variable = right.chars().next().is_some_and(|character| {
            character.is_ascii_alphabetic() || character == '_' || character == '$'
        });
        if (left_quote && right_variable) || (left_variable && right_quote) {
            return true;
        }
    }
    false
}

fn has_sql_query(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    (lower.contains("select ") && lower.contains(" from "))
        || (lower.contains("insert ") && lower.contains(" into "))
        || (lower.contains("update ") && lower.contains(" set "))
        || (lower.contains("delete ") && lower.contains(" from "))
}

fn contains_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pattern| text.contains(pattern))
}

fn python_empty_handler(lines: &[SourceLine<'_>], index: usize) -> bool {
    let line = &lines[index];
    let indentation = line.original.len() - line.original.trim_start().len();
    let mut body = lines
        .iter()
        .skip(index + 1)
        .filter(|next| !next.code.trim().is_empty());
    let Some(first) = body.next() else {
        return false;
    };
    let first_indentation = first.original.len() - first.original.trim_start().len();
    first.code.trim() == "pass"
        && first_indentation > indentation
        && body.next().is_none_or(|next| {
            next.original.len() - next.original.trim_start().len() <= indentation
        })
}

fn dynamic_format(line: &SourceLine<'_>) -> bool {
    line.code
        .split_once(".format(")
        .is_some_and(|(_, arguments)| {
            arguments.trim_start().starts_with(|character: char| {
                character.is_ascii_alphabetic() || character == '_' || character == '$'
            })
        })
}

fn interpolated_template(language: &str, line: &SourceLine<'_>) -> bool {
    matches!(language, "javascript" | "typescript")
        && line.original.contains('`')
        && line.original.contains("${")
}

fn language_for<'a>(path: &str, language: Option<&'a str>) -> &'a str {
    if Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == ".env" || name.starts_with(".env."))
    {
        return "env";
    }
    let extension = Path::new(path).extension().and_then(|ext| ext.to_str());
    match language.or(extension).unwrap_or("") {
        "rs" | "rust" => "rust",
        "py" | "python" => "python",
        "js" | "jsx" | "javascript" => "javascript",
        "ts" | "tsx" | "typescript" => "typescript",
        "java" => "java",
        "go" => "go",
        "php" => "php",
        "rb" | "ruby" => "ruby",
        "sh" | "bash" | "shell" => "shell",
        "toml" => "toml",
        _ => "unknown",
    }
}

pub fn registered_rule_names() -> Vec<&'static str> {
    RULE_REGISTRY.iter().map(|rule| rule.name).collect()
}

pub fn rule_specs() -> &'static [RuleSpec] {
    RULE_REGISTRY
}

pub fn analyze_registered_rules(path: &str, language: Option<&str>, content: &str) -> Vec<Finding> {
    let language = language_for(path, language);
    if language == "unknown" {
        return Vec::new();
    }
    let lines = source_lines(language, content);
    let mut matches = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        let code = line.code.trim();
        let lower_code = code.to_ascii_lowercase();
        if let Some(position) = line.comment {
            let comment = line.original[position..]
                .trim_start_matches(['#', '/'])
                .trim_start();
            if comment.strip_prefix("TODO").is_some_and(|tail| {
                tail.is_empty()
                    || tail.starts_with(|character: char| {
                        character.is_whitespace() || character == ':' || character == '('
                    })
            }) {
                push(
                    &mut matches,
                    "todo-comment",
                    "TODO marker in source comment",
                    number,
                );
            }
        }
        if language == "rust"
            && (contains_any(
                code,
                &[
                    "unsafe {",
                    "unsafe{",
                    "unsafe fn ",
                    "unsafe impl ",
                    "unsafe trait ",
                ],
            ))
        {
            push(
                &mut matches,
                "unsafe-usage",
                "Rust unsafe construct",
                number,
            );
        }
        if let Some((name, position)) = assignment(line) {
            if sensitive_name(&name) && assigned_literal(line, position, language).is_some() {
                push(
                    &mut matches,
                    "hardcoded-value",
                    "Credential assigned a literal value",
                    number,
                );
            }
            if sensitive_name(&name)
                && contains_any(
                    &lower_code,
                    &[
                        "random.random(",
                        "random.choice(",
                        "math.random(",
                        "new random(",
                    ],
                )
            {
                push(
                    &mut matches,
                    "insecure-random",
                    "Credential uses non-cryptographic randomness",
                    number,
                );
            }
        }
        if (language == "python" && code.starts_with("from ") && code.ends_with(" import *"))
            || (language == "java" && code.starts_with("import ") && code.ends_with(".*;"))
        {
            push(
                &mut matches,
                "wildcard-import",
                "Wildcard import detected",
                number,
            );
        }
        let python_handler = language == "python"
            && (code == "except:" || code.starts_with("except "))
            && code.ends_with(':')
            && python_empty_handler(&lines, index);
        let brace_handler = matches!(language, "javascript" | "typescript" | "java")
            && (code.starts_with("catch") || code.contains(" catch"))
            && (code.contains("{}")
                || code.contains("{ }")
                || code.ends_with('{')
                    && lines
                        .iter()
                        .skip(index + 1)
                        .find(|next| !next.code.trim().is_empty())
                        .is_some_and(|next| next.code.trim().starts_with('}')));
        if python_handler || brace_handler {
            push(
                &mut matches,
                "empty-error-handler",
                "Exception handler suppresses the error",
                number,
            );
        }
        let weak_hash =
            contains_any(
                &lower_code,
                &[
                    "hashlib.md5(",
                    "hashlib.sha1(",
                    "md5::new(",
                    "md5::compute(",
                    "sha1::new(",
                    "md5.new(",
                    "sha1.new(",
                    "digest::md5",
                    "digest::sha1",
                ],
            ) || contains_any(&lower_code, &["createhash(", "messagedigest.getinstance("])
                && contains_any(
                    &line.original.to_ascii_lowercase(),
                    &[
                        "'md5'",
                        "\"md5\"",
                        "'sha1'",
                        "\"sha1\"",
                        "'sha-1'",
                        "\"sha-1\"",
                    ],
                );
        if weak_hash {
            push(
                &mut matches,
                "weak-hash-usage",
                "MD5 or SHA-1 hash API call",
                number,
            );
        }
        let shell_call = match language {
            "python" => {
                code.contains("os.system(")
                    || contains_any(
                        code,
                        &["subprocess.run(", "subprocess.call(", "subprocess.Popen("],
                    ) && lower_code
                        .chars()
                        .filter(|character| !character.is_whitespace())
                        .collect::<String>()
                        .contains("shell=true")
            }
            "javascript" | "typescript" => contains_any(code, &["exec(", "execSync("]),
            "java" => code.contains(".exec("),
            "go" => code.contains("exec.Command("),
            "ruby" => contains_any(code, &["system(", "Open3.capture"]),
            "php" => contains_any(code, &["shell_exec(", "exec(", "system(", "passthru("]),
            _ => false,
        };
        if shell_call
            && (has_dynamic_concat(line)
                || dynamic_format(line)
                || interpolated_template(language, line))
        {
            push(
                &mut matches,
                "shell-command-concatenation",
                "Shell command is assembled dynamically",
                number,
            );
        }
        let sql_context = contains_any(&lower_code, &["execute(", "query("])
            || assignment(line).is_some_and(|(name, _)| {
                let name = name.to_ascii_lowercase();
                name.contains("query") || name.contains("sql") || name.contains("statement")
            });
        if has_sql_query(line.original)
            && sql_context
            && (has_dynamic_concat(line)
                || dynamic_format(line)
                || interpolated_template(language, line))
        {
            push(
                &mut matches,
                "sql-string-concatenation",
                "SQL query is assembled dynamically",
                number,
            );
        }
        let deserialize = match language {
            "python" => {
                contains_any(code, &["pickle.loads(", "pickle.load("])
                    || code.contains("yaml.load(") && !code.contains("SafeLoader")
            }
            "javascript" | "typescript" => {
                code.contains("deserialize(") && lower_code.contains("user")
            }
            "java" => code.contains("new ObjectInputStream(") || code.contains("new XMLDecoder("),
            "php" => contains_any(code, &["unserialize(", "yaml_parse("]),
            "ruby" => contains_any(code, &["Marshal.load(", "YAML.load("]),
            _ => false,
        };
        if deserialize {
            push(
                &mut matches,
                "dangerous-deserialization",
                "Unsafe deserialization API call",
                number,
            );
        }
    }
    matches
}
