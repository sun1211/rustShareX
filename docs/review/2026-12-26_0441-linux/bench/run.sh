#!/usr/bin/env bash
# Reproduces the measurements of this report. Run from the repository root after
#   cargo build --release -p sharex-desktop
# usage: docs/review/2026-12-26_0441-linux/bench/run.sh resource|phases|extra
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
bin="$PWD/target/release/sharex-desktop"
desktop() { xvfb-run -a -s "-screen 0 1920x1080x24 -noreset" dbus-run-session -- ./scripts/ci/linux-session.sh bash -c "picom >/dev/null 2>&1 & sleep 2; $1"; }
case "$1" in
resource)
    # the project's own tool; linux-tools.py stands in for the macOS programs it calls
    tools="$PWD/target/linux-tools"; mkdir -p "$tools"
    for n in footprint physfoot ps lsof top sw_vers sysctl system_profiler lsappinfo inject axclose winlist; do
        ln -sf "$PWD/docs/review/2026-12-26_1101_app-resource-linux/linux-tools.py" "$tools/$n"
    done
    desktop "export PATH=$tools:\$PATH RR_TOOLS=$tools
        for s in size start-silent start-window wake-main idle-real idle-window hotkey-real peak-real soak-real; do
            echo \"== \$s\"; cargo xtask resource --scenario \$s --bin $bin --out $PWD/target/resource --quiet-wait 0 || echo \"FAILED \$s\"
        done
        cargo xtask resource --check --out $PWD/target/resource || true"
    ;;
phases)
    desktop "python3 $here/phases.py $bin $PWD/target/phases"
    ;;
extra)
    desktop "python3 $here/phases.py $bin $PWD/target/phases-extra extra"
    ;;
esac
