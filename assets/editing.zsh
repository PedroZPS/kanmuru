# Seleccionar, cortar y copiar en la línea que se escribe, como en cualquier
# campo de texto:
#
#   - Shift con las flechas, Inicio o Fin selecciona; con Option (Ctrl en
#     Linux), por palabras.
#   - Escribir, pegar o borrar sustituye lo seleccionado.
#
# Copiar, cortar, seleccionar todo y deshacer llegan como `CSI código;9u`. La
# terminal solo los envía si el prompt dice que los entiende.
_terminal_edits=1

# Un color del tema, en vez de invertir los de cada letra.
zle_highlight+=(region:bg=8)

# --- Seleccionar -------------------------------------------------------------

# Mientras hay algo seleccionado se usa otro mapa de teclas, en el que las que
# no están previstas quitan la selección y hacen lo de siempre.
bindkey -N terminal-selection

_terminal-move() {
    # Sin esto, una ruta entera contaría como una palabra.
    local WORDCHARS=
    case $1 in
        left) zle .backward-char ;;
        right) zle .forward-char ;;
        word-left) zle .backward-word ;;
        word-right) zle .emacs-forward-word ;;
        line-start) zle .beginning-of-line ;;
        line-end) zle .end-of-line ;;
        up) [[ $LBUFFER == *$'\n'* ]] && zle .up-line || CURSOR=0 ;;
        down) [[ $RBUFFER == *$'\n'* ]] && zle .down-line || CURSOR=$#BUFFER ;;
    esac
}

_terminal-select() {
    if ((!REGION_ACTIVE)); then
        MARK=$CURSOR
        REGION_ACTIVE=1
        zle -K terminal-selection
    fi
    _terminal-move ${WIDGET#_terminal-select-}
}

_terminal-go() {
    _terminal-move ${WIDGET#_terminal-go-}
}

_terminal-select-all() {
    MARK=0
    CURSOR=$#BUFFER
    REGION_ACTIVE=1
    zle -K terminal-selection
}

# --- Con algo seleccionado ---------------------------------------------------

_terminal-unselect() {
    REGION_ACTIVE=0
    zle -K main
}

# Una flecha sola va al extremo de la selección.
_terminal-to-start() {
    ((CURSOR = MARK < CURSOR ? MARK : CURSOR))
    _terminal-unselect
}

_terminal-to-end() {
    ((CURSOR = MARK > CURSOR ? MARK : CURSOR))
    _terminal-unselect
}

_terminal-other-key() {
    _terminal-unselect
    zle -U -- "$KEYS"
}

# Sin guion bajo delante, para que zsh-autosuggestions renueve su sugerencia.
terminal-delete-selection() {
    local start=$((MARK < CURSOR ? MARK : CURSOR)) end=$((MARK > CURSOR ? MARK : CURSOR))
    BUFFER=${BUFFER[1,start]}${BUFFER[end + 1,-1]}
    CURSOR=$start
    _terminal-unselect
}

terminal-replace-selection() {
    terminal-delete-selection
    zle self-insert
}

terminal-paste-over-selection() {
    terminal-delete-selection
    zle bracketed-paste
}

# --- Portapapeles ------------------------------------------------------------

_terminal-copy() {
    ((REGION_ACTIVE)) || return 0
    local start=$((MARK < CURSOR ? MARK : CURSOR)) end=$((MARK > CURSOR ? MARK : CURSOR))
    ((start < end)) || return 0
    # OSC 52: la terminal lo pone en el portapapeles, también a través de SSH.
    printf '\e]52;c;%s\a' "$(printf %s "${BUFFER[start + 1,end]}" | base64 | tr -d '\n')" >$TTY
}

terminal-cut() {
    ((REGION_ACTIVE)) || return 0
    _terminal-copy
    terminal-delete-selection
}

# --- Teclas ------------------------------------------------------------------

() {
    local name key
    local -A select=(
        '^[[1;2D' left '^[[1;2C' right
        '^[[1;4D' word-left '^[[1;4C' word-right
        '^[[1;6D' word-left '^[[1;6C' word-right
        '^[[1;2H' line-start '^[[1;2F' line-end
        '^[[1;2A' up '^[[1;2B' down
    )
    local -A go=(
        '^[[1;3D' word-left '^[[1;3C' word-right
        '^[[1;5D' word-left '^[[1;5C' word-right
        '^[[H' line-start '^[OH' line-start
        '^[[F' line-end '^[OF' line-end
    )

    # El orden importa: lo general primero y las excepciones después.
    bindkey -M terminal-selection -R '^@'-'^_' _terminal-other-key
    bindkey -M terminal-selection -R ' '-'~' terminal-replace-selection
    bindkey -M terminal-selection -R '\M-^@'-'\M-^?' terminal-replace-selection
    for name in other-key unselect to-start to-end copy select-all; do
        zle -N _terminal-$name
    done
    for name in delete-selection replace-selection paste-over-selection cut; do
        zle -N terminal-$name
    done

    for key name in ${(kv)select}; do
        zle -N _terminal-select-$name _terminal-select
        bindkey $key _terminal-select-$name
        bindkey -M terminal-selection $key _terminal-select-$name
    done
    for key name in ${(kv)go}; do
        zle -N _terminal-go-$name _terminal-go
        bindkey $key _terminal-go-$name
        bindkey -M terminal-selection $key _terminal-other-key
    done
    for key in '^[[A' '^[OA' '^[[B' '^[OB' '^[[3;3~' '^[[3;5~' '^[[Z'; do
        bindkey -M terminal-selection $key _terminal-other-key
    done
    for key in '^?' '^H' '^[^?' '^[[3~' '^U' '^W' '^K'; do
        bindkey -M terminal-selection $key terminal-delete-selection
    done
    bindkey -M terminal-selection '^[[D' _terminal-to-start '^[OD' _terminal-to-start
    bindkey -M terminal-selection '^[[C' _terminal-to-end '^[OC' _terminal-to-end
    bindkey -M terminal-selection '^[' _terminal-unselect
    bindkey -M terminal-selection '^[[200~' terminal-paste-over-selection

    # Cmd+A, Cmd+C, Cmd+X, Cmd+Z y Cmd+Shift+Z.
    for name in main terminal-selection; do
        bindkey -M $name '^[[97;9u' _terminal-select-all '^[[99;9u' _terminal-copy '^[[120;9u' terminal-cut
    done
    bindkey '^[[122;9u' undo '^[[122;10u' redo
    bindkey -M terminal-selection '^[[122;9u' _terminal-other-key '^[[122;10u' _terminal-other-key

    bindkey '^[[3~' delete-char '^[[3;3~' kill-word '^[[3;5~' kill-word
    # Como en bash: borra hasta el principio, no la línea entera.
    bindkey '^U' backward-kill-line
}
