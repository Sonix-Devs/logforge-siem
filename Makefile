.PHONY: check test bench run demo fmt doc

check:
	./scripts/check-all.sh

test:
	cargo test --workspace --all-targets

bench:
	./scripts/bench.sh

run:
	cargo run --package logforge-cli --bin logforge -- tui

demo:
	./scripts/demo.sh

fmt:
	cargo fmt --all

doc:
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
