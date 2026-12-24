.PHONY: help check test bench run run-tui demo fmt doc

help:
	@printf 'Usage: make <target>\n\n'
	@printf '  check     run the repo checks and cargo checks (see scripts/check-all.sh)\n'
	@printf '  test      run the workspace tests\n'
	@printf '  bench     run the benchmarks\n'
	@printf '  demo      load demo data into LOGFORGE_DB (or the default DB) and search it\n'
	@printf '  run       build and launch the desktop application\n'
	@printf '  run-tui   build and launch the terminal interface\n'
	@printf '  fmt       format the workspace\n'
	@printf '  doc       build the API documentation with warnings denied\n'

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
