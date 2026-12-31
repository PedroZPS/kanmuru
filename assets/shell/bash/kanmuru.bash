# Prompt y marcas para bash, igual que en zsh. Kanmuru lo abre en modo POSIX, en el
# que solo lee el archivo que diga ENV, que es este: lo primero es volver al modo
# normal y leer los archivos del usuario, como habría hecho bash.
if [[ -n $KANMURU_BASH ]]; then
    unset KANMURU_BASH ENV
    set +o posix
    unset POSIXLY_CORRECT
    shopt -u inherit_errexit 2>/dev/null
    if [[ -n $KANMURU_ENV ]]; then
        export ENV=$KANMURU_ENV
        unset KANMURU_ENV
    fi
    [[ $HISTFILE == ~/.sh_history ]] && HISTFILE=~/.bash_history
    if shopt -q login_shell; then
        [[ -r /etc/profile ]] && source /etc/profile
        for _kanmuru_file in ~/.bash_profile ~/.bash_login ~/.profile; do
            [[ -r $_kanmuru_file ]] || continue
            source "$_kanmuru_file"
            break
        done
    else
        # Cada distribución elige dónde está el de todo el equipo. En Fedora es
        # `~/.bashrc` quien lo carga.
        for _kanmuru_file in /etc/bash.bashrc /etc/bash/bashrc; do
            [[ -r $_kanmuru_file ]] || continue
            source "$_kanmuru_file"
            break
        done
        [[ -r ~/.bashrc ]] && source ~/.bashrc
    fi
    unset _kanmuru_file
fi

# Donde Kanmuru pregunta cómo sigue un comando. No es para los demás programas.
_kanmuru_asks=$KANMURU_ASKS
unset KANMURU_ASKS

# Antes de la 5.1 no avisa de que espera un comando: se queda como estaba.
((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501)) || return 0

# --- Prompt -------------------------------------------------------------------

# Entre comillas simples: bash lo sustituye al dibujar, sin ejecutar su contenido.
_kanmuru_prompt_text='\[\e[34m\]\w\[\e[35m\]$_kanmuru_branch\[\e[m\]\n\[\e[32m\]❯\[\e[m\] '

_kanmuru_use_own_prompt() {
    _kanmuru_has_default_prompt && PS1=$_kanmuru_prompt_text
    [[ $PS1 == "$_kanmuru_prompt_text" ]] || return
    _kanmuru_branch=$(git branch --show-current 2>/dev/null)
    _kanmuru_branch=${_kanmuru_branch:+ $_kanmuru_branch}
}

