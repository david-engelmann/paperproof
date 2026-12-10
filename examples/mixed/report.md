# Ledger check report

The ledger is on disk, it lists beta, and it has three line items.
A receipt for the same day sits beside it.

- CLAIM: the ledger file exists [evidence: exists ledger.txt]
- CLAIM: the ledger lists beta [evidence: quote "beta" in ledger.txt]
- CLAIM: the ledger has three line items [evidence: count "^- " in ledger.txt == 3]
- CLAIM: the ledger is the reviewed version [evidence: sha256 ledger.txt == 36dcff3e3850bbb108f88746a9a279527a1e4c2605d68ff9557b62721f370b4f]
- CLAIM: the receipt is present [evidence: exists receipt.txt]
