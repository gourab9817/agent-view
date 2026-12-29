# Foundation evidence

29 December 2026 · macOS 26.5.2 · Apple Silicon · 48 GiB RAM

## Step 0

| Check | Observed result |
| --- | --- |
| `make build` | Release binaries printed `acb 0.1.0` and `acb-hook 0.1.0`. The Rust test found the embedded HTML and both hashed assets. |
| `make check` and `.githooks/pre-commit` | Four Rust tests, Clippy with warnings denied, formatting, cargo-deny, one Vitest test and TypeScript passed. Cargo-deny reported duplicate transitive versions as warnings. |
| Dependency guard | In a temporary workspace, adding `serde.workspace = true` as a hook dependency made `hook_dependency_budget` fail. The release hook has no direct runtime dependencies. |
| `make sign` | Both ad hoc signatures passed `codesign --verify --strict`. Persistent signing deferred. |
