//! The LSP plugin's files (`plugin/lsp/`, LSP-05, plan §2.6) against Claude Code's plugins
//! reference and the language registry (ver §2: a golden shape check of committed files, at the
//! integration location).
//!
//! Claude Code reads each `.lsp.json` server config as a strict object: a key its reference does
//! not list fails the config and the plugin's servers do not load. `claude plugin validate`
//! checks a server declared inline in `plugin.json` but not `.lsp.json` (observed with Claude
//! Code 2.1.353, `doc/plugins.md`), so this test is what holds the file to the documented keys.
//! It lives in `jfl-composition`, the crate that may name both `jfl-application`'s registry and
//! the daemon's languages, and reads the files at compile time.

use jfl_adapter_lsp::translate::DEFAULT_REFERENCES_LIMIT;
use jfl_application::INDEXED_LANGUAGES;
use jfl_domain::{Language, NotCovered};
use serde_json::{Map, Value};

const LSP_JSON: &str = include_str!("../../../plugin/lsp/.lsp.json");
const MANIFEST: &str = include_str!("../../../plugin/lsp/.claude-plugin/plugin.json");
const LSP_JSON_UNKNOWN_KEY: &str = include_str!("fixtures/plugin/lsp-unknown-key.json");
const MANIFEST_UNKNOWN_FIELD: &str = include_str!("fixtures/plugin/manifest-unknown-field.json");
const SKILL: &str = include_str!("../../../plugin/lsp/skills/navigate/SKILL.md");
const CLI_MANIFEST: &str = include_str!("../../jfl-cli/Cargo.toml");
const CLI_MAIN: &str = include_str!("../../jfl-cli/src/main.rs");

/// The keys of an LSP server config, from the `lspServers` table of Claude Code's plugin
/// manifest reference (code.claude.com/docs/en/plugins/manifest-reference, read 2026-12-21),
/// cross-checked against the config schema of the Claude Code 2.1.353 build (`doc/plugins.md`,
/// which gives the version notes of the keys the plugin sets). A key is added here only once
/// that table lists it.
const DOCUMENTED_SERVER_KEYS: [&str; 14] = [
    "command",
    "extensionToLanguage",
    "args",
    "transport",
    "env",
    "initializationOptions",
    "settings",
    "workspaceFolder",
    "startupTimeout",
    "shutdownTimeout",
    "requestTimeout",
    "restartOnCrash",
    "maxRestarts",
    "diagnostics",
];

/// The server config keys the reference marks required.
const REQUIRED_SERVER_KEYS: [&str; 2] = ["command", "extensionToLanguage"];

/// The top-level fields of `plugin.json` the jfl plugins may use: a subset of the reference's
/// Fields table (read 2026-12-21). Claude Code strips any other top-level field, and
/// `claude plugin validate --strict` fails on it.
const MANIFEST_FIELDS: [&str; 8] = [
    "name",
    "version",
    "description",
    "author",
    "homepage",
    "repository",
    "license",
    "keywords",
];

/// The `initializationOptions` the plugin leaves out (ADR 0040): their defaults are the server's,
/// the same for every client, so a copy here could only drift from them. A user who wants another
/// value names it in their own copy of the entry.
const SERVER_DEFAULTED_OPTIONS: [&str; 2] = ["referencesMode", "referencesLimit"];

/// The LSP language identifier of each indexed language (LSP 3.17's `TextDocumentItem` table). An
/// exhaustive `match`, so a new [`Language`] fails to compile here until its id is chosen.
fn lsp_language_id(language: Language) -> &'static str {
    match language {
        Language::Java => "java",
    }
}

