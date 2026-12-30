# Marcas alrededor del prompt, sea el de Kanmuru o el del usuario, para separar los
# comandos y saber dónde y cuándo se escribe uno. Son enlaces que no se ven.

zmodload zsh/datetime

_kanmuru_prompt=0
_kanmuru_started=

_kanmuru_before_command() {
    local -a lines=("${(@f)1}")
    _kanmuru_lines=$#lines
    # Para el historial de Kanmuru. Va vacío si zsh no lo guarda en el suyo.
    setopt local_options extended_glob no_multibyte
    _kanmuru_command=${1//(#m)[^a-zA-Z0-9]/%${(l:2::0:)$(([##16]#MATCH))}}
    _kanmuru_started=$EPOCHREALTIME
}

# Lo que se puede ejecutar aquí, para que Kanmuru sepa darle color. Va como título
# de la ventana, y se recupera el que hubiera.
_kanmuru_tell_names() {
    local names="$PATH;${(k)aliases} ${(k)functions[(I)[^_]*]} ${(k)builtins} ${(k)reswords}"
    [[ $names != "$_kanmuru_names" ]] || return
    _kanmuru_names=$names
    # Directo a la terminal: powerlevel10k avisa de lo que se escriba al arrancar.
    print -rn -- $'\e[22;2t\e]2;terminal:shell;'${names//[[:cntrl:]]/ }$'\a\e[23;2t' >$TTY
}

# El primero, para leer el código de salida antes de que otro lo cambie.
_kanmuru_after_command() {
    local exit_code=$?
    _kanmuru_report=
    if [[ -n $_kanmuru_started ]]; then
        local -i elapsed='(EPOCHREALTIME - _kanmuru_started) * 1000'
        _kanmuru_report="?$_kanmuru_lines,$exit_code,$elapsed,$_kanmuru_command"
        _kanmuru_started=
    fi
    ((++_kanmuru_prompt))
    _kanmuru_tell_names
    _kanmuru_place_hooks
}

# Si el prompt empieza por una fila vacía, como el de starship, la separación entre
# comandos va en ella en vez de añadir otra.
_kanmuru_starts_blank() {
    setopt local_options extended_glob
    local text=$1
    [[ -o prompt_subst ]] && text=${(e)text}
    text=${(%%)text}
    [[ ${text##($'\e['[0-9;]#m)#} == $'\n'* ]]
}

# El último, para rodear lo que hayan dejado los demás.
_kanmuru_mark_prompt() {
    # Hay quien lo cambia en cada prompt y quien solo lo pone al abrir.
    [[ $PROMPT == "$_kanmuru_marked" ]] && PROMPT=$_kanmuru_plain
    [[ $RPROMPT == "$_kanmuru_marked_right" ]] && RPROMPT=$_kanmuru_plain_right
    [[ $PROMPT == *terminal:command* ]] && return
    _kanmuru_use_own_prompt
    if [[ $PROMPT != "$_kanmuru_plain" ]]; then
        # Aparte, porque al dibujarlo puede cambiar variables suyas.
        (_kanmuru_starts_blank "$PROMPT") && _kanmuru_gap= || _kanmuru_gap=$'\n'
    fi
    _kanmuru_plain=$PROMPT
    _kanmuru_plain_right=$RPROMPT

    # Sin número, Kanmuru deja la línea a zsh: aún no sabe editar como vi.
    local number= close=$'%{\e]8;;\a%}'
    [[ $(bindkey -lL main) == *vi* ]] || number="?prompt=$$-$_kanmuru_prompt"
    PROMPT=$'%{\e]8;;terminal:command'${_kanmuru_report//\%/%%}$'\a%} '$close$_kanmuru_gap
    PROMPT+=$'%{\e]8;;terminal:input'$number$'\a%}'$_kanmuru_plain$close
    [[ -z $RPROMPT ]] || RPROMPT=$'%{\e]8;;terminal:right\a%}'$RPROMPT$close
    _kanmuru_marked=$PROMPT
    _kanmuru_marked_right=$RPROMPT
}

_kanmuru_place_hooks() {
    local -a others=(${precmd_functions:#_kanmuru_(after_command|mark_prompt)})
    precmd_functions=(_kanmuru_after_command $others _kanmuru_mark_prompt)
    # powerlevel10k siempre se pone detrás, y cambia el prompt otra vez cuando le
    # contesta git.
    if [[ -n $functions[_p9k_set_prompt] && $functions[_p9k_set_prompt] != *_kanmuru_* ]]; then
        functions[_p9k_set_prompt]+=$'\n[[ $1 == instant_ ]] || _kanmuru_mark_prompt'
    fi
}

preexec_functions+=(_kanmuru_before_command)
_kanmuru_place_hooks

# Lo que señala una salida sin salto de línea final. Al copiarla, se quita.
((${+PROMPT_EOL_MARK})) || PROMPT_EOL_MARK=⏎
