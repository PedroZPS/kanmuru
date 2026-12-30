# Autocompletado para zsh. Es de donde salen las respuestas de `answer.zsh`, y lo que
# usa Tab cuando la línea la lleva zsh.

() {
    local brew=${HOMEBREW_PREFIX:-${${commands[brew]:-/usr/local/bin/brew}:h:h}}
    fpath=($brew/share/zsh/site-functions(N) $fpath)
}

# Con archivo propio, para no tocar el de otras terminales. `-i` descarta las
# carpetas que otros usuarios pueden cambiar, en vez de preguntar al abrir. Si el
# usuario ya lo activó, se queda como lo tenga: repetirlo borraría lo que haya
# añadido.
(($+functions[compdef])) || () {
    setopt local_options extended_glob
    local cache=${XDG_CACHE_HOME:-$HOME/.cache}/kanmuru
    mkdir -p $cache
    autoload -Uz compinit
    # Revisar todas las carpetas tarda medio segundo: basta con una vez al día.
    if [[ -n $cache/zcompdump(#qNmh-24) ]]; then
        compinit -C -d $cache/zcompdump
    else
        compinit -i -d $cache/zcompdump
        touch $cache/zcompdump
    fi

    zmodload zsh/complist
    zstyle ':completion:*' menu select
    zstyle ':completion:*' group-name ''
    zstyle ':completion:*:descriptions' format '%F{8}%d%f'
    zstyle ':completion:*' list-colors 'di=34' 'ln=36' 'ex=32' 'ma=7'
    # Primero tal cual; si no hay nada, sin distinguir mayúsculas.
    zstyle ':completion:*' matcher-list '' 'm:{a-zA-Z}={A-Za-z}'
    bindkey '^[[Z' reverse-menu-complete
}
