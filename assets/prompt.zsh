# Prompt para zsh con las marcas que usa la terminal para separar los comandos.
# En ~/.zshrc, al final:
#
#   [[ $TERM_PROGRAM == terminal ]] && source ~/.config/terminal/prompt.zsh

# En otras terminales se queda el prompt de siempre.
[[ $TERM_PROGRAM == terminal ]] || return 0

zmodload zsh/datetime
autoload -Uz add-zsh-hook

_terminal_started=
_terminal_lines=1

_terminal_before_command() {
    local -a lines=("${(@f)1}")
    _terminal_lines=$#lines
    _terminal_started=$EPOCHREALTIME
}

_terminal_before_prompt() {
    local exit_code=$? report=
    if [[ -n $_terminal_started ]]; then
        local -i elapsed='(EPOCHREALTIME - _terminal_started) * 1000'
        report="?$_terminal_lines,$exit_code,$elapsed"
        _terminal_started=
    fi
    # Con psvar, el nombre de la rama nunca se interpreta como código.
    psvar[1]=$(git branch --show-current 2>/dev/null)
    PROMPT=$'%{\e]8;;terminal:command'$report$'\a%} %{\e]8;;\a%}\n'
    PROMPT+=$'%F{cyan}%~%f%(1V. %F{magenta}%1v%f.)\n'
    # `?edit` dice que se entienden las teclas de `editing.zsh`.
    PROMPT+=$'%{\e]8;;terminal:input'${_terminal_edits:+?edit}$'\a%}❯%{\e]8;;\a%} '
}

# Lo que señala una salida sin salto de línea final. Al copiarla, se quita.
PROMPT_EOL_MARK=⏎

add-zsh-hook preexec _terminal_before_command
# El primero, para leer el código de salida antes de que otro lo cambie.
precmd_functions=(_terminal_before_prompt ${precmd_functions:#_terminal_before_prompt})
