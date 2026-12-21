# Reproduction boundary

The continuation attempt reused the existing dispute helper, selected-state registry and canonical Vault dependency proof. The transaction used the original roster signatures and preserved the selected State's custody fields. CKB-VM rejected it with error code 50, `VaultOutPointMismatch`, during the Factory Type validation path.

This is negative evidence. It establishes that merely changing the phase field and adding member signatures does not create a valid continuation transition.

The passing reference remains the `57bdae5` lifecycle with joint settlement, recovery and retirement. The full reference regression remains 134 passing tests at that checkpoint.
