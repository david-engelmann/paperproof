# Evidence Bundles & Containment

An evidence bundle is a directory containing all artifacts cited by a report:

```text
bundle/
  notes.txt                # cited by exists, size, sha256, quote, count
  logs/
    gate.log               # cited by run FACT in logs/gate.log == N
  records/
    pr-41.json             # host pull request snapshot (never fetched over network)
    ci-<commit-sha>.json   # host CI run snapshot (never fetched over network)
    anneal-<name>.json     # google/anneal Receipt Schema v3 snapshot (never spawns anneal)
  repo/                    # optional git working tree or bare repository
```

## Path Containment (`INV-5`)

Every path cited by a report or extracted claim passes `validate_rel_path` before any disk lookup:

- Absolute paths (`/etc/passwd`, `\Windows\...`) are rejected as `Malformed` (`exit 2`).
- Windows drive prefixes (`C:\...`) are rejected.
- Parent traversal segments (`..`) are rejected.
- Embedded NUL bytes (`\0`) are rejected.
- Symlinks anywhere along the resolved bundle path are rejected (`lstat` check) so a bundle cannot escape outside its root directory.

Normalized path separators (`/` vs `\`) are handled consistently across Linux, macOS, and Windows.

## Missing Evidence Fails Closed (`INV-3`)

A cited file, missing `logs/` file, absent `records/pr-N.json`, absent `records/ci-SHA.json`, or missing `repo/` produces `UNVERIFIABLE` (`exit 3`). Absence of evidence is never converted into a pass.

## Inspect & Preflight Tooling

Before gating a workflow, run:

```sh
paperproof inspect --bundle examples/records/bundle --json
paperproof doctor --bundle examples/records/bundle --json
```

`inspect` enumerates files, logs, host JSON records, and `repo/` state offline; `doctor` diagnoses bundle layout and git availability.