/// Every way an `.lsp.json` document breaks the reference's rules, one line each; empty when it
/// keeps them.
fn lsp_json_violations(text: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let Ok(Value::Object(servers)) = serde_json::from_str::<Value>(text) else {
        return vec!["the file is not a JSON object of server name to config".to_owned()];
    };
    if servers.is_empty() {
        violations.push("the file declares no server".to_owned());
    }
    for (name, config) in &servers {
        let Value::Object(config) = config else {
            violations.push(format!("server `{name}` is not an object"));
            continue;
        };
        for key in config.keys() {
            if !DOCUMENTED_SERVER_KEYS.contains(&key.as_str()) {
                violations.push(format!("server `{name}` has the undocumented key `{key}`"));
            }
        }
        for key in REQUIRED_SERVER_KEYS {
            if !config.contains_key(key) {
                violations.push(format!("server `{name}` lacks the required key `{key}`"));
            }
        }
        violations.extend(
            server_value_violations(config)
                .into_iter()
                .map(|v| format!("server `{name}`: {v}")),
        );
    }
    violations
}

/// The value shapes the reference states for the keys jfl's plugins use.
fn server_value_violations(config: &Map<String, Value>) -> Vec<String> {
    let mut violations = Vec::new();
    if let Some(command) = config.get("command") {
        match command.as_str() {
            Some(c) if !c.is_empty() && (c.starts_with('/') || !c.contains(' ')) => {}
            _ => violations.push("`command` is not one word or an absolute path".to_owned()),
        }
    }
    if let Some(args) = config.get("args")
        && !args
            .as_array()
            .is_some_and(|args| args.iter().all(Value::is_string))
    {
        violations.push("`args` is not an array of strings".to_owned());
    }
    if let Some(map) = config.get("extensionToLanguage") {
        match map.as_object() {
            Some(map) if !map.is_empty() => {
                for (extension, language) in map {
                    if !extension.starts_with('.') || !language.is_string() {
                        violations.push(format!(
                            "`extensionToLanguage` maps `{extension}` badly (a dotted extension to a language id)"
                        ));
                    }
                }
            }
            _ => violations.push("`extensionToLanguage` is not a non-empty object".to_owned()),
        }
    }
    for key in ["startupTimeout", "shutdownTimeout", "requestTimeout"] {
        if let Some(value) = config.get(key)
            && !value.as_u64().is_some_and(|ms| ms > 0)
        {
            violations.push(format!("`{key}` is not a positive integer"));
        }
    }
    for key in ["diagnostics", "restartOnCrash"] {
        if let Some(value) = config.get(key)
            && !value.is_boolean()
        {
            violations.push(format!("`{key}` is not a boolean"));
        }
    }
    violations
}

/// The top-level fields of a `plugin.json` outside [`MANIFEST_FIELDS`], and a missing `name`.
fn manifest_violations(text: &str) -> Vec<String> {
    let Ok(Value::Object(manifest)) = serde_json::from_str::<Value>(text) else {
        return vec!["the manifest is not a JSON object".to_owned()];
    };
    let mut violations: Vec<String> = manifest
        .keys()
        .filter(|key| !MANIFEST_FIELDS.contains(&key.as_str()))
        .map(|key| format!("the manifest has the field `{key}`, which jfl's plugins do not use"))
        .collect();
    if !manifest.get("name").is_some_and(Value::is_string) {
        violations.push("the manifest has no `name`".to_owned());
    }
    violations
}

/// The plugin's `jfl` server config; `None` when the file has none.
fn jfl_server() -> Option<Map<String, Value>> {
    let servers: Map<String, Value> = serde_json::from_str(LSP_JSON).ok()?;
    servers.get("jfl")?.as_object().cloned()
}

#[test]
fn should_use_only_documented_keys_when_the_lsp_plugin_s_lsp_json_is_read() {
    // given
    let text = LSP_JSON;

    // when
    let violations = lsp_json_violations(text);

    // then
    assert_eq!(violations, Vec::<String>::new());
}

#[test]
fn should_report_the_key_when_an_lsp_json_has_an_undocumented_one() {
    // given: the plugin's entry with `referencesMode` beside the documented keys, where Claude
    // Code would refuse it (it belongs inside `initializationOptions`)
    let text = LSP_JSON_UNKNOWN_KEY;

    // when
    let violations = lsp_json_violations(text);

    // then
    assert_eq!(
        violations,
        vec!["server `jfl` has the undocumented key `referencesMode`".to_owned()]
    );
}

