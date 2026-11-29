.PHONY: check test bench run run-tui demo fmt doc

check:
	./scripts/check-all.sh

test:
	cargo test --workspace --all-targets

bench:
	./scripts/bench.sh

run:
	cargo run --release --package logforge-cli --bin logforge -- gui

run-tui:
	cargo run --release --package logforge-cli --bin logforge -- tui

demo:
	./scripts/demo.sh

fmt:
	cargo fmt --all

doc:
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
