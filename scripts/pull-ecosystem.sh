#!/usr/bin/env bash
# Sinkronisasi semua repo ekosistem Pakem Framework berdasarkan versi/tag GitHub.
# Pemakaian:
#   ./scripts/pull-ecosystem.sh              # fetch tags + git pull --ff-only di branch aktif tiap repo
#   ./scripts/pull-ecosystem.sh --tag        # fetch tags + checkout tag versi rilis terbaru (detached HEAD)
#   ./scripts/pull-ecosystem.sh --dry-run    # cek status & tag terbaru tanpa mengubah file lokal
#   ./scripts/pull-ecosystem.sh --root PATH  # tentukan direktori induk repo (default: parent dari framework/)

set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
MODE="branch"
DRY_RUN=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag)
      MODE="tag"
      shift
      ;;
    --branch)
      MODE="branch"
      shift
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --root)
      ROOT_DIR="$2"
      shift 2
      ;;
    -h|--help)
      sed -n '2,8p' "$0"
      exit 0
      ;;
    *)
      echo "Opsi tidak dikenal: $1 (pakai --help untuk panduan)"
      exit 1
      ;;
  esac
done

REPOS=(
  "framework"
  "pakem-orm"
  "pakem-derive"
  "pakem-blade"
  "pakem-live"
  "indonesia-script"
  "canting"
  "pakem"
  "docs"
  ".github"
  "examples-contact-manager"
)

echo "=== Pakem Ecosystem Sync (mode: $MODE, dry-run: $DRY_RUN) ==="
echo "Root: $ROOT_DIR"
echo ""
printf "%-25s %-10s %-12s %-12s %s\n" "REPO" "BRANCH" "LOCAL_TAG" "LATEST_TAG" "STATUS"
printf "%-25s %-10s %-12s %-12s %s\n" "-------------------------" "----------" "------------" "------------" "------"

for repo in "${REPOS[@]}"; do
  repo_path="$ROOT_DIR/$repo"
  if [[ ! -d "$repo_path/.git" ]]; then
    printf "%-25s %-10s %-12s %-12s %s\n" "$repo" "-" "-" "-" "SKIP (belum di-clone)"
    continue
  fi

  branch="$(git -C "$repo_path" branch --show-current)"
  [[ -z "$branch" ]] && branch="(detached)"
  local_tag="$(git -C "$repo_path" describe --tags --abbrev=0 2>/dev/null || echo "-")"

  if ! git -C "$repo_path" fetch origin --tags --prune >/dev/null 2>&1; then
    printf "%-25s %-10s %-12s %-12s %s\n" "$repo" "$branch" "$local_tag" "?" "ERR (fetch gagal)"
    continue
  fi

  latest_tag="$(git -C "$repo_path" tag -l 'v*' --sort=-v:refname | head -n 1)"
  [[ -z "$latest_tag" ]] && latest_tag="-"

  dirty="$(git -C "$repo_path" status --porcelain)"
  if [[ -n "$dirty" ]]; then
    printf "%-25s %-10s %-12s %-12s %s\n" "$repo" "$branch" "$local_tag" "$latest_tag" "SKIP (ada perubahan lokal)"
    continue
  fi

  if [[ "$DRY_RUN" -eq 1 ]]; then
    if [[ "$MODE" == "tag" && "$latest_tag" != "-" && "$local_tag" != "$latest_tag" ]]; then
      status="DRY: checkout $latest_tag"
    elif [[ "$MODE" == "branch" && "$branch" != "(detached)" ]]; then
      behind="$(git -C "$repo_path" rev-list --count "HEAD..origin/$branch" 2>/dev/null || echo "0")"
      if [[ "$behind" -gt 0 ]]; then
        status="DRY: pull ($behind commit baru)"
      else
        status="OK (up-to-date)"
      fi
    else
      status="OK (up-to-date)"
    fi
    printf "%-25s %-10s %-12s %-12s %s\n" "$repo" "$branch" "$local_tag" "$latest_tag" "$status"
    continue
  fi

  if [[ "$MODE" == "tag" ]]; then
    if [[ "$latest_tag" == "-" ]]; then
      status="SKIP (belum ada tag v*)"
    elif [[ "$local_tag" == "$latest_tag" ]]; then
      status="OK (sudah di $latest_tag)"
    else
      if git -C "$repo_path" checkout --quiet "tags/$latest_tag"; then
        local_tag="$latest_tag"
        status="OK (checkout $latest_tag)"
      else
        status="ERR (checkout gagal)"
      fi
    fi
  else
    if [[ "$branch" == "(detached)" ]]; then
      status="SKIP (detached HEAD)"
    else
      if git -C "$repo_path" pull --ff-only --quiet origin "$branch"; then
        local_tag="$(git -C "$repo_path" describe --tags --abbrev=0 2>/dev/null || echo "-")"
        status="OK (pulled $branch)"
      else
        status="ERR (diverged / pull gagal)"
      fi
    fi
  fi

  printf "%-25s %-10s %-12s %-12s %s\n" "$repo" "$branch" "$local_tag" "$latest_tag" "$status"
done
