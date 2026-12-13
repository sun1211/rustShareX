#!/usr/bin/env bash
# Removes every generated file of this checkout: all paths that .gitignore matches (cargo build output, spike build
# output, node_modules, E2E and test output, downloaded spike assets, .DS_Store).
#
# Safe by construction:
#   - it only ever deletes paths that `git clean -X` reports (ignored paths), so tracked files and your uncommitted
#     work are never touched;
#   - it skips any ignored path that still contains a tracked file (a force-added file);
#   - it always keeps target/parity (the Electron and Rust pictures of the layout comparison) and every agent worktree
#     under .claude/worktrees (they can hold unmerged work);
#   - it lists what it will remove with sizes and asks before deleting (use --dry-run to only list, --yes to skip
#     the question).
#
# Usage: scripts/clean.sh [--dry-run] [--yes] [--keep-assets] [--help]
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: scripts/clean.sh [--dry-run] [--yes] [--keep-assets]

Always kept: target/parity (layout comparison pictures) and the agent worktrees in .claude/worktrees.

  --dry-run      list what would be removed, remove nothing
  --yes          do not ask for confirmation (needed when stdin is not a terminal)
  --keep-assets  keep what is slow to get back: downloaded spike assets (fonts, models, ONNX runtime, tessdata,
                 sample pictures), fixtures/sxcu-public, target/ts-oracle (needs Node + pnpm) and
                 target/fake-ffmpeg. Everything else is removed.
  --help         show this text
EOF
}

dry_run=0
assume_yes=0
keep_assets=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) dry_run=1 ;;
    --yes | -y) assume_yes=1 ;;
    --keep-assets) keep_assets=1 ;;
    --help | -h) usage; exit 0 ;;
    *) echo "unknown option: $arg" >&2; usage >&2; exit 2 ;;
  esac
done

# Work from the repository root so every path git prints is relative to it.
root=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "not inside a git repository" >&2; exit 1; }
cd "$root"

# The paths to keep that exist now. The parity pictures and the agent worktrees always stay.
shopt -s nullglob
assets=()
for a in target/parity/ .claude/worktrees/*/; do
  assets+=("${a%/}")
done
# Slow to get back (network downloads, a Node toolchain): kept only by --keep-assets.
if [ "$keep_assets" -eq 1 ]; then
  for a in spikes/*/fonts spikes/*/models spikes/*/ortlib spikes/*/tessdata spikes/*/out spikes/*/fixtures/*.png \
    fixtures/sxcu-public target/ts-oracle target/fake-ffmpeg; do
    assets+=("$a")
  done
fi
shopt -u nullglob

# True when $1 is exactly one of the assets.
is_asset() {
  local a
  for a in ${assets[@]+"${assets[@]}"}; do
    [ "$a" = "$1" ] && return 0
  done
  return 1
}

# True when some asset lives inside the folder $1.
has_asset_below() {
  local a
  for a in ${assets[@]+"${assets[@]}"}; do
    case "$a" in "$1"/*) return 0 ;; esac
  done
  return 1
}

# Human-readable size from kilobytes.
human() {
  awk -v k="$1" 'BEGIN {
    if (k >= 1048576) printf "%.1f GB", k / 1048576;
    else if (k >= 1024) printf "%.1f MB", k / 1024;
    else printf "%d KB", k;
  }'
}

# One path to delete per array slot, with its size in the parallel array.
paths=()
sizes=()
skipped_tracked=0
kept_assets=0

add_path() {
  local p="$1"
  # Refuse anything that could leave the repository or is empty; git never prints these, but rm -rf deserves a guard.
  case "$p" in "" | /* | .. | ../* | */../* | .) return 0 ;; esac
  # An ignored path that still holds a tracked file must stay.
  if [ -n "$(git ls-files -- "$p" | head -n 1)" ]; then
    echo "skip (contains tracked files): $p" >&2
    skipped_tracked=$((skipped_tracked + 1))
    return 0
  fi
  paths+=("$p")
  sizes+=("$(du -sk -- "$p" 2>/dev/null | cut -f1)")
}

# Decide one candidate. A folder that holds an asset is opened and its children are decided one by
# one (git reports a folder as a single path whenever everything in it is ignored, so `spikes` or `target` may hide
# assets); anything else is deleted whole.
consider() {
  local p="$1" child
  if is_asset "$p"; then
    kept_assets=$((kept_assets + 1))
    return 0
  fi
  if [ -d "$p" ] && [ ! -L "$p" ] && has_asset_below "$p"; then
    while IFS= read -r child; do
      consider "$p/$child"
    done < <(ls -A "$p")
    return 0
  fi
  add_path "$p"
}

# `git clean -n -d -X` prints "Would remove <path>" for every ignored path (directories with a trailing slash).
# A nested checkout gives "Would skip repository <path>" instead: that line names nothing to delete.
while IFS= read -r line; do
  case "$line" in "Would remove "*) ;; *) continue ;; esac
  p="${line#Would remove }"
  consider "${p%/}"
done < <(git -c core.quotepath=off clean -n -d -X)

if [ "${#paths[@]}" -eq 0 ]; then
  echo "Nothing to clean."
  exit 0
fi

# Show the biggest first (the pipe runs in a subshell, so the total is summed separately below).
for i in "${!paths[@]}"; do
  printf '%s\t%s\n' "${sizes[$i]:-0}" "${paths[$i]}"
done | sort -rn | while IFS=$'\t' read -r k p; do
  printf '  %10s  %s\n' "$(human "$k")" "$p"
done
total=0
for s in "${sizes[@]}"; do total=$((total + ${s:-0})); done
echo
echo "${#paths[@]} paths, $(human "$total") in total."
[ "$kept_assets" -gt 0 ] && echo "kept $kept_assets path(s) that are always kept or slow to restore."
[ "$skipped_tracked" -gt 0 ] && echo "skipped $skipped_tracked path(s) that contain tracked files."

if [ "$dry_run" -eq 1 ]; then
  echo "Dry run: nothing removed."
  exit 0
fi

# Ask unless --yes; without a terminal there is nobody to ask, so refuse.
if [ "$assume_yes" -ne 1 ]; then
  if [ ! -t 0 ]; then
    echo "stdin is not a terminal: pass --yes to delete, or --dry-run to list." >&2
    exit 1
  fi
  printf 'Delete these paths? [y/N] '
  read -r answer
  case "$answer" in y | Y | yes | YES) ;; *) echo "Aborted."; exit 1 ;; esac
fi

free_before=$(df -k . | awk 'NR == 2 {print $4}')
failed=0
for p in "${paths[@]}"; do
  # Finder or a program still closing can write into a folder while it is being deleted ("Directory not empty"): wait a
  # moment and try once more. A path that still cannot be deleted is reported and the others are cleaned all the same.
  rm -rf -- "$p" 2>/dev/null || { sleep 1; rm -rf -- "$p"; } || failed=$((failed + 1))
done
free_after=$(df -k . | awk 'NR == 2 {print $4}')

echo "Removed $((${#paths[@]} - failed)) of ${#paths[@]} paths. Free space: $(human "$free_before") -> $(human "$free_after")."
echo "Rebuild with: export PATH=\"\$HOME/.cargo/bin:\$PATH\" CARGO_INCREMENTAL=0 && cargo build --workspace"
# A path left behind is a failure the caller must see.
[ "$failed" -eq 0 ] || { echo "$failed path(s) could not be removed: close what uses them and run this again." >&2; exit 1; }
