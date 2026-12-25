#!/usr/bin/env bash
# RDZA three-node sync agent: local Termux <-> GitHub <-> GitLab.
# Fast-forward only. Never force-push, delete refs, or merge unrelated histories.
set -Eeuo pipefail

BRANCH="${RDZA_SYNC_BRANCH:-automation/rdza-sync-agent-live}"
GITHUB_REMOTE="${RDZA_GITHUB_REMOTE:-github}"
GITLAB_REMOTE="${RDZA_GITLAB_REMOTE:-gitlab}"
INTERVAL="${RDZA_SYNC_INTERVAL:-20}"
ROOT="${RDZA_LOCAL_REPO:-$(git rev-parse --show-toplevel 2>/dev/null || pwd)}"
STATE="${RDZA_SYNC_STATE:-$HOME/.local/state/rdza-sync-agent-live}"
LOG="$STATE/agent.log"
LOCK="$STATE/lock"

mkdir -p "$STATE"
if ! mkdir "$LOCK" 2>/dev/null; then
  echo "RDZA sync agent already running (or stale lock: $LOCK)" >&2
  exit 1
fi
cleanup() { rmdir "$LOCK" 2>/dev/null || true; }
trap cleanup EXIT INT TERM

cd "$ROOT"
log() { printf '[%s] %s\n' "$(date -Is)" "$*" | tee -a "$LOG"; }
die() { log "FATAL: $*"; exit 1; }

git rev-parse --is-inside-work-tree >/dev/null 2>&1 || die "not inside a Git worktree"
CURRENT="$(git branch --show-current)"
[[ "$CURRENT" == "$BRANCH" ]] || die "switch to $BRANCH first (current: $CURRENT)"
[[ "$INTERVAL" =~ ^[0-9]+$ ]] && (( INTERVAL >= 20 )) || die "interval must be an integer >= 20 seconds"
git remote get-url "$GITHUB_REMOTE" >/dev/null 2>&1 || die "missing Git remote: $GITHUB_REMOTE"
git remote get-url "$GITLAB_REMOTE" >/dev/null 2>&1 || die "missing Git remote: $GITLAB_REMOTE"

LOCAL_FORMAT="$(git rev-parse --show-object-format)"
[[ "$LOCAL_FORMAT" == "sha256" ]] || die "expected local SHA-256 object format; got $LOCAL_FORMAT"

# Auto-commit only project source, docs and CI configuration. Secrets, keys,
# build outputs and arbitrary untracked files are never staged.
commit_allowlisted_changes() {
  local paths=(src docs scripts tests examples benches Cargo.toml Cargo.lock README.md CHANGELOG.md .gitignore .github .gitlab-ci.yml)
  local existing=() p
  for p in "${paths[@]}"; do [[ -e "$p" ]] && existing+=("$p"); done
  (("${#existing[@]}" == 0)) && return 0
  git add -A -- "${existing[@]}" || return 1
  git reset -q -- ':(glob)**/.env' ':(glob)**/.env.*' ':(glob)**/*.pem' ':(glob)**/*.key' ':(glob)**/*.p12' ':(glob)**/*.pfx' ':(glob)**/*.jks' ':(glob)**/*keystore*' ':(glob)**/*secret*' ':(glob)**/*credentials*' ':(glob)**/target/**' ':(glob)**/dist/**' 2>/dev/null || true
  if ! git diff --cached --quiet; then
    git -c user.name="RDZA Sync Agent" -c user.email="rdza-sync-agent@users.noreply.github.com" \
      commit -m "chore(sync-agent): commit allowlisted project changes" || return 1
    log "committed allowlisted local changes"
  fi
  # Do not merge over edits outside the allowlist.
  if [[ -n "$(git status --porcelain --untracked-files=all)" ]]; then
    log "uncommitted files outside the allowlist remain; cycle paused"
    return 2
  fi
}

remote_head() {
  local remote="$1" line oid
  line="$(git ls-remote --heads "$remote" "refs/heads/$BRANCH" 2>/dev/null)" || return 1
  oid="${line%%[[:space:]]*}"
  [[ -n "$oid" ]] || return 2
  [[ "${#oid}" == 64 ]] || return 3
  printf '%s' "$oid"
}

ensure_branch_on_remote() {
  local remote="$1" oid rc
  if oid="$(remote_head "$remote")"; then
    log "$remote branch exists at ${oid:0:12}"
    return 0
  else
    rc=$?
    [[ "$rc" == 2 ]] || die "cannot inspect $remote branch (remote/auth/network/object format error)"
    log "$remote branch missing; creating it from local $BRANCH"
    git push "$remote" "HEAD:refs/heads/$BRANCH" || return 1
  fi
}

sync_cycle() {
  local remote ref oid
  commit_allowlisted_changes || return $?

  for remote in "$GITHUB_REMOTE" "$GITLAB_REMOTE"; do
    ensure_branch_on_remote "$remote" || { log "could not initialize $remote"; return 1; }
    git fetch --no-tags "$remote" "refs/heads/$BRANCH:refs/remotes/$remote/$BRANCH" || {
      log "fetch failed from $remote"; return 1;
    }
    ref="refs/remotes/$remote/$BRANCH"
    oid="$(git rev-parse "$ref")"
    [[ "${#oid}" == 64 ]] || { log "$remote returned a non-SHA-256 ref"; return 1; }
    if git merge-base --is-ancestor HEAD "$ref"; then
      git merge --ff-only "$ref" || return 1
      log "fast-forwarded local branch from $remote"
    elif git merge-base --is-ancestor "$ref" HEAD; then
      log "$remote is behind local branch"
    else
      log "DIVERGENCE: $remote/$BRANCH is not fast-forward compatible; no push performed"
      return 1
    fi
  done

  for remote in "$GITHUB_REMOTE" "$GITLAB_REMOTE"; do
    git push "$remote" "HEAD:refs/heads/$BRANCH" || {
      log "push to $remote failed; next cycle will retry safely"; return 1;
    }
    log "pushed $BRANCH to $remote"
  done
  log "cycle complete; all three branch tips are synchronized"
}

log "starting three-repository agent on $BRANCH; interval=${INTERVAL}s"
while true; do
  if [[ -e "$STATE/stop" ]]; then
    rm -f "$STATE/stop"
    log "stop requested"
    break
  fi
  if ! sync_cycle; then
    log "cycle stopped safely; will retry after ${INTERVAL}s"
  fi
  sleep "$INTERVAL"
done
