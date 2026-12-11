import unittest
from copy import deepcopy
from dataclasses import replace
from model import Ledger, Terms

class Continuity(unittest.TestCase):
    def setUp(self):
        self.l = Ledger()
        self.t = Terms("invoice-1", "bea", "TKN", 40, 10, "bea-wallet", True)
        self.l.open(self.t, "A", {"alice", "amy"})
        self.args = dict(oid="invoice-1", source="A", dest="B", expected_version=0,
                         source_revision=1, dest_revision=0, source_signers={"alice", "amy"},
                         dest_signers={"bob", "ben"}, proposed_terms=self.t, proposed_amount=40)

    def reject_unchanged(self, **changes):
        before = deepcopy(self.l.__dict__)
        with self.assertRaises((AssertionError, KeyError)):
            self.l.transfer(**(self.args | changes))
        self.assertEqual(self.l.__dict__, before)
        self.l.check()

    def test_lifecycle_and_unilateral_recovery(self):
        self.l.check()
        self.assertEqual((self.l.factories["A"].free, self.l.factories["B"].free), (60, 70))
        self.l.transfer(**self.args)
        e = self.l.escrows["invoice-1"]
        self.assertEqual((e.terms, e.controller, e.amount, e.version), (self.t, "B", 40, 1))
        self.l.check()
        with self.assertRaises(AssertionError): self.l.recover("invoice-1", "bea", 9, 1)
        with self.assertRaises(AssertionError): self.l.recover("invoice-1", "mallory", 10, 1)
        with self.assertRaises(AssertionError): self.l.recover("invoice-1", "bea", 10, 0)
        self.l.recover("invoice-1", "bea", 10, 1)
        self.assertEqual(self.l.paid, {"bea-wallet": 40})
        self.l.check()
        with self.assertRaises(KeyError): self.l.recover("invoice-1", "bea", 10, 1)
        with self.assertRaises(AssertionError): self.l.open(self.t, "A", {"alice", "amy"})

    def test_reject_changed_terms_and_backing(self):
        for field, value in [("id", "other"), ("beneficiary", "mallory"), ("asset", "OTHER"), ("amount", 39), ("maturity", 11), ("payout", "mallory"), ("portability", False)]:
            with self.subTest(field=field): self.reject_unchanged(proposed_terms=replace(self.t, **{field:value}))
        self.reject_unchanged(proposed_amount=39)

    def test_authority_and_stale_inputs(self):
        for change in [dict(source_signers={"alice"}), dict(dest_signers={"bob"}), dict(source_revision=0), dict(dest_revision=1), dict(expected_version=1), dict(dest="A")]:
            with self.subTest(change=change): self.reject_unchanged(**change)
        self.l.transfer(**self.args)
        self.reject_unchanged()

    def test_race_recovery_wins_or_transfer_wins(self):
        original = deepcopy(self.l)
        self.l.recover("invoice-1", "bea", 10, 0)
        with self.assertRaises(KeyError): self.l.transfer(**self.args)
        self.l.check()
        original.transfer(**self.args)
        with self.assertRaises(AssertionError): original.recover("invoice-1", "bea", 10, 0)
        original.recover("invoice-1", "bea", 10, 1)
        original.check()

    def test_nonportable_cannot_transfer_but_can_recover(self):
        e = self.l.escrows["invoice-1"]
        self.l.escrows["invoice-1"] = replace(e, terms=replace(e.terms, portability=False))
        self.reject_unchanged(proposed_terms=self.l.escrows["invoice-1"].terms)
        self.l.recover("invoice-1", "bea", 10, 0)
        self.l.check()

    def test_multi_hop(self):
        self.l.transfer(**self.args)
        self.l.transfer("invoice-1", "B", "A", 1, 1, 2, {"bob", "ben"}, {"alice", "amy"}, self.t, 40)
        self.l.recover("invoice-1", "bea", 10, 2)
        self.l.check()

if __name__ == "__main__": unittest.main(verbosity=2)
