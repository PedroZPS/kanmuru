# Kanmuru abre zsh con ZDOTDIR en esta carpeta, para cargar lo suyo sin tocar los
# archivos del usuario. Lo primero es devolverlo a su valor.
if ((${+KANMURU_ZDOTDIR})); then
    export ZDOTDIR=$KANMURU_ZDOTDIR
    unset KANMURU_ZDOTDIR
else
    unset ZDOTDIR
fi
_kanmuru_folder=${${(%):-%x}:A:h}
# Donde Kanmuru pregunta cómo sigue un comando. No es para los demás programas.
_kanmuru_asks=$KANMURU_ASKS
unset KANMURU_ASKS

# Con el primer prompt, cuando ya se ha leído todo lo del usuario.
_kanmuru_load() {
    unfunction _kanmuru_load
    source $_kanmuru_folder/completion.zsh
    [[ -n $_kanmuru_asks ]] && source $_kanmuru_folder/answer.zsh
    source $_kanmuru_folder/prompt.zsh
    source $_kanmuru_folder/marks.zsh
    unset _kanmuru_folder
}
if [[ -o interactive ]]; then
    # zsh llama a `precmd` antes de mirar la lista, así que lo que se añada en ella ya
    # cuenta para este prompt.
    precmd() {
        unfunction precmd
        _kanmuru_load
    }
    # Por si el usuario tiene el suyo: aquí la lista ya se está recorriendo.
    _kanmuru_load_late() {
        precmd_functions=(${precmd_functions:#_kanmuru_load_late})
        (($+functions[_kanmuru_load])) || return
        _kanmuru_load
        _kanmuru_after_command
        _kanmuru_mark_prompt
    }
    precmd_functions+=(_kanmuru_load_late)
fi

[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && source ${ZDOTDIR:-$HOME}/.zshenv
