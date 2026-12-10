# Git claims

A report whose claims are about commits, ancestry, and what a range of
commits changed. Git claims check against a repository the bundle
carries in its `repo` directory. A repository cannot be committed
inside another one, so make-bundle.sh builds it. Author, dates, and
contents are fixed and no git config is read, so the commit ids come
out the same on every machine.

| File | What it is |
| --- | --- |
| make-bundle.sh | Builds a bundle holding a three-commit repository under repo/ |
| report.md | Five git claims about that history, one of them wrong |

The script needs git 2.32 or newer. From the repository root, after
`cargo build`, build the bundle in a new temporary directory.

```console
$ B=$(mktemp -d)/bundle
$ sh examples/git/make-bundle.sh "$B"
f01062a Document the retry budget
0d1b555 Add the retry budget
c4d71fb Start the retry service
```

Then verify the report against it, in the same shell.

```console
$ ./target/debug/paperproof verify examples/git/report.md --bundle "$B"
line 5: OK commit resolves
line 6: OK ancestry holds
line 7: OK diff touches 3 files
line 8: OK path is in the diff
line 9: CONTRADICTED report says 1 files, diff touches 2
claims checked: 5, not verified: 1, exit 1
Note: paperproof proves that cited spans exist, hashes match, counts recompute, and cited commits resolve. It does not prove a span supports the sentence it is attached to.
```

The last claim says the budget commit changed one file. It changed two,
README.txt and src/retry.conf, so the run exits 1. Paperproof runs git
with a fixed set of read-only subcommands and passes it only commit ids
it has already checked as hex.
