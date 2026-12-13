#!/usr/bin/env bash
# Removes every generated file of this checkout, and the leftovers its tests make outside it:
#   1. every path .gitignore matches: in the checkout and inside each agent worktree under .claude/worktrees (cargo build
#      output, spike build output, node_modules, E2E and test output, downloaded spike assets, .DS_Store);
#   2. the test folders in the system temp folder ($TMPDIR, else /tmp): sharex-*, sx-*, xtask-*, sxcu-* and parity-*
#      that belong to you and that nothing has written to for an hour.
#
# Safe by construction:
#   - it only ever deletes paths that `git clean -X` reports (ignored paths), so tracked files and your uncommitted
#     work are never touched;
#   - it skips any ignored path that still contains a tracked file (a force-added file);
#   - it always keeps target/parity (the Electron and Rust pictures of the layout comparison) and every agent worktree
#     under .claude/worktrees (they can hold unmerged work); inside a worktree only its ignored files are removed, and a
#     folder whose git link is gone is left alone entirely (git would mistake it for this checkout);
#   - a temp folder is only removed when it has this project's name prefix, is yours, and nothing in it changed during
#     the last hour (a running test or app may still use it);
#   - it lists what it will remove with sizes and asks before deleting (use --dry-run to only list, --yes to skip
#     the question).
#
# Usage: scripts/clean.sh [--dry-run] [--yes] [--keep-assets] [--help]
set -euo pipefail

# Minutes without any change after which a temp folder counts as left behind (a running test writes more often).
temp_min_age=60
# Name prefixes of what this project's tests and tools create in the temp folder (see `temp_dir().join(...)` in the code).
temp_prefixes=(sharex- sx- xtask- sxcu- parity-)

usage() {
  cat <<'EOF'
Usage: scripts/clean.sh [--dry-run] [--yes] [--keep-assets]

Removes the generated files of this checkout and of each agent worktree in .claude/worktrees, and the test leftovers
in the system temp folder (sharex-*, sx-*, xtask-*, sxcu-*, parity-*; yours, unchanged for an hour).

Always kept: target/parity (layout comparison pictures) and the agent worktrees themselves in .claude/worktrees (only
their generated files go; their own work stays).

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
# One option per word; a word the script does not know stops it before anything is looked at.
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

shopt -s nullglob

# The agent worktrees that are real git worktrees: their generated files are cleaned too.
worktrees=()
for d in .claude/worktrees/*/; do
  d="${d%/}"
  # A linked worktree has a `.git` entry; a folder without one lost its git link and may hold somebody's work.
  [ -e "$d/.git" ] || continue
  # git must name exactly this folder as the top of its repository; otherwise `git -C` would act on this checkout.
  [ "$(git -C "$d" rev-parse --show-toplevel 2>/dev/null)" -ef "$d" ] || continue
  worktrees+=("$d")
done

# The folders whose generated files are decided: this checkout (empty prefix) and each worktree.
prefixes=("")
for d in ${worktrees[@]+"${worktrees[@]}"}; do
  prefixes+=("$d/")
done

# The paths to keep that exist now. The parity pictures (of the checkout and of each worktree) always stay.
assets=()
for pre in "${prefixes[@]}"; do
  assets+=("${pre}target/parity")
done
# Every agent worktree folder stays whole, a real worktree or not; a real one is opened below to clean its generated files.
for d in .claude/worktrees/*/; do
  assets+=("${d%/}")
done
# Slow to get back (network downloads, a Node toolchain): kept only by --keep-assets.
if [ "$keep_assets" -eq 1 ]; then
  for pre in "${prefixes[@]}"; do
    for a in ${pre}spikes/*/fonts ${pre}spikes/*/models ${pre}spikes/*/ortlib ${pre}spikes/*/tessdata ${pre}spikes/*/out \
      ${pre}spikes/*/fixtures/*.png ${pre}fixtures/sxcu-public ${pre}target/ts-oracle ${pre}target/fake-ffmpeg; do
      assets+=("$a")
    done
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
# The folder whose ignored paths are being decided: "." is this checkout, anything else a worktree (relative to the root).
scan_base="."

add_path() {
  local p="$1" rel="$1"
  # Refuse anything that could leave the repository or is empty; rm -rf deserves a guard. A trailing `/..` counts too:
  # git run inside a folder that lost its git link names the folder above it as "../".
  case "$p" in "" | /* | .. | ../* | */../* | */.. | .) return 0 ;; esac
  # Inside a worktree the tracked-file question goes to that worktree's own index, with the path relative to it.
  if [ "$scan_base" != "." ]; then
    rel="${p#"$scan_base"/}"
  fi
  # An ignored path that still holds a tracked file must stay.
  if [ -n "$(git -C "$scan_base" ls-files -- "$rel" | head -n 1)" ]; then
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

# Decide every ignored path of one checkout ($1: "." or a worktree folder).
# `git clean -n -d -X` prints "Would remove <path>" for every ignored path (directories with a trailing slash).
# A nested checkout gives "Would skip repository <path>" instead: that line names nothing to delete.
scan_ignored() {
  local line p
  scan_base="$1"
  while IFS= read -r line; do
    case "$line" in "Would remove "*) ;; *) continue ;; esac
    p="${line#Would remove }"
    p="${p%/}"
    # Paths are decided relative to the root, so a worktree's paths get its folder in front.
    if [ "$scan_base" = "." ]; then
      consider "$p"
    else
      consider "$scan_base/$p"
    fi
  done < <(git -C "$scan_base" -c core.quotepath=off clean -n -d -X)
}

