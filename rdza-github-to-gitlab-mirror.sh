
#!/data/data/com.termux/files/usr/bin/bash
set -Eeuo pipefail

GITHUB="git@github.com:ArmaniJRK/RDZA-manager.git"
GITLAB="git@gitlab.com:c4hwdp-group/rdza-rust-packet-manager.git"

BACKUP="$HOME/rdza-gitlab-backup-$(date +%Y%m%d-%H%M%S).git"
MIRROR="$HOME/rdza-github-source-mirror.git"

echo "=== RDZA: GITHUB -> GITLAB MIRROR ==="
echo "Źródło: GitHub"
echo "Cel: GitLab"
echo
echo "UWAGA: GitLab zostanie dopasowany 1:1 do GitHuba."
echo "Dodatkowe gałęzie i tagi GitLaba mogą zostać usunięte."
echo

read -r -p 'Wpisz MIRROR, aby kontynuować: ' CONFIRM
[[ "$CONFIRM" == "MIRROR" ]] || exit 1

[[ ! -e "$BACKUP" ]] || exit 1
[[ ! -e "$MIRROR" ]] || exit 1

echo "[1/4] Kopia bezpieczeństwa GitLaba..."
git clone --mirror "$GITLAB" "$BACKUP"

echo "[2/4] Pobieranie pełnego mirror GitHuba..."
git clone --mirror "$GITHUB" "$MIRROR"

echo "[3/4] Kontrola gałęzi źródłowych..."
git --git-dir="$MIRROR" for-each-ref \
  --format='%(refname) %(objectname)' refs/heads refs/tags

echo
read -r -p 'Wpisz PUSH, aby nadpisać referencje GitLaba: ' PUSH
[[ "$PUSH" == "PUSH" ]] || {
  echo "Przerwano. Kopia bezpieczeństwa pozostaje."
  exit 0
}

echo "[4/4] Synchronizacja 1:1..."
git --git-dir="$MIRROR" push --mirror "$GITLAB"

echo
echo "=== WERYFIKACJA ==="
git ls-remote --heads "$GITLAB"
echo
echo "Backup GitLaba: $BACKUP"
echo "Mirror GitHuba: $MIRROR"
echo "Zakończono."
