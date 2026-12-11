"""Idealized single-ledger portable escrow. No cryptography or CKB scripts."""
from dataclasses import dataclass, replace
from copy import deepcopy

@dataclass(frozen=True)
class Terms:
    id: str
    beneficiary: str
    asset: str
    amount: int
    maturity: int
    payout: str
    portability: bool

@dataclass(frozen=True)
class Factory:
    name: str
    members: frozenset
    free: int
    revision: int = 0

@dataclass(frozen=True)
class Escrow:
    terms: Terms
    controller: str
    amount: int
    version: int = 0

class Ledger:
    def __init__(self):
        self.factories = {"A": Factory("A", frozenset({"alice", "amy"}), 100),
                          "B": Factory("B", frozenset({"bob", "ben"}), 70)}
        self.escrows = {}
        self.paid = {}
        self.issued = 170
        self.seen = set()

    def total(self):
        return sum(f.free for f in self.factories.values()) + sum(e.amount for e in self.escrows.values()) + sum(self.paid.values())

    def open(self, terms, source, signers):
        f = self.factories[source]
        assert signers == f.members and terms.id not in self.seen
        assert terms.asset == "TKN" and 0 < terms.amount <= f.free
        self.factories[source] = replace(f, free=f.free-terms.amount, revision=f.revision+1)
        self.escrows[terms.id] = Escrow(terms, source, terms.amount)
        self.seen.add(terms.id)

    def transfer(self, oid, source, dest, expected_version, source_revision, dest_revision, source_signers, dest_signers, proposed_terms, proposed_amount):
        # Validation completes before any mutation: this models one atomic ledger transaction.
        e, a, b = self.escrows[oid], self.factories[source], self.factories[dest]
        assert source != dest and e.controller == source and e.version == expected_version
        assert a.revision == source_revision and b.revision == dest_revision
        assert source_signers == a.members and dest_signers == b.members
        assert e.terms.portability and proposed_terms == e.terms
        assert proposed_amount == e.amount == e.terms.amount
        self.escrows[oid] = replace(e, controller=dest, version=e.version+1)
        self.factories[source] = replace(a, revision=a.revision+1)
        self.factories[dest] = replace(b, revision=b.revision+1)

    def recover(self, oid, beneficiary, now, expected_version):
        e = self.escrows[oid]
        assert e.version == expected_version and beneficiary == e.terms.beneficiary
        assert now >= e.terms.maturity and e.amount == e.terms.amount
        del self.escrows[oid]
        self.paid[e.terms.payout] = self.paid.get(e.terms.payout, 0) + e.amount

    def check(self):
        assert self.total() == self.issued
        assert all(e.amount == e.terms.amount and e.controller in self.factories for e in self.escrows.values())

