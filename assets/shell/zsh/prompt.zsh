# Prompt para zsh con las marcas que usa la terminal para separar los comandos.

zmodload zsh/datetime
autoload -Uz add-zsh-hook

_terminal_started=
_terminal_lines=1
_terminal_command=
_terminal_prompt=0
_terminal_names=

_terminal_before_command() {
    local -a lines=("${(@f)1}")
    _terminal_lines=$#lines
    # Para el historial de Kanmuru. Va vacío si zsh no lo guarda en el suyo.
    setopt local_options extended_glob no_multibyte
    _terminal_command=${1//(#m)[^a-zA-Z0-9]/%${(l:2::0:)$(([##16]#MATCH))}}
    _terminal_started=$EPOCHREALTIME
}

# Lo que se puede ejecutar aquí, para que Kanmuru sepa darle color. Va como título
# de la ventana, y se recupera el que hubiera.
_terminal_tell_names() {
    local names="$PATH;${(k)aliases} ${(k)functions[(I)[^_]*]} ${(k)builtins} ${(k)reswords}"
    [[ $names != "$_terminal_names" ]] || return
    _terminal_names=$names
    print -rn -- $'\e[22;2t\e]2;terminal:shell;'${names//[[:cntrl:]]/ }$'\a\e[23;2t'
}

_terminal_before_prompt() {
    local exit_code=$? report=
    if [[ -n $_terminal_started ]]; then
        local -i elapsed='(EPOCHREALTIME - _terminal_started) * 1000'
        report="?$_terminal_lines,$exit_code,$elapsed,$_terminal_command"
        _terminal_started=
    fi
    _terminal_tell_names
    ((++_terminal_prompt))
    # Con psvar, el nombre de la rama nunca se interpreta como código.
    psvar[1]=$(git branch --show-current 2>/dev/null)
    PROMPT=$'%{\e]8;;terminal:command'${report//\%/%%}$'\a%} %{\e]8;;\a%}\n'
    PROMPT+=$'%F{blue}%~%f%(1V. %F{magenta}%1v%f.)\n'
    # `edit` dice que se entienden las teclas de `editing.zsh`; `prompt` distingue
    # este prompt del anterior.
    PROMPT+=$'%{\e]8;;terminal:input'?${_terminal_edits:+edit&}prompt=$$-$_terminal_prompt$'\a%}%F{green}❯%f%{\e]8;;\a%} '
}

# Lo que señala una salida sin salto de línea final. Al copiarla, se quita.
PROMPT_EOL_MARK=⏎

add-zsh-hook preexec _terminal_before_command
# El primero, para leer el código de salida antes de que otro lo cambie.
precmd_functions=(_terminal_before_prompt ${precmd_functions:#_terminal_before_prompt})
