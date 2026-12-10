# Git Repository Verification

Git verification operates strictly against `<bundle>/repo` through the `RepoFacts` trait in `paperproof-core`.

## Why Core Has Zero Subprocess Code (`INV-1`)

`paperproof-core` never spawns processes and targets `wasm32-unknown-unknown` cleanly. Instead, the CLI's `GitRepo` implementation satisfies `RepoFacts`, while in-memory callers and the browser WASM Verdict Studio implement `RepoFacts` via `MemoryRepo` without touching the OS process table.

## CLI Read-Only Subprocess Hardening

When `paperproof` runs on the CLI against a disk bundle containing `repo/`, every invocation follows fixed read-only forms:

- Only fixed subcommands are invoked (`git -C <bundle>/repo rev-parse ...`, `merge-base --is-ancestor`, `diff --name-only`).
- Every commit reference `SHA` is validated to be hexadecimal before reaching `Command::new("git")`, blocking option injection (such as `--upload-pack=...`) at parse time.
- Output path listings in `diff A..B touches PATH` are normalized to `/` so cross-platform reports validate identically.

## Example Git Claims

Build the synthetic local git bundle script shipped in `examples/git`:

```sh
sh examples/git/make-bundle.sh /tmp/pp-git-bundle
paperproof verify examples/git/report.md --bundle /tmp/pp-git-bundle
rm -rf /tmp/pp-git-bundle
```

If `<bundle>/repo` is absent, every git marker (`commit`, `ancestor`, `diff .. files`, `diff .. touches`) reports `UNVERIFIABLE` and fails closed with `exit 3`.
