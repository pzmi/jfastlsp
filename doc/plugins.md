# Plugins: how Claude Code runs `jfl lsp`

What the Claude Code client does with the LSP plugin's server, as far as it bears on what jfl
sends. LSP-05 adds the plugin, its `.lsp.json`, the key-list test, the minimum Claude Code
version and the coexistence with `jdtls-lsp`; this page starts with LSP-07's part: long
`textDocument/references` lists.

## Long references lists (LSP-07)

### What jfl sends

- `textDocument/references` sends every `exact` location, then, in `superset` mode, the
  `possible` ones nearest the asked position first: the asked file, the other files of its
  package, the files importing the target's declaring type, then the rest, each group in file
  order (`fixtures/lsp/references-proximity.jsonl`).
- `initializationOptions.referencesLimit` (a positive integer; opt-in, no default) caps the
  `possible` locations sent; `exact` is never cut. A cut is said twice: a `window/showMessage`
  warning before the result, and, in `superset` mode, hover's reference counts on the
  declaration, which say that references may cut them when the `possible` count is above the
  limit ("may": hover counts candidates the references query reads and can drop)
  (`fixtures/lsp/references-limit.jsonl`). Anything but a positive integer is no limit
  (`translate::tests::should_read_the_references_limit_only_when_it_is_a_positive_integer`).
- LSP-05's plugin, not built yet, will set neither `referencesMode` nor `referencesLimit`
  (LSP-05's card): both are provisional until DEC-06, and a user who wants them names them in the
  plugin entry's `initializationOptions`.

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
| Does a large result break the connection? | Not at jfl's sizes. Claude Code accepts message headers up to 64 KiB and bodies up to 32 MiB, and disconnects a server that sends more (counted as a crash). The largest `superset` result measured on small is 363 KB (`doc/bench/README.md`); jfl's own frame limit is 16 MiB (plan §2.5). | The plugins reference ("LSP servers", read 2026-12-21). |
| Does the LSP tool truncate a `findReferences` result before the agent reads it, and at what size? | **Not documented.** The tools reference describes the LSP tool's operations but no size limit for its results; the documented limits are the Bash tool's (about 30,000 characters inline, then a file and a 2,000-character preview). This environment's Claude Code persisted another tool's 90.7 KB result to a file with a 2,000-character preview, so a generic large-result path exists; whether the LSP tool takes it, and at what size, is unknown. | The tools reference (read 2026-12-21); one observation of another tool in this sandbox. **Owner-side check below.** |
| In what form does the agent read the list? | Probably text grouped by file, not LSP's JSON: the 2.1.353 binary holds the strings of a `findReferences` formatter (`Found 1 reference:`, `references across`, a filter for locations with no URI). The bytes `doc/bench/README.md` reports are LSP's JSON and so an upper bound on what the agent pays. | Static reading of the strings in the installed Claude Code 2.1.353 binary; not run. **Owner-side check below.** |
| Is `window/showMessage` shown to the agent or the user? | **Probably not.** The 2.1.353 binary contains `textDocument/references`, `publishDiagnostics` and `initializationOptions` but no `window/showMessage` (nor `window/logMessage`) string, which suggests no handler: a JSON-RPC client drops a notification it has none for. jfl therefore also says a cut in hover's counts, which the agent does read. | Static reading of the binary's strings; not run. **Owner-side check below.** |

### Owner-side check (needs a real Claude Code session)

Not run from the sandbox: Claude Code starts no plugin language server in cloud sessions. On the
owner's machine, with the LSP plugin (LSP-05) on the small corpus (junit-framework):

1. In the plugin entry set `"initializationOptions": {"referencesMode": "superset"}`. Ask the
   agent for the references of a widely used method (one of `just bench-queries small`'s common
   names; 150 to 1,500 locations, 36 to 363 KB as LSP JSON). Record whether the result reaches the
   agent whole, inline or as a saved file with a preview, and its size in characters
   (`ctrl+o` shows the tool result).
2. Add `"referencesLimit": 25` and ask again. Record whether the `window/showMessage` warning
   ("jfl: textDocument/references sent … nearest of … possible locations …") appears anywhere:
   the transcript, the agent's context, the `--debug` log.
3. Ask for hover on the same declaration and confirm the counts line carries
   "(textDocument/references may cut them: it sends at most 25 possible, nearest first:
   referencesLimit)".
4. Write the three answers into the table above, with the Claude Code version, and tick LSP-07's
   (owner) item. LSP-06's (owner) E0 rerun measures the three modes on the agent's tasks.
