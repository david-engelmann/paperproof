# Anneal Undisclosed Taint and Exclusions Report

Both claims below omit conditions recorded in the Receipt Schema v3 snapshots (`unsandboxed_elaboration` / `elaboration_sandbox: "none"` in `anneal-tainted.json`, and `excluded_items` in `anneal-excluded.json`), so both fail closed (`exit 3`).

- CLAIM: function zero passed formal proof [evidence: anneal tainted verdict == selected_unit_verified]
- CLAIM: scalar crate verified cleanly [evidence: anneal excluded verdict == crate_verified]
