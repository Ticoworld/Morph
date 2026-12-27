# Next integration milestone

Start from the published [independent ownership milestone](https://github.com/Ticoworld/Morph/tree/f8561737235b6bab1e71c7530aaf167a6c42c760). The most recent upstream main observed while preparing this note was `5c13876a1620724b1c56d6a2d6eeb8acdb13057e`. Check upstream again before proposing an interface. [Arthur’s FX implementation](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md)

| Responsibility | Scope |
| --- | --- |
| Arthur and core upstream | Membership, roster approvals, core allocation certificates and vote rounds, Factory custody, succession, retirement, and the member-claim exchange from #69. |
| Independent ownership research | External entitlements, owner approvals, portable agreement evidence, independent withdrawal, and a bounded optional extension for paired updates. |
| Joint design decision | Which core operation commits to the economic root, how the two authorities recognize the same live allocation, and how every custody transition carries forward any surviving claims. |
| Applications | Offers, pricing, matching, agreement delivery, fee selection, broadcasting, and monitoring. |

## Sequence

1. **Agree the boundary before editing core.** Map upstream transitions that can change or consume a State or Vault. For each, record whether it carries forward the economic root, applies a permitted economic change or requires proof that no liabilities remain. Compare a versioned capability commitment with a separately typed companion State. Evaluate their effect on atomicity, authentic custody and authorizations before committing a wire layout.
2. **Specify ordering between roster certificates and owner updates.** Start with an Open-only paired update. Agree the live authorization context and rules for pending certificates. Require an owner approval tied to the previous allocation to become stale when its governing context changes. Validate the same ordering for both leg orders and through a rollback. Leave Selected support open until the core rules for that phase are agreed.
3. **Build an extension-owned host interface.** Reuse upstream codecs and snapshots where their semantics match. Build only the independent entitlement views and owner agreement flow. Persist the complete signed frame, source references and commitment preimages in separately held packages. Keep agreement authority, fee authorization and beneficiary withdrawal signatures distinct. Exercise exported packages in separate processes with keys absent from relays.
4. **Qualify integration in a local harness.** Require both exact Vault OutPoints to survive exchange, neither leg to succeed by itself, and all unrelated rights and reserves to remain funded. Exercise exact-body and portable fee changes, conflicting governance updates, legacy profile compatibility and stale custody. Then qualify reorg reconciliation, further exchange, independent withdrawals, and reserve exit with the required roster signatures. Child materialisation, succession, partial transfers and additional assets are separate gates.

The next review artifact is a short interface proposal and transition matrix against a freshly pinned upstream revision, followed by the smallest integrated fixture that exercises both the core and economic authorization paths. Keep this work on a separate local branch until publication is approved.
