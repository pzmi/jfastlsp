# jfl-lsp: the LSP-only Claude Code plugin

Starts `jfl lsp`, jfastlsp's language server, for the `.java` files of a Claude Code session in a
terminal or IDE. Claude then gets jfl's diagnostics after its edits and navigates by symbol
through Claude Code's `LSP` tool: definition, references (`exact` first, then `possible`), hover
(with jfl's completeness status line), document symbols, workspace symbols (when the client's
`initialize` names a workspace root), implementations.

The plugin is configuration only: it does not install `jfl`. Put the `jfl` binary on the `PATH`
of the shell you start `claude` from (`which jfl`).

## Requirements

- **Claude Code v2.1.288 or later**: the entry sets `requestTimeout`, which the plugins reference
  says needs v2.1.288; the other keys it sets (`command`, `args`, `extensionToLanguage`,
  `startupTimeout`, `diagnostics`) carry no version note there. An older Claude Code may refuse
  the entry. Checked against the plugin manifest reference on 2026-12-21
  (`doc/plugins.md`, "The plugin's keys").
- Terminal or IDE sessions: in cloud sessions Claude Code starts no plugin language server.
- `jfl` on the `PATH`.

## Install for one session

```bash
claude --plugin-dir /path/to/jfastlsp/plugin/lsp
```

## What it sets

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

- Only `.java`, the extensions jfl indexes (a test keeps the two equal). A client that attaches
  jfl to other file types gets one `not-indexed` information diagnostic per such document.
- No `initializationOptions`. `referencesMode` and `referencesLimit` are left to jfl's defaults,
  which are not settled yet; to choose one, copy the entry and add, for example,
  `"initializationOptions": {"referencesMode": "exact"}` (`doc/plugins.md`).

## With `jdtls-lsp`

Both plugins claim `.java`, and Claude Code gives each extension one server: the first
registered serves `.java` and the other is not used for it (the `/plugin` **Errors** tab says
`LSP server "<name>" is not used for .java files`). Enable only one of them in a project.
`doc/plugins.md` says how this was checked.
