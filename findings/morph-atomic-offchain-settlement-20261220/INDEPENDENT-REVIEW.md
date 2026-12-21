# Independent review

## Recovery assumptions

Each beneficiary needs the selected economic registry, the corresponding State and Vault outpoints, the beneficiary public key and a valid recovery signature. Recovery of one domain does not consume the other domain's State or Vault. The joint settlement transaction is the common atomic boundary. Withdrawals after that transaction are separate.

The dispute path retains the 48-relative-block monitoring requirement. A participant or monitor must submit the newest signed state before selection. The VM cannot recover evidence that no participant possesses. Transaction inclusion and fee availability remain liveness assumptions.

## Governance boundary

The dispute-enabled Factory profile validates selected States as the exact source for economic settlement and recovery. Ordinary open-state governance updates are not available after selection under this profile. This is an implementation boundary, not a hidden cooperation guarantee. A future profile must define an explicit selected-to-open continuation operation if post-selection governance is required.

## Retirement

Retirement succeeds after all registry records are settled, the final State is rebound to its final Vault outpoint and the retirement marker commits to the zero-outstanding registry root. The retirement fixture preserves the existing full-signature materialisation authorization.

## Review status

The evidence is bounded CKB-VM execution. It is not formal verification, production qualification or a proof of liveness under participant failure.
