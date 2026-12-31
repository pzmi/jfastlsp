# Plugins: how Claude Code runs `jfl lsp`

The LSP plugin (`plugin/lsp/`, LSP-05), the keys its `.lsp.json` may use, the Claude Code
version they need, its coexistence with `jdtls-lsp`, and what the Claude Code client does with
the server's answers, as far as it bears on what jfl sends (LSP-07: long
`textDocument/references` lists), and the skill that tells an agent how to read them. The CLI plugin (IDX-14) carries the same `.lsp.json` entry.

## The LSP plugin (LSP-05)

`plugin/lsp/` holds `.claude-plugin/plugin.json` (the manifest: name `jfl-lsp`, version,
description, author, links, licence), `.lsp.json` (plan §2.6's entry, below),
`skills/navigate/SKILL.md` (guidance for the agent, below) and a `README.md` for the person
installing it. There is no `bin/`: claude.ai and Cowork refuse a plugin with a
top-level `bin/` (plan §2.6), and the plugin does not install `jfl`, which must be on the `PATH`
of the shell that starts `claude`. Load it for one session with
`claude --plugin-dir plugin/lsp`.

```json
{
  "jfl": {
    "command": "jfl",
    "args": ["lsp"],
    "extensionToLanguage": { ".java": "java" },
    "startupTimeout": 5000,
    "requestTimeout": 10000,
    "diagnostics": true
  }
}
```

### The plugin's keys, checked against the reference

Claude Code's plugin manifest reference
(`code.claude.com/docs/en/plugins/manifest-reference`, its `lspServers` section; the page
`plugins-reference` now redirects there), read 2026-12-21, lists fourteen keys for a server config,
"a strict object": `command` and `extensionToLanguage` (required), `args`, `transport`, `env`,
`initializationOptions`, `settings`, `workspaceFolder`, `startupTimeout`, `shutdownTimeout`,
`requestTimeout`, `restartOnCrash`, `maxRestarts` and `diagnostics`. An unknown key fails the
config and the plugin's servers do not load. The plugin uses six of them:

| Key | The reference says | The plugin sets | Version note in the reference |
|:--|:--|:--|:--|
| `command` | the server binary; no spaces unless it starts with `/` | `jfl`, from the `PATH` | none |
| `args` | arguments passed to the server | `["lsp"]` | none |
| `extensionToLanguage` | extension (with its dot) to LSP language id, at least one | `{".java": "java"}` | none |
| `startupTimeout` | ms to wait for the answer to `initialize`; a server that exceeds it is stopped | 5000: `initialize` never waits on the daemon (plan §2.5) and answers in about 4 ms (`doc/bench/README.md`, `jfl lsp` end to end) | none |
| `requestTimeout` | ms to wait for any request's answer; default 60000 | 10000 | **v2.1.288 or later** |
| `diagnostics` | push diagnostics into context after edits; default `true` | `true` | none |

**Minimum Claude Code version: v2.1.288**, for `requestTimeout`; no other key the plugin sets has
a version note, and `shutdownTimeout`'s note (its default from v2.1.333) concerns a key the
plugin does not set. Re-checked 2026-12-21 against the page above. The plugin's manifest uses
`name`, `version`, `description`, `author`, `homepage`, `repository`, `license` and `keywords`,
which the same page's Fields table lists with no version note. The manifest's `engines` field
(`{"claude-code": ">=2.1.288"}`) was considered and left out: the reference says Claude Code
enforces it only from v2.1.323, and v2.0.15 through v2.1.75 reject a manifest that has it, so it
would refuse old clients without checking the versions between; the README states the minimum
instead.

**The two timeouts against measurements.** `just bench jfl-lsp small`, 2026-12-21, this sandbox
(Intel Xeon @ 2.30 GHz, 4 vCPU, another lane building beside it), release build: `initialize`
4.5 ms cold and warm (`startupTimeout` 5000 leaves three orders of magnitude), the first
definition from a fresh state directory 79 ms, definition p50 0.80 ms and p95 1.49 ms, a breaking
`didChange` to `publishDiagnostics` p50 0.89 ms, p95 3.6 ms, largest file 18 ms. The slowest
request measured so far is a request queued behind a cold open's settle, which takes 2.45 s on
medium (`doc/bench/README.md`, IDX-19); references to a common name are p95 105 ms warm on medium.
On large a hover asked behind a cold open's settle took at most 0.54 s (LSP-06, in the sandbox), far under
`requestTimeout`'s 10 s; only hover was timed there (`doc/eval/m1.md`).

**What holds the file to these keys.** `crates/jfl-composition/tests/plugin.rs`:
`should_use_only_documented_keys_when_the_lsp_plugin_s_lsp_json_is_read` checks every server of
`.lsp.json` against the fourteen keys, the two required ones and the value shapes the reference
states, and `should_report_the_key_when_an_lsp_json_has_an_undocumented_one` shows it failing on
a fixture with `referencesMode` beside them (`tests/fixtures/plugin/lsp-unknown-key.json`). The
manifest's fields are held the same way. The test is needed because **`claude plugin validate`
does not read `.lsp.json`**: the components page says an invalid `.lsp.json` still passes it, and
Claude Code 2.1.353 in this sandbox passed `--strict` on a copy of the plugin whose `.lsp.json`
had `referencesMode` beside the documented keys ("Provides: not listed, as a file could not be
read"), while it failed the same entry declared inline under `lspServers` in `plugin.json`
(`lspServers.x: Unrecognized key: "referencesMode"`). The same build passed
`claude plugin validate --strict plugin/lsp` on the real plugin, with one plugin-directory
warning (no icon) that does not change the result. Claude Code reports a bad `.lsp.json` only
when it loads the plugin, as `Invalid LSP server config for ".lsp.json"` in the `/plugin`
**Errors** tab. The key descriptions in the 2.1.353 binary's own config schema match the
reference's fourteen keys.

**`extensionToLanguage` is the registry.** Its keys are exactly the extensions of
`jfl_application::INDEXED_LANGUAGES` (`.java` today), each mapped to its language's LSP id
(`should_map_exactly_the_indexed_extensions_when_the_lsp_plugin_attaches_jfl`, whose exhaustive
`match` on `Language` fails to compile until a new language's id is chosen). A client that
attaches jfl to other file types (a user's own entry with `.kt` or `.gradle`, say) gets, by
design, one `not-indexed` information diagnostic per such document, at its start: "this file is
in no indexed language; its syntax was not checked", never Java's syntax errors and never an
empty set that would read as clean (IDX-17 slice 3,
`fixtures/lsp/diagnostics-unindexed-language.jsonl`). jfl reads the language from the file's
name, never from `didOpen`'s `languageId`.

**No `referencesMode`, no `referencesLimit`.** The plugin sets no `initializationOptions` and no
`settings` (`should_leave_the_references_options_to_the_server_when_the_lsp_plugin_starts_jfl`): it relies
on the server's defaults, `superset` with the 50 nearest `possible` (DEC-06, ADR 0040), which
every client gets, so a copy here could only drift from them. A user who wants another value
names it in their own copy of the entry, e.g. `"initializationOptions": {"referencesLimit": 0}`
for every candidate or `{"referencesMode": "exact"}` for the proven hits alone. On the wire the plugin's client sends an
`initialize` without `initializationOptions`, which `fixtures/lsp/references-default-mode.jsonl` and
`references-default-limit.jsonl` pin.

### The guidance for agents (DEC-06)

LSP's references list cannot say which hits are proved or that it was cut, so the plugin tells
the agent how to read it, in a **skill**: `plugin/lsp/skills/navigate/SKILL.md`
(`/jfl-lsp:navigate`). Why a skill: the components page
(`code.claude.com/docs/en/plugins/components`, "Skills", read 2026-12-21) says "To include
instructions in a plugin, write them as a skill. Claude Code doesn't load a `CLAUDE.md` at the
plugin root", and its example plugin carries skills beside an `.lsp.json`; `skills/` is scanned
by default, so the manifest needs no field. The plugin README and an `AGENTS.md` snippet were the
fallback: neither reaches the agent unless someone copies it. A hook could inject the text into
every session, but it would run a command for a few lines of advice.

What reaches the agent, by the skills page (`code.claude.com/docs/en/skills`, read 2026-12-21):
the `description` is listed in context (cut at 1,536 characters, and it can be dropped when the
listing of all skills is over its budget), the body only once the skill is used. So the description carries the essentials by itself (LSP before grep where
the tool exists, lists can be cut or miss sites, hover for the counts, an empty answer proves
nothing). Whether agents follow it is
the field test's to show first, then E0's (EVAL-04).

| The skill says | Pinned by |
|:--|:--|
| references: every proven hit first, then what only the build has to confirm, then by default at most the 50 nearest other candidates | `fixtures/lsp/references-default-limit.jsonl`; the number, `crates/jfl-composition/tests/plugin.rs::should_state_the_server_s_default_limit_when_the_lsp_plugin_s_skill_guides_an_agent` |
| `The build can confirm it` names the command that makes the model; `target known by the current model of the build` beside `exact` | `daemon::models::tests::should_say_how_the_build_can_confirm_only_when_a_model_could`; `crates/jfl-composition/tests/definitions/source_sets.rs`; `plugin.rs::should_quote_what_hover_says_of_the_build_when_the_lsp_plugin_s_skill_guides_an_agent` |
| hover on the declaration gives the counts, what it did not check, after a list that list's numbers, whether those counts are complete, and that the list may be cut | the same transcript; `fixtures/lsp/hover.jsonl`; `translate::tests::should_say_what_was_not_checked_when_hover_counts_other_files`; `translate::tests::should_say_the_list_may_be_cut_when_hover_s_counts_are_complete`, `::should_carry_the_daemon_s_status_line_when_hover_is_translated` |
| `incomplete` says why, and which reasons pass (`for now`) | `translate::tests::should_tell_a_lasting_reason_from_a_passing_one_when_hover_s_counts_are_incomplete`; `fixtures/lsp/hover-other-languages.jsonl` |
| what `complete` covers, and on macOS not a file still held open after a write | plan §4.3; ADR 0041, ADR 0051; `crates/jfl-adapter-fs/src/watch.rs`, `LATE_EVENTS` |
| an error in place of a list says whether to ask again or to search the text | `crates/jfl-composition/tests/lsp.rs::should_say_to_search_the_text_at_once_when_asking_again_would_not_help`; `lsp::tests::should_answer_server_cancelled_saying_why_when_no_time_is_left_to_ask_again` |
| `partly indexed` that lasts: files no list has | plan §2.5, "What a list still leaves unsaid" (LSP-09) |
| `generated code is not searched` below the counts does not mean unused | `crates/jfl-composition/tests/plugin.rs::should_quote_the_statement_on_generated_code_when_the_lsp_plugin_s_skill_guides_an_agent`; `translate::tests::should_say_what_complete_counts_do_not_cover_when_hover_is_translated` (ADR 0043) |
| a list shorter than the counts is not whole | plan §2.5, "A limit of the carrier" (LSP-09) |
| implementations: proven first, and nothing the agent reads says that the list was cut | `fixtures/lsp/implementation.jsonl`; `translate::implementation_message` is a `window/showMessage` (LSP-08, LSP-21) |
| implementations: no list has a subtype in another language or a generated one, and hover's `complete` is not about them | `crates/jfl-composition/tests/definitions/other_languages.rs::should_keep_hover_s_counts_complete_when_only_a_subtype_of_a_subtype_is_in_another_language`; `losses.rs`, `BELOW` (LSP-22) |
| an empty search is of the Java sources here; an outline is of the text | `views::tests::should_refuse_an_empty_search_only_when_a_file_not_searched_writes_the_name`; `crates/jfl-lang-java/tests/queries.rs::should_list_a_document_s_declarations_when_asked_for_its_symbols` (LSP-22) |
| a symbol search: an error is not "none", a hit in a new worktree may have a namesake not found yet, 100 at most | `views::tests::should_never_send_an_empty_search_of_a_view_not_wholly_read_when_whole_is_asked`, `::should_refuse_an_empty_search_only_when_a_file_not_searched_writes_the_name` (LSP-21) |
| without the `LSP` tool, grep | the tools reference: the tool stays inactive in cloud sessions |
| an empty or failed answer is not proof of no usages | plan §2.5: LSP's list carries no completeness (`translate::references`) |

It names no `jfl` command but the language server: the CLI's `jfl refs` does not exist yet
(IDX-13), and IDX-14 adds it to the text.

### Coexistence with `jdtls-lsp`

**They cannot both serve `.java`.** Claude Code gives each file extension one server: "when two
enabled servers claim the same extension, the first registered handles those files and the other
isn't used for them, whether the servers come from one plugin or two", and the `/plugin`
**Errors** tab shows `LSP server "<name>" is not used for <ext> files` (the components page,
"LSP servers", read 2026-12-21). `jdtls-lsp` (the official marketplace's entry, read
2026-12-21: server `jdtls`, `{".java": "java"}`, `startupTimeout` 120000) claims `.java`, as
`jfl-lsp` does. Which one is registered first is not documented. The 2.1.353 binary holds the
message fragments of that rule (`LSP: extension "`, `already handled by "`, `will not be used
for`), so the server that loses serves no `.java` file; nothing merges the two servers' answers.

**What to do:** enable only one of the two in a project (`/plugin` to disable the other, or the
project's `enabledPlugins` setting). Running jdtls beside jfl for other purposes (an editor) is
unaffected: the rule is per Claude Code session.

**How it was checked:** the components and manifest reference pages and the official
marketplace's `marketplace.json`, read 2026-12-21, and the strings of the Claude Code 2.1.353
binary in this sandbox. Not run: Claude Code starts no plugin language server in a cloud session,
and the sandbox has no `jdtls`. Which plugin wins with both enabled is the owner's check below.

### Owner-side checks (LSP-05)

On the owner's machine, Claude Code v2.1.288 or later in a terminal, `jfl` on the `PATH`:

1. `claude --version`, then `claude plugin validate --strict plugin/lsp` from the repository
   root: expect `Validation passed` (a missing-icon plugin-directory warning does not change the
   result). Record the version and tick LSP-05's (owner) item. This does not check `.lsp.json`
   (above), so also do step 2.
2. `claude --debug --plugin-dir plugin/lsp` in a copy of a fixture project or the small corpus;
   ask Claude to open and edit a `.java` file. Expect no `Invalid LSP server config` row in
   `/plugin`'s **Errors** tab, and a `Registered diagnostics handler for` line naming `jfl` in the
   debug log. A diagnostics line after an edit that breaks the file shows that Claude Code
   declares `textDocument.publishDiagnostics` in its `initialize` (LSP-04's open question, left
   to E0; else `jfl lsp` pushes it nothing).
3. With `jdtls-lsp` also installed and enabled, start a session, edit a `.java` file, and record
   which server the **Errors** tab says is not used for `.java` files; then disable one and
   confirm the warning is gone. Write the result in the section above, with the version.

## Long references lists (LSP-07)

### What jfl sends

- `textDocument/references` sends every `exact` location, then, in `superset` mode, those that
  only the build has to confirm (`build_unconfirmed`, ADR 0049), then the other
  `possible` ones nearest the asked position first: the asked file, the other files of its
  package, the files importing the target's declaring type, then the rest, each group in file
  order (`fixtures/lsp/references-proximity.jsonl`).
- `initializationOptions.referencesLimit` caps the `possible` locations sent; `exact` is never
  cut. Absent or invalid is the server's default, 50 (DEC-06,
  `fixtures/lsp/references-default-limit.jsonl`), which neither cuts nor counts those that only the build has to
  confirm; a limit the client names counts them, for it is a cap on every `possible` location. `0` is no limit
  (`references-no-limit.jsonl`); a positive integer is that limit. A cut is said twice: a `window/showMessage`
  warning before the result, and, in `superset` mode, hover's reference counts on the
  declaration, which say that references may cut them when the `possible` count is above the
  limit ("may": hover counts candidates the references query reads and can drop)
  (`fixtures/lsp/references-limit.jsonl`,
  `translate::tests::should_read_the_references_limit_when_the_client_names_a_whole_number`).
- LSP-05's plugin sets neither `referencesMode` nor `referencesLimit` (above): it relies on the
  server's defaults.

### `initializationOptions` is a documented key

Claude Code's plugins reference (the `lspServers` table, read 2026-12-21) lists
`initializationOptions` as an optional key of an LSP server config, "Options sent in the
initialize request"; each server config is a strict object, so an unknown key fails validation
and the plugin does not load. `referencesMode` and `referencesLimit` live inside
`initializationOptions`, whose contents Claude Code passes through, so neither is a key of
`.lsp.json` itself (plan §2.6).

### What the client does with a long list

| Question | Answer | How it was checked |
|:--|:--|:--|
| Does a large result break the connection? | Not at jfl's sizes. Claude Code accepts message headers up to 64 KiB and bodies up to 32 MiB, and disconnects a server that sends more (counted as a crash). The largest `superset` result measured on small, uncut, is 363 KB (`doc/bench/README.md`); jfl's own frame limit is 16 MiB (plan §2.5). | The plugins reference ("LSP servers", read 2026-12-21). |
| Does the LSP tool truncate a `findReferences` result before the agent reads it, and at what size? | **Not documented.** The tools reference describes the LSP tool's operations but no size limit for its results; the documented limits are the Bash tool's (about 30,000 characters inline, then a file and a 2,000-character preview). This environment's Claude Code persisted another tool's 90.7 KB result to a file with a 2,000-character preview, so a generic large-result path exists; whether the LSP tool takes it, and at what size, is unknown. | The tools reference (read 2026-12-21); one observation of another tool in this sandbox. **Owner-side check below.** |
| In what form does the agent read the list? | Probably text grouped by file, not LSP's JSON: the 2.1.353 binary holds the strings of a `findReferences` formatter (`Found 1 reference:`, `references across`, a filter for locations with no URI). The bytes `doc/bench/README.md` reports are LSP's JSON and so an upper bound on what the agent pays. | Static reading of the strings in the installed Claude Code 2.1.353 binary; not run. **Owner-side check below.** |
| Is `window/showMessage` shown to the agent or the user? | **Probably not.** The 2.1.353 binary contains `textDocument/references`, `publishDiagnostics` and `initializationOptions` but no `window/showMessage` (nor `window/logMessage`) string, which suggests no handler: a JSON-RPC client drops a notification it has none for. jfl therefore also says a cut in hover's counts, which the agent does read. | Static reading of the binary's strings; not run. **Owner-side check below.** |
| Does the agent read an error's message? | **Yes, for `hover`**: the first field test (2026-12-23) has the words of one. That it does for `workspaceSymbol`, `documentSymbol` and `goToImplementation` too is **assumed**: they are operations of the same tool. | Observed once, for one operation, with 2.1.357. **Owner-side check below.** |
| Does the client ask again by itself after `ServerCancelled` (-32802)? | **Assumed not.** LSP 3.17 lets a client do so; no documentation of Claude Code's says it does. So the message itself says to ask again or to search the text. | Not checked. |

### Owner-side check (needs a real Claude Code session)

Not run from the sandbox: Claude Code starts no plugin language server in cloud sessions. On the
owner's machine, with the LSP plugin (LSP-05) on the small corpus (junit-framework):

1. In the plugin entry set `"initializationOptions": {"referencesLimit": 0}` (every candidate). Ask the
   agent for the references of a widely used method (one of `just bench-queries small`'s common
   names; 150 to 1,500 locations, 36 to 363 KB as LSP JSON). Record whether the result reaches the
   agent whole, inline or as a saved file with a preview, and its size in characters
   (`ctrl+o` shows the tool result).
2. Set `"referencesLimit": 25` instead and ask again. Record whether the `window/showMessage` warning
   ("jfl: textDocument/references sent … nearest of … possible locations …") appears anywhere:
   the transcript, the agent's context, the `--debug` log.
3. Ask for hover on the same declaration and confirm the counts line carries
   "(textDocument/references may cut them: it sends all it proves exact, and at most 25
   possible, nearest first: referencesLimit)".
4. In a worktree made a moment before, ask `workspaceSymbol` for a name that no file has, in a large repository. Record
   whether the agent reads the error ("the worktree is still being indexed …") and what it does next.
5. Write the four answers into the table above, with the Claude Code version, and tick LSP-07's
   (owner) item. Note the tokens or characters per location the agent reads: DEC-06's
   card says which answers reopen the default. E0 (EVAL-04) measures the arms on the
   agent's tasks.
