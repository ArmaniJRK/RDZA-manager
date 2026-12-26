#!/data/data/com.termux/files/usr/bin/bash
set -Eeuo pipefail

GITLAB="gitlab"
GITHUB="github"
PR_BRANCH="sync/gitlab-rdza-tor"

die() {
    echo "[ERROR] $*" >&2
    exit 1
}

info() {
    echo "[RDZA-SYNC] $*"
}

ROOT="$(git rev-parse --show-toplevel)" || die "Nie jesteś w repozytorium."
cd "$ROOT"

[[ -z "$(git status --porcelain)" ]] || die "Najpierw zapisz lub schowaj zmiany."

# Sprawdzenie remote
git remote get-url "$GITLAB" >/dev/null || die "Brak remote GitLab."
git remote get-url "$GITHUB" >/dev/null || die "Brak remote GitHub."

# Pobieranie prawdziwych gałęzi
info "Pobieranie GitLaba..."
git fetch "$GITLAB" '+refs/heads/*:refs/remotes/gitlab/*'

info "Pobieranie GitHuba..."
git fetch "$GITHUB" '+refs/heads/*:refs/remotes/github/*'

# Kopia bezpieczeństwa
BACKUP="$HOME/rdza-backup-$(date +%Y%m%d-%H%M%S).bundle"
git bundle create "$BACKUP" --all
git bundle verify "$BACKUP"

info "Backup: $BACKUP"

# Raport gałęzi
echo
echo "=== GITLAB ==="
git ls-remote --heads "$GITLAB"

echo
echo "=== GITHUB ==="
git ls-remote --heads "$GITHUB"

echo
echo "=== ROZBIEŻNOŚĆ MAIN ==="
git rev-list --left-right --count \
    "refs/remotes/$GITLAB/main...refs/remotes/$GITHUB/main"

# Bezpieczne aktualizowanie wyłącznie fast-forward
push_branch() {
    local branch="$1"
    local source="refs/remotes/$GITLAB/$branch"
    local target="refs/heads/$branch"

    git show-ref --verify --quiet "$source" || return 0

    if git show-ref --verify --quiet "refs/remotes/$GITHUB/$branch"; then
        if ! git merge-base --is-ancestor \
            "refs/remotes/$GITHUB/$branch" "$source"; then
            echo "[WARN] Rozbieżna historia: $branch — pomijam."
            return 1
        fi
    fi

    git push "$GITHUB" "$source:$target"
}

info "Synchronizacja wspólnych i nowych gałęzi GitLaba..."

FAILED=0

while IFS= read -r branch; do
    [[ -z "$branch" || "$branch" == "HEAD" ]] && continue
    push_branch "$branch" || FAILED=1
done < <(
    git for-each-ref \
      --format='%(refname:strip=3)' \
      "refs/remotes/$GITLAB/"
)

# Tagów nie nadpisujemy
info "Wysyłanie brakujących tagów..."
git push "$GITHUB" --tags

echo
if [[ "$FAILED" -ne 0 ]]; then
    echo "[WARN] Synchronizacja częściowa."
    echo "Rozbieżne gałęzie wymagają ręcznego uzgodnienia."
    exit 2
fi

info "Synchronizacja fast-forward zakończona."
echo "Gałęzie GitHuba nieobecne na GitLabie pozostają nietknięte."
