#!/usr/bin/env bash
# Run an Azram Linux/Proton measurement with diagnostics outside the repository.
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: ./scripts/measure-linux.sh --game-dir DIR --proton DIR --compiler DLL [options]

Required:
  --game-dir DIR       Game folder containing MicrosoftGame.config
  --proton DIR         Proton installation directory
  --compiler DLL       Native x64 d3dcompiler_47.dll

Options:
  --vkd3d-dir DIR      Optional VKD3D-Proton x64 DLL directory
  --state-dir DIR      Proton state, cache and logs directory
  --profile NAME       AZRAM_PROFILE for this run
  --report DIR         Output report directory (default: ~/.local/share/azram/reports)
  --seconds SECONDS    Maximum run duration (default: 330)
  --warm-up            Warm shaders before the title starts
  --exe EXE            Windows Azram executable (default: target/.../azram.exe)
  --help               Show this help
EOF
}

fail() { printf 'Azram Linux measurement: %s\n' "$*" >&2; exit 2; }
script_dir=$(dirname -- "$(realpath -e -- "$0")")
repo_dir=$(dirname -- "$script_dir")
game_dir=''
proton_dir=''
compiler=''
vkd3d_dir=''
state_dir="${XDG_DATA_HOME:-$HOME/.local/share}/azram/proton"
profile=''
report_dir="${XDG_DATA_HOME:-$HOME/.local/share}/azram/reports"
seconds=330
warm_up=false
exe=''

while (($#)); do
    case "$1" in
        --game-dir|--proton|--compiler|--exe|--vkd3d-dir|--state-dir|--profile|--report)
            (($# >= 2)) || fail "$1 needs a value"
            case "$1" in
                --game-dir) game_dir=$2 ;;
                --proton) proton_dir=$2 ;;
                --compiler) compiler=$2 ;;
                --exe) exe=$2 ;;
                --vkd3d-dir) vkd3d_dir=$2 ;;
                --state-dir) state_dir=$2 ;;
                --profile) profile=$2 ;;
                --report) report_dir=$2 ;;
            esac
            shift 2
            ;;
        --seconds) seconds=$2; shift 2 ;;
        --warm-up) warm_up=true; shift ;;
        --help|-h) usage; exit 0 ;;
        *) fail "unknown option: $1" ;;
    esac
done

[[ -n "$game_dir" && -n "$proton_dir" && -n "$compiler" ]] || fail 'game-dir, proton and compiler are required'
report_dir=$(realpath -m -- "$report_dir")
mkdir -p -- "$report_dir"
run_id=$(date -u +%Y%m%dT%H%M%SZ)
run_dir="$report_dir/$run_id"
mkdir -p -- "$run_dir"

if [[ -z "$exe" ]]; then
    exe="$repo_dir/target/x86_64-pc-windows-msvc/release/azram.exe"
fi
if [[ ! -f "$exe" ]]; then
    fail 'Windows Azram executable missing; build with cargo xwin or use --exe through run-gta6-linux.sh'
fi

args=(
    --game-dir "$game_dir"
    --proton "$proton_dir"
    --compiler "$compiler"
    --exe "$exe"
    --state-dir "$state_dir"
    --diagnostics
    --report "$run_dir"
)
[[ -z "$vkd3d_dir" ]] || args+=(--vkd3d-dir "$vkd3d_dir")
[[ -z "$profile" ]] || args+=(--profile "$profile")
[[ "$warm_up" == true ]] && args+=(--warm-up)

export AZRAM_LOG=info
export AZRAM_FRAME_LOG=1
export AZRAM_CARD_METER=1

timeout --signal=TERM --kill-after=15s "$seconds" \
    bash "$script_dir/run-gta6-linux.sh" "${args[@]}" \
    >"$run_dir/stdout.log" 2>"$run_dir/stderr.log" || status=$?
status=${status:-0}
printf 'run_id: %s\nstatus: %s\nprofile: %s\nreport: %s\n' \
    "$run_id" "$status" "${profile:-base}" "$run_dir" | tee "$run_dir/summary.txt"
