# Reproduction

Run from the repository root in Ubuntu WSL with the pinned toolchain.

```bash
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts \
  factory_separate_economic_domain_settles_while_factory_remains_open \
  -- --ignored --nocapture
cargo test -p morph-core --test contract_scripts -- --ignored
```

The focused fixture prints the stale rejection, commitment diagnostics, stage results and cycle counts. The captured clean outputs are `EXECUTION-BUILD.log`, `EXECUTION-FOCUSED.log` and `EXECUTION-FULL.log`. The full command must finish with 135 passed tests and zero failures.

All keys, assets, cells and fees are synthetic. Build output remains under `target/` and is excluded from the research package.
