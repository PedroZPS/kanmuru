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

# Contesta a Kanmuru cómo puede seguir un comando, como `complete.zsh`. bash no deja
# usar su Tab desde una función: aquí se hace lo mismo que haría él.
_kanmuru_answer() {
    local _kanmuru_question _kanmuru_line _kanmuru_files= _kanmuru_hit
    # Al pulsar una tecla con función, bash borra la línea del prompt.
    _kanmuru_line=${PS1##*'\n'}
    printf %s "${_kanmuru_line@P}" | tr -d '\001\002'
    # La primera línea es el número de la pregunta.
    IFS= read -r -d '' _kanmuru_question <"$_kanmuru_asks/question"
    local COMP_LINE=${_kanmuru_question#*$'\n'} COMP_POINT COMP_CWORD COMP_TYPE=9 COMP_KEY=9
    local -a COMP_WORDS=() COMPREPLY=()
    COMP_POINT=${#COMP_LINE}
    _kanmuru_split
    _kanmuru_find </dev/null &>/dev/null
    for _kanmuru_hit in "${COMPREPLY[@]}"; do
        printf '%s\t%s\t%s\t\n' "$_kanmuru_count" "$_kanmuru_files" "${_kanmuru_hit//$'\n'/ }"
    done | LC_ALL=C sort -f >"$_kanmuru_asks/answer"
    # Al volver, bash escribe otra vez el prompt: que sea encima.
    printf '\r\e[22;2t\e]2;terminal:complete;%s\a\e[23;2t' "${_kanmuru_question%%$'\n'*}"
}

# Las palabras de un comando, separadas como lo hace bash.
_kanmuru_split() {
    local word= quote= letter i
    for ((i = 0; i < ${#COMP_LINE}; i++)); do
        letter=${COMP_LINE:i:1}
        if [[ -n $quote ]]; then
            word+=$letter
            [[ $letter == "$quote" ]] && quote=
        elif [[ $letter == \\ ]]; then
            ((++i))
            word+=$letter${COMP_LINE:i:1}
        elif [[ $letter == [\"\'] ]]; then
            quote=$letter
            word+=$letter
        elif [[ $letter == [[:space:]] || $COMP_WORDBREAKS == *"$letter"* ]]; then
            [[ -n $word ]] && COMP_WORDS+=("$word")
            word=
            [[ $letter == [[:space:]] ]] || COMP_WORDS+=("$letter")
        else
            word+=$letter
        fi
    done
    _kanmuru_count=${#word}
    # Justo detrás de un `=`, la palabra actual es el propio signo.
    [[ -z $word && -n $letter && $letter != [[:space:]] ]] || COMP_WORDS+=("$word")
    COMP_CWORD=$((${#COMP_WORDS[@]} - 1))
}

_kanmuru_find() {
    local name=${COMP_WORDS[0]} current=${COMP_WORDS[COMP_CWORD]} previous= options found
    ((COMP_CWORD > 0)) && previous=${COMP_WORDS[COMP_CWORD - 1]}
    ((_kanmuru_count > 0)) || [[ $current == [=:] ]] || current=
    if [[ $current == \$* ]]; then
        mapfile -t COMPREPLY < <(compgen -v -P '$' -- "${current#\$}")
        return
    fi
    options=$(complete -p -- "$name") || options=$(complete -p -- "${name##*/}") || {
        # Las de bash-completion se cargan la primera vez que hacen falta.
        [[ $(complete -p -D) =~ \ -F\ ([^ ]+) ]] && "${BASH_REMATCH[1]}" "$name" "$current" "$previous"
        options=$(complete -p -- "${name##*/}")
    }
    [[ $options == *' -o filenames '* ]] && _kanmuru_files=file
    if [[ $options =~ \ -F\ ([^ ]+) ]]; then
        # Fuera de su Tab, `compopt` solo da un error.
        compopt() { [[ $* == *filenames* ]] && _kanmuru_files=file; }
        "${BASH_REMATCH[1]}" "$name" "$current" "$previous"
        unset -f compopt
    elif [[ -n $options ]]; then
        options=${options#complete }
        eval "mapfile -t COMPREPLY < <(compgen ${options% *} -- \"\$current\")"
    fi
    if ((${#COMPREPLY[@]} == 0)) && [[ -z $options || $options == *default* ]]; then
        _kanmuru_files=file
        # Sin comillas ni barras, que es como están en el disco.
        found=${current//\\/}
        [[ $current == [\"\']* ]] && found=${current:1}
        mapfile -t COMPREPLY < <(_kanmuru_files_from "$found")
    fi
    [[ -n $_kanmuru_files ]] && _kanmuru_quote "$current"
}

# `compgen -f` interpretaría las comillas de los nombres.
_kanmuru_files_from() {
    local start=$1 file
    shopt -s nullglob dotglob nocaseglob
    [[ $start == '~/'* ]] && start=$HOME/${start:2}
    for file in "$start"*; do
        [[ $1 == '~/'* ]] && file='~/'${file#"$HOME/"}
        printf '%s\n' "$file"
    done
}

# Los archivos llegan tal cual: se escriben con las mismas comillas que se empezó.
_kanmuru_quote() {
    local i text home=
    for i in "${!COMPREPLY[@]}"; do
        text=${COMPREPLY[i]}
        case $1 in
            \"*) text=\"${text//[\"\\\$\`]/\\&} ;;
            \'*) text=\'${text//\'/\'\\\'\'} ;;
            *)
                home=
                [[ $text == '~'* ]] && home='~' text=${text#'~'}
                [[ -z $text ]] || printf -v text %q "$text"
                text=$home$text
                ;;
        esac
        COMPREPLY[i]=$text
    done
}
if [[ -n $KANMURU_ASKS ]]; then
    _kanmuru_asks=$KANMURU_ASKS
    unset KANMURU_ASKS
    bind -x '"\e[63000u": _kanmuru_answer'
fi