#[test]
fn should_report_each_broken_value_when_an_lsp_json_breaks_the_documented_shapes() {
    // given
    let text = r#"{"jfl": {"command": "jfl lsp", "args": "lsp",
        "extensionToLanguage": {"java": "java"}, "requestTimeout": 0, "diagnostics": "yes"}}"#;

    // when
    let violations = lsp_json_violations(text);

    // then
    assert_eq!(
        violations,
        vec![
            "server `jfl`: `command` is not one word or an absolute path".to_owned(),
            "server `jfl`: `args` is not an array of strings".to_owned(),
            "server `jfl`: `extensionToLanguage` maps `java` badly (a dotted extension to a language id)".to_owned(),
            "server `jfl`: `requestTimeout` is not a positive integer".to_owned(),
            "server `jfl`: `diagnostics` is not a boolean".to_owned(),
        ]
    );
}

#[test]
fn should_report_the_missing_keys_when_an_lsp_json_server_lacks_the_required_ones() {
    // given
    let text = r#"{"jfl": {"args": ["lsp"]}}"#;

    // when
    let violations = lsp_json_violations(text);

    // then
    assert_eq!(
        violations,
        vec![
            "server `jfl` lacks the required key `command`".to_owned(),
            "server `jfl` lacks the required key `extensionToLanguage`".to_owned(),
        ]
    );
}

#[test]
fn should_map_exactly_the_indexed_extensions_when_the_lsp_plugin_attaches_jfl() {
    // given: what the registry indexes, each extension with its language's LSP id
    let mut indexed: Vec<(String, String)> = INDEXED_LANGUAGES
        .iter()
        .flat_map(|indexed| {
            indexed.extensions.iter().map(move |extension| {
                (
                    (*extension).to_owned(),
                    lsp_language_id(indexed.language).to_owned(),
                )
            })
        })
        .collect();
    indexed.sort();

    // when
    let mut mapped: Vec<(String, String)> = jfl_server()
        .unwrap()
        .get("extensionToLanguage")
        .unwrap()
        .as_object()
        .unwrap()
        .iter()
        .map(|(extension, language)| (extension.clone(), language.as_str().unwrap().to_owned()))
        .collect();
    mapped.sort();

    // then
    assert_eq!(mapped, indexed);
}

#[test]
fn should_leave_the_references_options_to_the_server_when_the_lsp_plugin_starts_jfl() {
    // given
    let server = jfl_server().unwrap();

    // when
    let set: Vec<&str> = SERVER_DEFAULTED_OPTIONS
        .into_iter()
        .filter(|option| {
            ["initializationOptions", "settings"].iter().any(|key| {
                server
                    .get(*key)
                    .and_then(Value::as_object)
                    .is_some_and(|options| options.contains_key(*option))
            })
        })
        .collect();

    // then
    assert_eq!(set, Vec::<&str>::new());
}

#[test]
fn should_describe_itself_within_the_listing_s_cap_when_the_lsp_plugin_s_skill_is_read() {
    // given: the frontmatter, the only part Claude Code puts in context before the skill is used
    let (frontmatter, body) = SKILL
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .unwrap();

    // when
    let fields: Vec<(&str, &str)> = frontmatter
        .lines()
        .map(|line| line.split_once(": ").unwrap())
        .collect();

    // then: one field, one line, under the documented 1,536 characters
    assert_eq!(fields.len(), 1);
    assert!(
        fields
            .iter()
            .all(|(key, value)| *key == "description" && value.chars().count() <= 1536)
    );
    assert!(!body.trim().is_empty());
}

/// The words are hover's: `fixtures/lsp/definition-likely.jsonl` has them beside the definitions.
#[test]
fn should_say_hover_tells_a_likely_definition_when_the_lsp_plugin_s_skill_guides_an_agent() {
    // given
    const LIKELY: &str = include_str!("../../../fixtures/lsp/definition-likely.jsonl");

    // when
    let said = |words: &str| SKILL.contains(words) && LIKELY.contains(words);

    // then
    assert!(SKILL.contains("**A definition can be a likely one, not proved:**"));
    assert!(said("`likely, not proved"));
}

