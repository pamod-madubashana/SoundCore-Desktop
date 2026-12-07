## Summary

<!-- What does this PR change, and why? -->

## Type

- [ ] Bug fix
- [ ] New feature
- [ ] Documentation
- [ ] CI / build
- [ ] Refactor / chore

## Platform

- [ ] Windows
- [ ] Linux
- [ ] Both
- [ ] N/A

## Verification

<!-- Commands run and results. CI must be green before merge. -->

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test`
- [ ] Protocol tests (if touched): `cargo test --manifest-path crates/soundcore-protocol/Cargo.toml`
- [ ] Manual check (describe below, if any)

```text
# commands + output summary
```

## Checklist

- [ ] Focused change; no unrelated refactors
- [ ] Conventional commit message(s): `type(scope): summary`
- [ ] Every commit is `git commit -s` (DCO `Signed-off-by`) — enforced by CI
- [ ] No `Co-authored-by` trailers — enforced by CI
- [ ] Windows-only APIs stay behind `#[cfg(windows)]` (or target-gated deps)
- [ ] Docs updated under `docs/` if user-facing behavior changed
- [ ] No secrets, keys, or machine-specific paths committed
