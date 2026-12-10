# Security Policy

## Supported Versions

Security fixes land on the `0.3.x` release line.

| Version | Supported |
| --- | --- |
| `0.3.x` | Yes |
| `< 0.3.0` | No |

## Security Model

`paperproof` reads Markdown work reports and offline evidence bundles to recompute claims deterministically:

- **Zero execution of report content (INV-1)**: `paperproof-core` has zero process spawning surface. The CLI's only process surface runs `git -C <bundle>/repo` with fixed read-only subcommands and argument vectors, passing only core-validated hex commit identifiers.
- **Zero network access (INV-2)**: Verification, extraction, inspection, and MCP tools perform no network I/O.
- **Bundle containment (INV-5)**: Cited paths are validated against absolute paths, Windows drive prefixes, NUL bytes, `..` traversal, and symlinks. Directory walks skip `.git/` and symlinks and bound recursion at depth 32.
- **Fail closed (INV-3)**: Missing records, absent repositories, or unreadable files never produce a passing verdict.

## Reporting a Vulnerability

Do not open a public issue or pull request for a suspected security vulnerability. Report vulnerabilities privately via [GitHub Security Advisories](https://github.com/david-engelmann/paperproof/security/advisories/new) with a minimal synthetic report, bundle layout, affected version, and violated invariant (`INV-1` through `INV-8`). Initial triage occurs within seven days, and fixes ship with regression tests before public disclosure.
