# Anneal Formal Verification Report

All eight claims below check real `cargo-anneal` (`0.2.0-alpha.17`) Receipt Schema v3 snapshots generated on `x86_64-unknown-linux-gnu`.

- CLAIM: crate verification succeeded cleanly [evidence: anneal pass verdict == crate_verified]
- CLAIM: four trusted assumptions apply [evidence: anneal pass assumptions == 4]
- CLAIM: Lean elaborated inside Linux bubblewrap [evidence: anneal pass sandbox == linux_bwrap]
- CLAIM: input lib.rs matches pinned digest [evidence: anneal pass input lib.rs sha256 == 22208c25edd0603c10494c6e01e3b98045cf9b5fe3cd51f48f323428dc630dfc]
- CLAIM: crate verified unit zero [evidence: anneal scoped verdict == selected_unit_verified]
- CLAIM: mutated proof run recorded failure [evidence: anneal fail verdict == failed]
- CLAIM: unsandboxed run verified zero with unsandboxed elaboration [evidence: anneal tainted verdict == selected_unit_verified]
- CLAIM: crate verified with Debug excluded via excluded_items [evidence: anneal excluded verdict == crate_verified]
