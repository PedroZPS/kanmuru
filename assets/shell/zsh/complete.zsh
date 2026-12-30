# Contesta a Kanmuru cómo puede seguir un comando, sin que se vea nada: lo pregunta
# con una tecla que no existe, y la pregunta y la respuesta van en dos archivos.

typeset -ga _kanmuru_found

# Hace de `compadd`, que es con lo que zsh reúne lo que encuentra. Los nombres de
# aquí no pueden coincidir con los de quien llama: `-a` y `-d` van por nombre.
_kanmuru_compadd() {
    # Con -O, -A o -D no añade nada: solo filtra una lista.
    if [[ " ${(j: :)@[1,(i)(-|--)]}" == *' '-[a-zA-Z]#[OAD]* ]]; then
        builtin compadd "$@"
        return
    fi
    local -a _kanmuru_hits _kanmuru_notes _kanmuru_lines _kanmuru_args=("$@")
    local -A _kanmuru_set
    local _kanmuru_at _kanmuru_note
    set -- "${(@)_kanmuru_args[1,${_kanmuru_args[(i)(-|--)]}-1]}"
    zparseopts -E -A _kanmuru_set P: S: p: s: d: f Q V: i: I: W: J: X: x: r: R: M: F: E: o: \
        q e a k l 1 2 n U C
    if (($+_kanmuru_set[-d])); then
        if [[ $_kanmuru_set[-d] == \(* ]]; then
            _kanmuru_notes=(${(Q)${(z)${_kanmuru_set[-d][2,-2]}}})
        else
            _kanmuru_notes=("${(@P)_kanmuru_set[-d]}")
        fi
        builtin compadd -A _kanmuru_hits -D _kanmuru_notes "${_kanmuru_args[@]}"
    else
        builtin compadd -A _kanmuru_hits "${_kanmuru_args[@]}"
    fi
    for ((_kanmuru_at = 1; _kanmuru_at <= $#_kanmuru_hits; _kanmuru_at++)); do
        _kanmuru_note=
        [[ $_kanmuru_notes[_kanmuru_at] == *' -- '* ]] && _kanmuru_note=${_kanmuru_notes[_kanmuru_at]#* -- }
        # Letras que sustituye, si es un archivo, cómo queda (zsh ya le ha puesto las
        # comillas que necesita) y qué es.
        _kanmuru_lines+=("$#PREFIX"$'\t'"${_kanmuru_set[(i)-f]:+file}"$'\t'"$_kanmuru_set[-P]$_kanmuru_set[-p]$_kanmuru_hits[_kanmuru_at]$_kanmuru_set[-s]${_kanmuru_set[-S]% }"$'\t'"${_kanmuru_note//[[:cntrl:]]/ }")
    done
    # Por orden alfabético, salvo que ya vengan ordenados de otra manera.
    if (($+_kanmuru_set[-V])) || [[ $_kanmuru_set[-o] == *nosort* ]]; then
        _kanmuru_found+=("${_kanmuru_lines[@]}")
    else
        _kanmuru_found+=("${(@oi)_kanmuru_lines}")
    fi
    # También de verdad, o zsh seguiría buscando de otras maneras.
    builtin compadd "${_kanmuru_args[@]}"
}

_kanmuru_list() {
    setopt local_options extended_glob
    functions[compadd]=$functions[_kanmuru_compadd]
    {
        _main_complete
    } always {
        unfunction compadd
        # Que ni lo escriba ni lo enseñe.
        compstate[insert]=
        compstate[list]=
    }
}

_kanmuru_answer() {
    local question=$(<$_kanmuru_asks/question) buffer=$BUFFER
    local -i cursor=$CURSOR
    _kanmuru_found=()
    # La primera línea es el número de la pregunta.
    BUFFER=${question#*$'\n'}
    CURSOR=$#BUFFER
    zle _kanmuru_list &>/dev/null </dev/null
    BUFFER=$buffer
    CURSOR=$cursor
    print -rl -- "${_kanmuru_found[@]}" >$_kanmuru_asks/answer
    print -rn -- $'\e[22;2t\e]2;terminal:complete;'${question%%$'\n'*}$'\a\e[23;2t' >$TTY
}

() {
    local map
    zle -C _kanmuru_list complete-word _kanmuru_list
    zle -N _kanmuru_answer
    for map in emacs viins vicmd; do
        bindkey -M $map '^[[63000u' _kanmuru_answer
    done
}
