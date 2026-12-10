# MCP Server & Agent Plugins

`paperproof` ships a zero-dependency Model Context Protocol (`MCP`) stdio server (`paperproof mcp`) and ready-made manifests for major agent hosts.

## Exposed Read-Only MCP Tools

| Tool Name | Purpose |
| --- | --- |
| `verify_report` | Run marked `verify` checks against a report + contained bundle directory |
| `extract_report` | Run prose `extract` checks against a report + contained bundle directory |
| `inspect_bundle` | Enumerate bundled files, logs, host records, and `repo/` state offline |
| `attest_verdict` | Generate an `in-toto` Statement or DSSE envelope for a report + bundle |

All four tools respect `INV-1`, `INV-2`, and `INV-5`: read-only inspection against contained paths with zero network traffic.

## Print Client Configuration

Generate copy-paste configuration JSON for your agent host:

```sh
paperproof mcp-config --client claude
paperproof mcp-config --client codex
paperproof mcp-config --client cursor
paperproof mcp-config --client generic
```

## Plugin Manifests & Skill Bundle

The repository root includes native discovery manifests for Claude (`.claude-plugin/`), Codex (`.codex-plugin/`), Cursor (`.cursor-plugin/`), Gemini CLI (`gemini-extension.json`), Glama (`glama.json`), and a reusable skill at `skills/paperproof/SKILL.md`.
