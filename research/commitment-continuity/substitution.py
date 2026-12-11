"""Idealized atomic backing replacement and fully reserved pooled rights.

The ledger, authentication, exact-body signatures and live-state lookup are
trusted primitives. This is not a CKB verifier. Values are synthetic integers.
"""
from dataclasses import dataclass, replace


@dataclass(frozen=True)
class Terms:
    identity: str
    beneficiary: str
    payout: str
    asset: str
    amount: int
    maturity: int
    allowed_factories: frozenset[str]


@dataclass(frozen=True)
class Factory:
    members: frozenset[str]
    # Asset units in this factory's custody. In pooled mode these include reserves.
    holdings: tuple[tuple[str, int], ...]
    revision: int = 0

    def balance(self, asset):
        return dict(self.holdings).get(asset, 0)

    def adjust(self, asset, delta):
        balances = dict(self.holdings)
        balances[asset] = balances.get(asset, 0) + delta
        assert balances[asset] >= 0
        return replace(self, holdings=tuple(sorted(balances.items())))


@dataclass(frozen=True)
class Right:
    terms: Terms
    factory: str
    version: int = 0


class Ledger:
    def __init__(self, mode):
        assert mode in ("escrow", "pool")
        self.mode = mode
        self.factories = {
            "A": Factory(frozenset({"alice", "amy"}), (("TKN", 100), ("USD", 30))),
            "B": Factory(frozenset({"bob", "ben"}), (("TKN", 70), ("USD", 20))),
        }
        self.rights = {}
        self.escrows = {}  # id -> (asset, amount), only in escrow mode
        self.payouts = {}  # (payout, asset) -> amount
        self.issued = {"TKN": 170, "USD": 50}
        self.seen = set()

    def reserved(self, factory, asset):
        if self.mode == "escrow":
            return 0
        return sum(r.terms.amount for r in self.rights.values()
                   if r.factory == factory and r.terms.asset == asset)

    def free(self, factory, asset):
        return self.factories[factory].balance(asset) - self.reserved(factory, asset)

    def establish(self, terms, factory, beneficiary_consent, signers):
        f = self.factories[factory]
        assert terms.identity not in self.seen and terms.identity
        assert terms.beneficiary == beneficiary_consent and terms.payout
        assert terms.amount > 0 and terms.maturity >= 0
        assert factory in terms.allowed_factories and signers == f.members
        assert self.free(factory, terms.asset) >= terms.amount
        new_f = f.adjust(terms.asset, -terms.amount) if self.mode == "escrow" else f
        self.factories[factory] = replace(new_f, revision=f.revision + 1)
        self.rights[terms.identity] = Right(terms, factory)
        if self.mode == "escrow":
            self.escrows[terms.identity] = (terms.asset, terms.amount)
        self.seen.add(terms.identity)
        self.check()

    def transfer(self, identity, source, dest, version, source_rev, dest_rev,
                 source_signers, dest_signers, terms, asset, amount):
        # All validation precedes state mutation, including both factory inputs.
        r, a, b = self.rights[identity], self.factories[source], self.factories[dest]
        assert source != dest and r.factory == source and r.version == version
        assert a.revision == source_rev and b.revision == dest_rev
        assert source_signers == a.members and dest_signers == b.members
        assert dest in r.terms.allowed_factories and terms == r.terms
        assert (asset, amount) == (r.terms.asset, r.terms.amount)
        assert self.free(dest, asset) >= amount
        if self.mode == "escrow":
            assert self.escrows[identity] == (asset, amount)
            # The source's escrow is released; destination funds the replacement.
            next_a, next_b = a.adjust(asset, amount), b.adjust(asset, -amount)
        else:
            # Physical holdings stay pooled; the reserved liability moves.
            next_a, next_b = a, b
        self.factories[source] = replace(next_a, revision=a.revision + 1)
        self.factories[dest] = replace(next_b, revision=b.revision + 1)
        self.rights[identity] = replace(r, factory=dest, version=r.version + 1)
        self.check()

    def spend_free(self, factory, asset, amount, revision, signers, payout):
        f = self.factories[factory]
        assert revision == f.revision and signers == f.members
        assert amount > 0 and self.free(factory, asset) >= amount
        self.factories[factory] = replace(f.adjust(asset, -amount), revision=f.revision + 1)
        key = (payout, asset)
        self.payouts[key] = self.payouts.get(key, 0) + amount
        self.check()

    def recover(self, identity, beneficiary, now, version):
        r = self.rights[identity]
        t, f = r.terms, self.factories[r.factory]
        assert beneficiary == t.beneficiary and now >= t.maturity and version == r.version
        if self.mode == "escrow":
            assert self.escrows[identity] == (t.asset, t.amount)
            del self.escrows[identity]
        else:
            assert f.balance(t.asset) >= t.amount
            self.factories[r.factory] = replace(f.adjust(t.asset, -t.amount), revision=f.revision + 1)
        del self.rights[identity]
        key = (t.payout, t.asset)
        self.payouts[key] = self.payouts.get(key, 0) + t.amount
        self.check()

    def check(self):
        for name, f in self.factories.items():
            for asset, amount in f.holdings:
                assert amount >= 0 and self.free(name, asset) >= 0
        if self.mode == "escrow":
            assert set(self.escrows) == set(self.rights)
            assert all(self.escrows[k] == (r.terms.asset, r.terms.amount) for k, r in self.rights.items())
        else:
            assert not self.escrows
        assets = set(self.issued) | {a for f in self.factories.values() for a, _ in f.holdings}
        assets |= {a for a, _ in self.escrows.values()} | {a for _, a in self.payouts}
        for asset in assets:
            actual = sum(f.balance(asset) for f in self.factories.values())
            actual += sum(n for a, n in self.escrows.values() if a == asset)
            actual += sum(n for (_, a), n in self.payouts.items() if a == asset)
            assert actual == self.issued.get(asset, 0)