#[test]
fn should_say_the_words_of_every_premise_when_the_lsp_plugin_s_skill_guides_an_agent() {
    // given: what of each premise the skill quotes
    use jfl_domain::Premise;
    let quoted = [
        (Premise::StandardLayout, "standard source layout"),
        (Premise::WrittenClasses, "classes as written"),
        (Premise::OneBuild, "another build of this worktree"),
        (Premise::JdkMembers, "Enum"),
        (Premise::Resources, "resources"),
        (Premise::GradleApi, "Gradle's own API"),
        (Premise::UnreadJars, "a JAR that was not read"),
        (Premise::AwaitedJars, "ask again shortly"),
        (
            Premise::NoCopy,
            "a published copy of this class is on this machine",
        ),
        (Premise::BrokenFile, "layout of a file with a syntax error"),
    ];
    for (premise, words) in quoted {
        // when
        let said = [SKILL, premise.text()].map(|text| text.contains(words));
        // then
        assert_eq!(said, [true, true], "{words}");
    }
}

#[test]
fn should_quote_what_hover_says_of_the_build_when_the_lsp_plugin_s_skill_guides_an_agent() {
    // given: the reason of a target that the build's model confirmed, and hover's line where one could
    const TO_CONFIRM: &str =
        include_str!("../../jfl-protocol/tests/fixtures/v1/jfl.hover.response.to_confirm.json");
    let reason = jfl_domain::IncompleteReason::TargetByModel(jfl_domain::Premise::StandardLayout);

    // when
    let quoted = |words: &str| SKILL.contains(&format!("**`{words}`**"));

    // then
    let by_model = "target known by the current model of the build";
    assert!(quoted(by_model) && reason.to_string().starts_with(by_model));
    let line = "The build can confirm it";
    assert!(quoted(line) && TO_CONFIRM.contains(line));
}

#[test]
fn should_state_the_server_s_default_limit_when_the_lsp_plugin_s_skill_guides_an_agent() {
    // given
    let limit = DEFAULT_REFERENCES_LIMIT.unwrap().get();

    // when
    let stated = SKILL.contains(&format!("at most the {limit} nearest"));

    // then
    assert!(
        stated,
        "the skill does not say `at most the {limit} nearest`"
    );
}

#[test]
fn should_quote_the_statement_on_generated_code_when_the_lsp_plugin_s_skill_guides_an_agent() {
    // given: what hover writes after the counts, up to its number
    let statement = NotCovered::GeneratedCode { files: 1 }.to_string();
    let (words, _) = statement.split_once(" (").unwrap();

    // when
    let quoted = SKILL.contains(&format!("**`{words}`**"));

    // then
    assert!(quoted, "the skill does not quote `{words}`");
}

#[test]
fn should_use_only_the_listed_fields_when_the_lsp_plugin_s_manifest_is_read() {
    // given
    let text = MANIFEST;

    // when
    let violations = manifest_violations(text);

    // then
    assert_eq!(violations, Vec::<String>::new());
}

#[test]
fn should_report_the_field_when_a_manifest_has_an_unlisted_one() {
    // given
    let text = MANIFEST_UNKNOWN_FIELD;

    // when
    let violations = manifest_violations(text);

    // then
    assert_eq!(
        violations,
        vec![
            "the manifest has the field `languageServer`, which jfl's plugins do not use"
                .to_owned()
        ]
    );
}

#[test]
fn should_start_the_cli_s_lsp_subcommand_when_the_lsp_plugin_runs_its_command() {
    // given: the binary's name in jfl-cli's manifest and the subcommand its `main` dispatches
    let server = jfl_server().unwrap();
    let bin_named_jfl = CLI_MANIFEST.contains("[[bin]]\nname = \"jfl\"\n");
    let dispatches_lsp = CLI_MAIN.contains("if command == \"lsp\" =>");

    // when
    let command = server.get("command").and_then(Value::as_str);
    let args = server.get("args").cloned();

    // then: a rename of either breaks this test, not the installed plugin
    assert!(bin_named_jfl && dispatches_lsp);
    assert_eq!(command, Some("jfl"));
    assert_eq!(args, Some(serde_json::json!(["lsp"])));
}
