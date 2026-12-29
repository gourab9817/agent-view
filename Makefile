.PHONY: build check web-build web-install dev sign test-db test-work test-board test-storage test-hook hooks
build: web-build
	cargo build --workspace --release --locked
	mkdir -p bin
	install -m 755 target/release/acb target/release/acb-hook bin/
	bin/acb version
	bin/acb-hook version

web-install:
	cd web && pnpm install --frozen-lockfile --ignore-scripts

web-build: web-install
	cd web && pnpm run build

check: web-build
	cargo test --locked --workspace
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo fmt --all --check
	cargo deny --locked check --hide-inclusion-graph
	cd web && pnpm test && pnpm run typecheck
	node --test spikes/*.test.mjs tests/*.test.mjs crates/adapters/testdata/*/*.test.mjs

dev: web-install
	cd web && pnpm run dev

test-board: web-build
	node tests/board.mjs

test-hook: build
	node tests/hook.mjs

test-storage: build
	node tests/storage.mjs

test-work:
	node tests/work.mjs

test-db:
	node spikes/t4.mjs

hooks:
	@test -z "$$(git config --get core.hooksPath)" || test "$$(git config --get core.hooksPath)" = .githooks
	@test ! -e .git/hooks/pre-commit
	git config --local core.hooksPath .githooks

# Once in Keychain Access > Certificate Assistant > Create a Certificate:
# name "ACB Local", identity Self Signed Root, certificate type Code Signing.
# Use make sign SIGN_IDENTITY='ACB Local' to keep a stable identity across builds.
# The default is temporary ad hoc signing, with no Keychain changes.
SIGN_IDENTITY ?= -
sign: build
	@set -e; for app in bin/acb bin/acb-hook; do \
		codesign --force --timestamp=none --sign "$(SIGN_IDENTITY)" "$$app"; \
		codesign --verify --strict --verbose "$$app"; \
	done