scan_ignored .
for d in ${worktrees[@]+"${worktrees[@]}"}; do
  scan_ignored "$d"
done

# The test leftovers in the temp folder: one array slot per entry, plus a count and a size per name prefix for the list.
temp_root="${TMPDIR:-/tmp}"
temp_root="${temp_root%/}"
temp_paths=()
temp_count=()
temp_kb=()
temp_recent=0
for i in "${!temp_prefixes[@]}"; do
  temp_count[i]=0
  temp_kb[i]=0
done

# The find test for "name starts with one of the prefixes": -name 'a*' -o -name 'b*' ...
name_test=()
for prefix in "${temp_prefixes[@]}"; do
  name_test+=(-o -name "${prefix}*")
done
# The first element is a stray -o: drop it.
name_test=("${name_test[@]:1}")

# A missing folder, or TMPDIR="/" (which leaves an empty name), has nothing to scan.
if [ -n "$temp_root" ] && [ -d "$temp_root" ]; then
  # Only direct children, only yours: another user's folder in a shared /tmp is none of this script's business.
  while IFS= read -r -d '' p; do
    # A change inside the quiet period means a test or app may still use the entry: leave it.
    if [ -n "$(find "$p" -mmin "-$temp_min_age" 2>/dev/null | head -n 1)" ]; then
      temp_recent=$((temp_recent + 1))
      continue
    fi
    kb=$(du -sk -- "$p" 2>/dev/null | cut -f1)
    temp_paths+=("$p")
    # Count it under the first prefix its name starts with.
    for i in "${!temp_prefixes[@]}"; do
      case "${p##*/}" in
        "${temp_prefixes[$i]}"*)
          temp_count[i]=$((temp_count[i] + 1))
          temp_kb[i]=$((temp_kb[i] + ${kb:-0}))
          break
          ;;
      esac
    done
  done < <(find "$temp_root" -mindepth 1 -maxdepth 1 -user "$(id -un)" \( "${name_test[@]}" \) -print0 2>/dev/null)
fi

# Nothing found anywhere: say so in one line (the tests rely on this exact text).
if [ "${#paths[@]}" -eq 0 ] && [ "${#temp_paths[@]}" -eq 0 ]; then
  echo "Nothing to clean."
  exit 0
fi

# Show the biggest first (the pipe runs in a subshell, so the total is summed separately below).
for i in ${paths[@]+"${!paths[@]}"}; do
  printf '%s\t%s\n' "${sizes[$i]:-0}" "${paths[$i]}"
done | sort -rn | while IFS=$'\t' read -r k p; do
  printf '  %10s  %s\n' "$(human "$k")" "$p"
done
# The temp leftovers are many small folders: one line per prefix instead of one per folder.
total=0
for s in ${sizes[@]+"${sizes[@]}"}; do total=$((total + ${s:-0})); done
for i in "${!temp_prefixes[@]}"; do
  [ "${temp_count[$i]}" -gt 0 ] || continue
  printf '  %10s  %s/%s* (%d old folders or files)\n' "$(human "${temp_kb[$i]}")" "$temp_root" "${temp_prefixes[$i]}" \
    "${temp_count[$i]}"
  total=$((total + temp_kb[i]))
done
echo
echo "$((${#paths[@]} + ${#temp_paths[@]})) paths, $(human "$total") in total."
[ "$kept_assets" -gt 0 ] && echo "kept $kept_assets path(s) that are always kept or slow to restore."
[ "$skipped_tracked" -gt 0 ] && echo "skipped $skipped_tracked path(s) that contain tracked files."
[ "$temp_recent" -gt 0 ] && echo "kept $temp_recent temp folder(s) changed within the last $temp_min_age minutes (maybe in use)."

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

failed=0

# Deletes one path. Finder or a program still closing can write into a folder while it is being deleted ("Directory not
# empty"): wait a moment and try once more. A path that still cannot be deleted is counted and the others are cleaned
# all the same.
remove_path() {
  rm -rf -- "$1" 2>/dev/null || { sleep 1; rm -rf -- "$1"; } || failed=$((failed + 1))
}

free_before=$(df -k . | awk 'NR == 2 {print $4}')
for p in ${paths[@]+"${paths[@]}"}; do
  remove_path "$p"
done
for p in ${temp_paths[@]+"${temp_paths[@]}"}; do
  remove_path "$p"
done
free_after=$(df -k . | awk 'NR == 2 {print $4}')

removed_total=$((${#paths[@]} + ${#temp_paths[@]}))
echo "Removed $((removed_total - failed)) of $removed_total paths. Free space: $(human "$free_before") -> $(human "$free_after")."
echo "Rebuild with: export PATH=\"\$HOME/.cargo/bin:\$PATH\" CARGO_INCREMENTAL=0 && cargo build --workspace"
# A path left behind is a failure the caller must see.
[ "$failed" -eq 0 ] || { echo "$failed path(s) could not be removed: close what uses them and run this again." >&2; exit 1; }
