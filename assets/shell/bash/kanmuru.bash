# Prompt para bash con las marcas que usa Kanmuru para separar los comandos, igual
# que `prompt.zsh`. Se carga con `--rcfile`, en lugar de `~/.bashrc`.
[[ -r ~/.bashrc ]] && source ~/.bashrc

# Antes de la 5.1 no avisa de que espera un comando: se queda como estaba.
((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)) || return 0

_kanmuru_prompt=0
_kanmuru_started=
_kanmuru_last=
_kanmuru_names=

# El último comando, para el historial de Kanmuru. Nada, si bash no lo ha guardado
# en el suyo: seguiría siendo el anterior.
_kanmuru_command() {
    local LC_ALL=C HISTTIMEFORMAT='' entry number text i letter code
    _kanmuru_text=
    entry=$(history 1)
    [[ $entry =~ ^\ *([0-9]+)[*\ ]\ (.*)$ ]] || return
    number=${BASH_REMATCH[1]} text=${BASH_REMATCH[2]}
    [[ $number != "$_kanmuru_last" ]] || return
    _kanmuru_last=$number
    for ((i = 0; i < ${#text}; i++)); do
        letter=${text:i:1}
        if [[ $letter != [a-zA-Z0-9] ]]; then
            printf -v code %d "'$letter"
            printf -v letter '%%%02X' $((code & 255))
        fi
        _kanmuru_text+=$letter
    done
}

# Lo que se puede ejecutar aquí, para que Kanmuru sepa darle color. Va como título
# de la ventana, y se recupera el que hubiera.
_kanmuru_tell_names() {
    local names
    names="$PATH;$(compgen -abk -A function)"
    [[ $names != "$_kanmuru_names" ]] || return
    _kanmuru_names=$names
    printf '\e[22;2t\e]2;terminal:shell;%s\a\e[23;2t' "${names//[[:cntrl:]]/ }"
}

_kanmuru_before_prompt() {
    local code=$? report='' branch
    # También sin comando, para saber por dónde va el historial al abrir.
    _kanmuru_command
    if [[ -n $_kanmuru_started ]]; then
        report="?1,$code,$(((${EPOCHREALTIME/[.,]/} - _kanmuru_started) / 1000)),$_kanmuru_text"
        _kanmuru_started=
    fi
    _kanmuru_tell_names
    ((++_kanmuru_prompt))
    branch=$(git branch --show-current 2>/dev/null)
    # Entre comillas simples: bash lo sustituye al dibujar, sin ejecutar su contenido.
    _kanmuru_branch=${branch:+ $branch}
    PS1='\[\e]8;;terminal:command'$report'\a\] \[\e]8;;\a\]\n'
    PS1+='\[\e[34m\]\w\[\e[35m\]$_kanmuru_branch\[\e[m\]\n'
    PS1+='\[\e]8;;terminal:input?prompt='$$-$_kanmuru_prompt'\a\e[32m\]❯\[\e[m\e]8;;\a\] '
}
PROMPT_COMMAND=(_kanmuru_before_prompt "${PROMPT_COMMAND[@]}")

# Se sustituye por nada, pero de paso apunta la hora a la que empieza el comando.
_kanmuru_nothing=
PS0='${_kanmuru_nothing:_kanmuru_started=${EPOCHREALTIME/[.,]/}:0}'
