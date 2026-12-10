# paperproof

You are connected to the offline, read-only `paperproof` MCP server (`paperproof mcp`), which verifies agent work reports against an evidence bundle and exports deterministic in-toto v1 Statements and DSSE envelopes.

All 4 tools are strictly read-only (`readOnlyHint: true`, `openWorldHint: false`) and perform zero filesystem writes, zero network requests, and zero command execution of report contents.

- `verify_report` checks a marked Markdown report (`- CLAIM: ... [evidence: ...]`) against a bundle directory or inline `files` map.
- `extract_report` audits unmarked prose using empirically calibrated extraction (`trusted` vs `provisional` classes).
- `inspect_bundle` inspects a bundle directory read-only and lists normalized files, SHA-256 digests, host records, and repo HEAD.
- `attest_verdict` emits an unsigned deterministic in-toto v1 Statement or DSSE envelope.
