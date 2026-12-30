# Prompt para bash con las marcas que usa Kanmuru para separar los comandos, igual
# que `prompt.zsh`. Se carga con `--rcfile`, en lugar de `~/.bashrc`.
[[ -r ~/.bashrc ]] && source ~/.bashrc

# Antes de la 5.1 no avisa de que espera un comando: se queda como estaba.
((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)) || return 0

_kanmuru_prompt=0
_kanmuru_started=

_kanmuru_before_prompt() {
    local code=$? report='' branch
    if [[ -n $_kanmuru_started ]]; then
        report="?1,$code,$(((${EPOCHREALTIME/[.,]/} - _kanmuru_started) / 1000))"
        _kanmuru_started=
    fi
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
