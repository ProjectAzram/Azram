#!/usr/bin/env bash
# Linux entry point for Azram. It forwards to the Proton/Steam compatibility launcher.
set -euo pipefail
script_dir=$(dirname -- "$(realpath -e -- "$0")")
exec bash "$script_dir/scripts/run-gta6-linux.sh" "$@"
