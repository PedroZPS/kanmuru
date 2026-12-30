# Autocompletado para zsh, parecido al de fish:
#
#   - Lo último que escribiste y empieza igual sale en gris; se acepta con →.
#   - Tab abre un menú, que se recorre con Tab o las flechas.
#   - ↑ busca en el historial lo que empieza como lo ya escrito.
#   - Los comandos que no existen salen en rojo antes de ejecutarlos.
#
# Lo gris y los colores necesitan zsh-autosuggestions y zsh-syntax-highlighting,
# que están en Homebrew, apt, dnf y pacman. Sin ellos funciona lo demás.

() {
    local brew=${HOMEBREW_PREFIX:-${${commands[brew]:-/usr/local/bin/brew}:h:h}}
    typeset -ga _terminal_shares=($brew/share /usr/share /usr/share/zsh/plugins)
    fpath=($brew/share/zsh/site-functions(N) $fpath)
}

# Con archivo propio, para no tocar el de otras terminales. `-i` descarta las
# carpetas que otros usuarios pueden cambiar, en vez de preguntar al abrir. Si el
# usuario ya lo activó, repetirlo borraría lo que haya añadido.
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
}

zmodload zsh/complist
zstyle ':completion:*' menu select
zstyle ':completion:*' group-name ''
zstyle ':completion:*:descriptions' format '%F{8}%d%f'
zstyle ':completion:*' list-colors 'di=34' 'ln=36' 'ex=32' 'ma=7'
# Primero tal cual; si no hay nada, sin distinguir mayúsculas.
zstyle ':completion:*' matcher-list '' 'm:{a-zA-Z}={A-Za-z}'
bindkey '^[[Z' reverse-menu-complete

autoload -Uz up-line-or-beginning-search down-line-or-beginning-search
zle -N up-line-or-beginning-search
zle -N down-line-or-beginning-search
# Según el modo, la flecha llega de una forma u otra.
bindkey '^[[A' up-line-or-beginning-search '^[OA' up-line-or-beginning-search
bindkey '^[[B' down-line-or-beginning-search '^[OB' down-line-or-beginning-search

# Para que una pestaña nueva sugiera lo que se acaba de escribir en otra.
setopt inc_append_history

ZSH_AUTOSUGGEST_STRATEGY=(history completion)

# El de colores, el último: envuelve a todos los demás. Los que ya haya cargado el
# usuario se quedan como los tenga.
() {
    local plugin share
    local -a plugins
    (($+functions[_zsh_autosuggest_start])) || plugins+=(zsh-autosuggestions)
    (($+functions[_zsh_highlight])) || plugins+=(zsh-syntax-highlighting)
    for plugin in $plugins; do
        for share in $_terminal_shares; do
            [[ -r $share/$plugin/$plugin.zsh ]] || continue
            source $share/$plugin/$plugin.zsh
            break
        done
    done
    ((${plugins[(Ie)zsh-syntax-highlighting]} && $+ZSH_HIGHLIGHT_STYLES)) || return 0

    # Los colores que usa fish, para que los dos se vean igual.
    local style
    for style in command builtin alias function precommand hashed-command; do
        ZSH_HIGHLIGHT_STYLES[$style]=fg=blue
    done
    for style in default single-hyphen-option double-hyphen-option; do
        ZSH_HIGHLIGHT_STYLES[$style]=fg=cyan
    done
    ZSH_HIGHLIGHT_STYLES[path]=fg=cyan,underline
}
unset _terminal_shares