# Los prompts de serie de bash, macOS, Arch, Fedora, Debian, Ubuntu y Mint, sin el
# título de la ventana ni sus colores: si hay otro, lo eligió el usuario.
_kanmuru_has_default_prompt() {
    local look=${PS1#'\[\e]0;'*'\a\]'}
    look=${look//'${debian_chroot:+($debian_chroot)}'/}
    while [[ $look =~ \\\[\\033\[(00|01\;3[124])m\\\] ]]; do
        look=${look/"${BASH_REMATCH[0]}"/}
    done
    case $look in
        '\s-\v\$ ' | '\h:\W \u\$ ' | '[\u@\h \W]\$ ' | '\u@\h:\w\$ ' | '\u@\h \w \$ ') return 0 ;;
    esac
    return 1
}

# --- Marcas alrededor del prompt, como en `marks.zsh` ---------------------------

_kanmuru_prompt=0
_kanmuru_started=
_kanmuru_last=
_kanmuru_names=
_kanmuru_marked=

# El último comando, para el historial de Kanmuru. Nada, si bash no lo ha guardado
# en el suyo: seguiría siendo el anterior.
_kanmuru_command() {
    local LC_ALL=C HISTTIMEFORMAT='' entry number text i letter code
    _kanmuru_text=
    _kanmuru_lines=1
    entry=$(history 1)
    if ! [[ $entry =~ ^\ *([0-9]+)[*\ ]\ (.*)$ ]]; then
        _kanmuru_last=0
        return
    fi
    number=${BASH_REMATCH[1]} text=${BASH_REMATCH[2]}
    [[ $number != "$_kanmuru_last" ]] || return
    # Varios comandos escritos a la vez se guardan por separado.
    [[ -n $_kanmuru_last ]] && ((number > _kanmuru_last + 1)) && entry=$(history $((number - _kanmuru_last)))
    _kanmuru_last=$number
    letter=${entry//[!$'\n']/}
    _kanmuru_lines=$((${#letter} + 1))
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

# El primero, para leer el código de salida.
_kanmuru_after_command() {
    _kanmuru_code=$?
    # También sin comando, para saber por dónde va el historial al abrir.
    _kanmuru_command
    _kanmuru_report=
    if [[ -n $_kanmuru_started ]]; then
        local elapsed=$(((${EPOCHREALTIME/[.,]/} - _kanmuru_started) / 1000))
        _kanmuru_report="?$_kanmuru_lines,$_kanmuru_code,$elapsed,$_kanmuru_text"
        _kanmuru_started=
    fi
    ((++_kanmuru_prompt))
    _kanmuru_tell_names
}

# El último, para rodear lo que hayan dejado los demás.
_kanmuru_mark_prompt() {
    local text first last number= newline='\n'
    # Hay quien lo cambia en cada prompt y quien solo lo pone al abrir.
    [[ $PS1 == "$_kanmuru_marked" ]] && PS1=$_kanmuru_plain
    [[ $PS1 == *terminal:command* ]] && return
    _kanmuru_use_own_prompt
    if [[ $PS1 != "$_kanmuru_plain" ]]; then
        # Si ya empieza por una fila vacía, como el de starship, se aprovecha.
        text=${PS1@P}
        while [[ $text =~ ^[$'\001\002']|^$'\e'\[[0-9\;]*m ]]; do
            text=${text#"${BASH_REMATCH[0]}"}
        done
        [[ $text == $'\n'* ]] && _kanmuru_gap= || _kanmuru_gap=$newline
    fi
    _kanmuru_plain=$PS1

    # A veces bash solo repite la última línea: la marca va al principio de ella.
    last=${PS1##*"$newline"}
    last=${last##*$'\n'}
    first=${PS1%"$last"}
    if [[ $last == *[\$\`]* ]]; then
        # Puede salir de un programa y ocupar varias, como con oh-my-posh.
        (exit "$_kanmuru_code")
        text=${last@P}
        if [[ $text == *$'\n'* ]]; then
            _kanmuru_above=${text%$'\n'*}$'\n'
            _kanmuru_below=${text##*$'\n'}
            first+='$_kanmuru_above' last='$_kanmuru_below'
        fi
    fi
    # Sin número, Kanmuru deja la línea a bash: aún no sabe editar como vi.
    [[ -o vi ]] || number="?prompt=$$-$_kanmuru_prompt"
    PS1='\[\e]8;;terminal:command'$_kanmuru_report'\a\] \[\e]8;;\a\]'$_kanmuru_gap$first
    PS1+='\[\e]8;;terminal:input'$number'\a\]'$last'\[\e]8;;\a\]'
    _kanmuru_marked=$PS1
}
PROMPT_COMMAND=(_kanmuru_after_command "${PROMPT_COMMAND[@]}" _kanmuru_mark_prompt)

# Se sustituye por nada, pero de paso apunta la hora a la que empieza el comando. Va
# delante: lo de los demás puede terminar en una barra, que anularía el `$`.
_kanmuru_nothing=
PS0='${_kanmuru_nothing:_kanmuru_started=${EPOCHREALTIME/[.,]/}:0}'$PS0

# --- Respuestas -----------------------------------------------------------------

# Contesta a Kanmuru cómo puede seguir un comando, como `answer.zsh`. bash no deja
# usar su Tab desde una función: aquí se hace lo mismo que haría él.
_kanmuru_answer() {
    local _kanmuru_question _kanmuru_line _kanmuru_files= _kanmuru_hit
    # Al pulsar una tecla con función, bash borra la línea del prompt.
    _kanmuru_line=${PS1@P}
    printf %s "${_kanmuru_line##*$'\n'}" | tr -d '\001\002'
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
if [[ -n $_kanmuru_asks ]]; then
    bind -x '"\e[63000u": _kanmuru_answer'
    # Que `~/doc` encuentre `~/Documents`, como en zsh y en fish.
    bind 'set completion-ignore-case on'
fi
return 0
