import unittest
from copy import deepcopy
from dataclasses import replace
from substitution import Ledger, Terms


class BackingTests(unittest.TestCase):
    def setUp(self):
        self.t = Terms("debt-1", "bea", "bea-wallet", "TKN", 40, 10, frozenset({"A", "B"}))

    def ledger(self, mode):
        ledger = Ledger(mode)
        ledger.establish(self.t, "A", "bea", {"alice", "amy"})
        return ledger

    def args(self, l):
        return dict(identity="debt-1", source="A", dest="B", version=0,
                    source_rev=l.factories["A"].revision, dest_rev=l.factories["B"].revision,
                    source_signers={"alice", "amy"}, dest_signers={"bob", "ben"},
                    terms=self.t, asset="TKN", amount=40)

    def unchanged_failure(self, l, call):
        before = deepcopy(l.__dict__)
        with self.assertRaises((AssertionError, KeyError)):
            call()
        self.assertEqual(before, l.__dict__)
        l.check()

    def test_both_modes_replace_backing_and_recover(self):
        for mode in ("escrow", "pool"):
            with self.subTest(mode=mode):
                l = self.ledger(mode)
                self.assertEqual((l.free("A", "TKN"), l.free("B", "TKN")), (60, 70))
                l.transfer(**self.args(l))
                self.assertEqual((l.free("A", "TKN"), l.free("B", "TKN")), (100, 30))
                self.assertEqual(l.rights["debt-1"].terms, self.t)
                self.assertEqual(l.rights["debt-1"].factory, "B")
                if mode == "escrow":
                    self.assertEqual((l.factories["A"].balance("TKN"), l.factories["B"].balance("TKN")), (100, 30))
                else:
                    self.assertEqual((l.factories["A"].balance("TKN"), l.factories["B"].balance("TKN")), (100, 70))
                    self.assertEqual(l.reserved("B", "TKN"), 40)
                self.unchanged_failure(l, lambda: l.recover("debt-1", "bea", 9, 1))
                self.unchanged_failure(l, lambda: l.recover("debt-1", "mallory", 10, 1))
                self.unchanged_failure(l, lambda: l.recover("debt-1", "bea", 10, 0))
                l.recover("debt-1", "bea", 10, 1)
                self.assertEqual(l.payouts[("bea-wallet", "TKN")], 40)
                self.unchanged_failure(l, lambda: l.recover("debt-1", "bea", 10, 1))
                self.unchanged_failure(l, lambda: l.establish(self.t, "A", "bea", {"alice", "amy"}))

    def test_reject_mutations_wrong_roles_and_replay(self):
        for mode in ("escrow", "pool"):
            l = self.ledger(mode)
            args = self.args(l)
            changes = [dict(source_signers={"alice"}), dict(dest_signers={"bob"}),
                       dict(source_rev=0), dict(dest_rev=1), dict(version=1),
                       dict(dest="A"), dict(asset="USD"), dict(amount=39)]
            for field, value in [("identity", "other"), ("beneficiary", "evil"),
                                 ("payout", "evil"), ("asset", "USD"), ("amount", 39),
                                 ("maturity", 11), ("allowed_factories", frozenset({"B"}))]:
                changes.append(dict(terms=replace(self.t, **{field: value})))
            for change in changes:
                with self.subTest(mode=mode, change=change):
                    self.unchanged_failure(l, lambda: l.transfer(**(args | change)))
            l.transfer(**args)
            self.unchanged_failure(l, lambda: l.transfer(**args))

    def test_agreement_consent_and_counterparty_policy(self):
        for mode in ("escrow", "pool"):
            l = Ledger(mode)
            self.unchanged_failure(l, lambda: l.establish(self.t, "A", "mallory", {"alice", "amy"}))
            restricted = replace(self.t, allowed_factories=frozenset({"A"}))
            l.establish(restricted, "A", "bea", {"alice", "amy"})
            self.unchanged_failure(l, lambda: l.transfer(**(self.args(l) | {"terms": restricted})))

    def test_insufficient_funds_and_other_asset_cannot_cover(self):
        for mode in ("escrow", "pool"):
            l = self.ledger(mode)
            l.spend_free("B", "TKN", 31, 0, {"bob", "ben"}, "other")
            self.unchanged_failure(l, lambda: l.transfer(**self.args(l)))
            self.assertEqual(l.factories["B"].balance("USD"), 20)

    def test_pooled_competing_claims_and_all_recovery_orders(self):
        for first in ("debt-1", "debt-2"):
            l = self.ledger("pool")
            second = Terms("debt-2", "dee", "dee-wallet", "TKN", 30, 10, frozenset({"B"}))
            l.establish(second, "B", "dee", {"bob", "ben"})
            l.transfer(**self.args(l))
            self.assertEqual((l.reserved("B", "TKN"), l.free("B", "TKN")), (70, 0))
            self.unchanged_failure(l, lambda: l.spend_free("B", "TKN", 1, l.factories["B"].revision, {"bob", "ben"}, "steal"))
            order = [("debt-1", "bea", 1), ("debt-2", "dee", 0)]
            if first == "debt-2": order.reverse()
            for oid, who, version in order: l.recover(oid, who, 10, version)
            self.assertEqual(l.payouts, {("bea-wallet", "TKN"): 40, ("dee-wallet", "TKN"): 30})

    def test_race_and_stale_factory_revision(self):
        for mode in ("escrow", "pool"):
            l = self.ledger(mode)
            args = self.args(l)
            branch = deepcopy(l)
            l.recover("debt-1", "bea", 10, 0)
            self.unchanged_failure(l, lambda: l.transfer(**args))
            branch.transfer(**args)
            self.unchanged_failure(branch, lambda: branch.recover("debt-1", "bea", 10, 0))
            branch.recover("debt-1", "bea", 10, 1)
            l = self.ledger(mode)
            stale = self.args(l)
            l.spend_free("B", "USD", 1, 0, {"bob", "ben"}, "member")
            self.unchanged_failure(l, lambda: l.transfer(**stale))

    def test_multiple_assets_are_independently_reserved(self):
        l = self.ledger("pool")
        t = Terms("usd-1", "dee", "dee-wallet", "USD", 20, 7, frozenset({"B"}))
        l.establish(t, "B", "dee", {"bob", "ben"})
        l.transfer(**self.args(l))
        self.assertEqual((l.free("B", "TKN"), l.free("B", "USD")), (30, 0))
        l.recover("usd-1", "dee", 7, 0)
        l.recover("debt-1", "bea", 10, 1)
        l.check()

    def test_repeated_handoffs_and_destination_reservation(self):
        for mode in ("escrow", "pool"):
            l = self.ledger(mode)
            l.transfer(**self.args(l))
            l.transfer("debt-1", "B", "A", 1, 1, 2, {"bob", "ben"},
                       {"alice", "amy"}, self.t, "TKN", 40)
            self.assertEqual((l.free("A", "TKN"), l.free("B", "TKN")), (60, 70))
            l.recover("debt-1", "bea", 10, 2)
            l.check()

            l = self.ledger(mode)
            other = Terms("other", "dee", "dee-wallet", "TKN", 31, 10, frozenset({"B"}))
            l.establish(other, "B", "dee", {"bob", "ben"})
            self.unchanged_failure(l, lambda: l.transfer(**self.args(l)))


if __name__ == "__main__":
    unittest.main(verbosity=2)
