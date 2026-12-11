"""Reproducible accounting for a synthetic two-obligation comparison."""
from substitution import Ledger, Terms

for mode in ("escrow", "pool"):
    ledger = Ledger(mode)
    for identity, beneficiary, amount in (("one", "bea", 40), ("two", "dee", 30)):
        terms = Terms(identity, beneficiary, beneficiary, "TKN", amount, 10, frozenset({"A", "B"}))
        ledger.establish(terms, "A", beneficiary, {"alice", "amy"})
        ledger.transfer(identity, "A", "B", 0, ledger.factories["A"].revision,
                        ledger.factories["B"].revision, {"alice", "amy"}, {"bob", "ben"},
                        terms, "TKN", amount)
    print(f"{mode}: A free={ledger.free('A', 'TKN')}; B free={ledger.free('B', 'TKN')}; "
          f"B reserved={sum(r.terms.amount for r in ledger.rights.values() if r.factory == 'B')}; "
          f"dedicated escrow records={len(ledger.escrows)}; rights={len(ledger.rights)}; "
          f"total TKN={ledger.issued['TKN']}")
    ledger.check()
