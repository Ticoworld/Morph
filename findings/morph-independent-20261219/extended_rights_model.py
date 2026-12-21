#!/usr/bin/env python3
"""Bounded model for separated economic claims versus child custody.

This is a host-level synthetic model. It does not prove CKB script behaviour.
It checks whether the proposed authority separation has coherent invariants
before encoding a VM fixture.
"""
from dataclasses import dataclass, replace
from itertools import product
from hashlib import blake2b
import json, time

@dataclass(frozen=True)
class Claim:
    ident: str
    owner: str
    amount: int
    spent: int = 0
    epoch: int = 0
    def remaining(self): return self.amount - self.spent

@dataclass(frozen=True)
class State:
    members: tuple[str, ...]
    custody: int
    claims: tuple[Claim, ...]
    epoch: int = 0
    def claim_root(self):
        raw = b''.join(f'{c.ident}|{c.owner}|{c.amount}|{c.spent}|{c.epoch}'.encode() for c in self.claims)
        return blake2b(raw, digest_size=32).hexdigest()
    def total_claimed(self): return sum(c.remaining() for c in self.claims)

# Hardened design. Governance may update membership, but cannot mutate claims.
def succession(s):
    return replace(s, members=('M2','M3'), epoch=s.epoch + 1,
                   claims=tuple(replace(c, epoch=s.epoch + 1) for c in s.claims))
def member_withdraw(s, amount):
    # Withdrawal is only available from unencumbered backing.
    available = s.custody - s.total_claimed()
    if amount <= 0 or amount > available: return None
    return replace(s, custody=s.custody - amount)
def beneficiary_recover(s, ident):
    out=[]
    for i,c in enumerate(s.claims):
        if c.ident == ident and c.remaining() > 0:
            n = list(s.claims); n[i] = replace(c, spent=c.amount)
            out.append(replace(s, custody=s.custody-c.remaining(), claims=tuple(n)))
    return out[0] if out else None
def govern(s):
    return succession(s)

def invariant(s):
    assert s.custody >= 0
    assert all(c.amount >= c.spent >= 0 for c in s.claims)
    assert s.custody >= s.total_claimed()
    assert len({c.ident for c in s.claims}) == len(s.claims)

# Naive extension counterexample. A member-signed update can delete a claim.
def naive_member_update(s):
    return replace(s, claims=tuple(c for c in s.claims if c.ident != 'B'))

def exhaustive():
    initial=State(('M1','M2'), 100, (Claim('B','BENEFICIARY',40),))
    actions=('succession','withdraw_10','withdraw_50','recover_B','govern')
    frontier={initial}; checked=0
    for _depth in range(5):
        nxt=set()
        for s in frontier:
            invariant(s); checked += 1
            for action in actions:
                t = {'succession': succession, 'govern': govern}.get(action)
                if t: nxt.add(t(s))
                elif action == 'withdraw_10':
                    x=member_withdraw(s,10)
                    if x: nxt.add(x)
                elif action == 'withdraw_50':
                    x=member_withdraw(s,50)
                    if x: nxt.add(x)
                elif action == 'recover_B':
                    x=beneficiary_recover(s,'B')
                    if x: nxt.add(x)
        frontier=nxt
    for s in frontier: invariant(s)
    bad=naive_member_update(initial)
    naive_failure = bad.total_claimed() < initial.total_claimed()
    return checked, len(frontier), naive_failure, initial.claim_root(), succession(initial).claim_root()

def metrics():
    claim = {'id':'B','owner':'02'*33,'asset':'CKB','amount':40,'epoch':0}
    frame = json.dumps({'version':1,'factory_state_root':'00'*32,'claims':[claim], 'governance':'N-of-N'},separators=(',',':')).encode()
    return len(frame), len(blake2b(frame,digest_size=32).digest())

if __name__ == '__main__':
    t=time.perf_counter(); result=exhaustive(); elapsed=time.perf_counter()-t
    frame_bytes, digest_bytes=metrics()
    print(json.dumps({'states_checked':result[0], 'terminal_states':result[1],
      'naive_member_update_breaks_claim_conservation':result[2],
      'initial_claim_root':result[3], 'successor_claim_root':result[4],
      'synthetic_claim_frame_bytes':frame_bytes, 'claim_digest_bytes':digest_bytes,
      'elapsed_ms':round(elapsed*1000,3)}, indent=2))
