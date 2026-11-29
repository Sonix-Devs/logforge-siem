#!/usr/bin/env bash
set -euo pipefail

cargo bench --package logforge-cli --bench pipeline_bench
