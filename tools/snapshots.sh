#!/bin/sh
# Renueva las capturas de `snapshots/` cuando el aspecto cambia a propósito.
#
#   tools/snapshots.sh          las de este sistema
#   tools/snapshots.sh github   las que no coincidían en la última ejecución de la rama
#
# Antes de guardarlas en un commit hay que mirarlas.
set -eu
cd "$(dirname "$0")/.."

if [ "${1:-}" = github ]; then
    run=$(gh run list --workflow ci.yml --branch "$(git branch --show-current)" --limit 1 --json databaseId --jq '.[0].databaseId')
    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT
    gh run download "$run" --dir "$folder"
    find "$folder" -name '*.png' -exec cp {} snapshots/ \;
else
    UPDATE_SNAPSHOTS=1 cargo test --locked snapshots
fi
git status --short snapshots
