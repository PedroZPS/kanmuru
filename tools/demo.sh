#!/bin/sh
# Rehace las imágenes de `assets/` en las que sale la ventana: demo.gif, screenshot.png
# y social-preview.png. Lo que hacen está en `src/app/demo.rs`.
#
# Solo en Linux: en macOS, los botones de la ventana los dibuja el sistema y no salen.
set -eu
cd "$(dirname "$0")/.."

if [ "$(uname -s)" != Linux ]; then
    echo "Las imágenes se hacen en Linux" >&2
    exit 1
fi

# Sin enlaces, para que la ruta que da el shell empiece por la carpeta personal.
home=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$home"' EXIT
project="$home/projects/demo"
mkdir -p "$project/src" "$home/.config/kanmuru"
cat >"$home/.config/kanmuru/config.toml" <<'CONFIG'
language = "en"
opacity = 1.0
shell = "bash"
CONFIG
cat >"$home/.bashrc" <<'BASHRC'
alias ls='ls --color=auto'
[ -r /usr/share/bash-completion/bash_completion ] && . /usr/share/bash-completion/bash_completion
BASHRC
# Con lo que sale en la imagen, y nada del equipo en el que se hace.
cat >"$home/.gitconfig" <<'GITCONFIG'
[user]
    name = demo
    email = demo@example.com
[core]
    pager = cat
[init]
    defaultBranch = main
[log]
    decorate = false
GITCONFIG
printf 'git status -s\n' >"$home/.bash_history"
printf 'fn main() {\n    println!("Hello, world!");\n}\n' >"$project/src/main.rs"
printf '# Demo\n' >"$project/README.md"
(
    export HOME="$home" GIT_CONFIG_NOSYSTEM=1
    export GIT_AUTHOR_DATE='2026-12-29T12:00:00Z' GIT_COMMITTER_DATE='2026-12-29T12:00:00Z'
    cd "$project"
    git init -q
    git add .
    git commit -qm 'First commit'
    git branch new-theme
    git branch fix-login
    echo 'A small example.' >>README.md
)

unset XDG_CONFIG_HOME XDG_STATE_HOME XDG_CACHE_HOME XDG_DATA_HOME ENV
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" \
    GIT_CONFIG_NOSYSTEM=1 LANG=C.UTF-8 HOME="$home" \
    cargo test demo::demo -- --ignored
git status --short assets
