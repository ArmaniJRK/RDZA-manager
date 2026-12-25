#!/data/data/com.termux/files/usr/bin/bash
set -Eeuo pipefail

GITLAB_URL="git@gitlab.com:c4hwdp-group/rdza-rust-packet-manager.git"
GITHUB_URL="git@github.com:ArmaniJRK/RDZA-manager.git"

GITLAB_REMOTE="gitlab"
GITHUB_REMOTE="github"

# Gałąź GitHub używana przez istniejący PR #2
GITHUB_PR_BRANCH="sync/gitlab-rdza-tor"

die() {
    echo "[ERROR] $*" >&2
    exit 1
}

info() {
    echo "[RDZA-SYNC] $*"
}

command -v git >/dev/null || die "Brak Git."

ROOT="$(git rev-parse --show-toplevel 2>/dev/null)" \
    || die "Uruchom skrypt wewnątrz repozytorium."

cd "$ROOT"

BRANCH="$(git branch --show-current)"
[ -n "$BRANCH" ] || die "Detached HEAD — przełącz się na gałąź."

if [ -n "$(git status --porcelain)" ]; then
    die "Masz niezapisane zmiany. Zrób commit albo stash."
fi

# Ustawienie zdalnych repozytoriów.
if git remote get-url "$GITLAB_REMOTE" >/dev/null 2>&1; then
    git remote set-url "$GITLAB_REMOTE" "$GITLAB_URL"
else
    git remote add "$GITLAB_REMOTE" "$GITLAB_URL"
fi

if git remote get-url "$GITHUB_REMOTE" >/dev/null 2>&1; then
    git remote set-url "$GITHUB_REMOTE" "$GITHUB_URL"
else
    git remote add "$GITHUB_REMOTE" "$GITHUB_URL"
fi

info "Lokalna gałąź: $BRANCH"
info "Wysyłam lokalne zmiany do GitLaba..."

git push "$GITLAB_REMOTE" \
    "HEAD:refs/heads/$BRANCH"

info "Pobieram aktualny stan GitLaba..."
git fetch --prune "$GITLAB_REMOTE" \
    "+refs/heads/*:refs/remotes/$GITLAB_REMOTE/*"

git fetch "$GITLAB_REMOTE" --tags

info "Synchronizuję gałęzie GitLab -> GitHub..."

FAILED=0

while IFS= read -r REF; do
    NAME="${REF#refs/remotes/$GITLAB_REMOTE/}"

    [ "$NAME" = "HEAD" ] && continue

    info "Gałąź: $NAME"

    if git push "$GITHUB_REMOTE" \
        "$REF:refs/heads/$NAME"; then
        info "OK: $NAME"
    else
        echo "[WARN] Nie zsynchronizowano $NAME."
        echo "       Możliwa rozbieżna historia."
        FAILED=1
    fi
done < <(
    git for-each-ref \
        --format='%(refname)' \
        "refs/remotes/$GITLAB_REMOTE/"
)

info "Aktualizuję gałąź PR #2..."

if git show-ref --verify --quiet \
    "refs/remotes/$GITLAB_REMOTE/$BRANCH"; then

    if git push "$GITHUB_REMOTE" \
        "refs/remotes/$GITLAB_REMOTE/$BRANCH:refs/heads/$GITHUB_PR_BRANCH"; then
        info "Gałąź PR zaktualizowana."
    else
        echo "[WARN] Gałąź PR #2 ma rozbieżną historię."
        echo "       Nie wykonano force push."
        FAILED=1
    fi
fi

info "Synchronizuję tagi..."
git push "$GITHUB_REMOTE" --tags

info "Weryfikuję stan zdalnych repozytoriów..."
git fetch "$GITHUB_REMOTE" --prune

echo
git remote -v
echo

if [ "$FAILED" -ne 0 ]; then
    echo "[WARN] Synchronizacja częściowa."
    echo "Sprawdź ostrzeżenia o rozbieżnych gałęziach."
    exit 2
fi

info "Synchronizacja zakończona."
