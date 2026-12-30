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
    precmd_functions=(${precmd_functions:#_kanmuru_load})
    local -a before=($precmd_functions)
    # Los prompts de serie de zsh, macOS y Fedora: si hay otro, lo eligió el usuario.
    local -a defaults=('%m%# ' '%n@%m %1~ %# ' '[%n@%m]%~%# ')
    local hook

    ((${defaults[(Ie)$PROMPT]})) && source $_kanmuru_folder/prompt.zsh
    ((${+_terminal_edits})) || source $_kanmuru_folder/editing.zsh
    source $_kanmuru_folder/completion.zsh
    [[ -n $_kanmuru_asks ]] && source $_kanmuru_folder/complete.zsh
    unset _kanmuru_folder

    # zsh ya está recorriendo la lista: lo recién añadido esperaría al siguiente.
    for hook in ${precmd_functions:|before}; do
        $hook
    done
    unfunction _kanmuru_load
}
[[ -o interactive ]] && precmd_functions+=(_kanmuru_load)

[[ -r ${ZDOTDIR:-$HOME}/.zshenv ]] && source ${ZDOTDIR:-$HOME}/.zshenv
