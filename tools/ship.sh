#!/bin/sh
# Lleva la rama actual a main: la comprueba aquí, abre el pull request y espera.
# GitHub la une solo si pasa en Linux y en macOS.
set -eu
cd "$(dirname "$0")/.."

fail() {
    echo "ship: $1" >&2
    exit 1
}

branch=$(git branch --show-current)
[ -n "$branch" ] || fail "no hay ninguna rama activa"
[ "$branch" != main ] || fail "estás en main; crea una rama con: git switch -c nombre"
[ -z "$(git status --porcelain)" ] || fail "hay cambios sin guardar en un commit"

tools/check.sh
git push --set-upstream origin "$branch"
if [ "$(gh pr list --head "$branch" --state open --json number --jq length)" = 0 ]; then
    gh pr create --base main --head "$branch" --fill
fi
gh pr merge "$branch" --auto --squash

echo "Esperando a GitHub…"
# Las comprobaciones tardan unos segundos en aparecer.
sleep 15
gh pr checks "$branch" --watch --fail-fast --interval 15 >/dev/null ||
    fail "ha fallado; míralo con: gh pr checks $branch. Si cambia una captura: tools/snapshots.sh"

tries=0
until [ "$(gh pr view "$branch" --json state --jq .state)" = MERGED ]; do
    tries=$((tries + 1))
    [ "$tries" -lt 12 ] || fail "ha pasado, pero no se ha unido; mira: gh pr view $branch --web"
    sleep 5
done
git switch main
git pull --ff-only
echo "Hecho: $branch está en main."
