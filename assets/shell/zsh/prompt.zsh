# El prompt de Kanmuru, para quien no tenga el suyo: la ruta, la rama de git y ❯.

_kanmuru_prompt_text=$'%F{blue}%~%f%(1V. %F{magenta}%1v%f.)\n%F{green}❯%f '

_kanmuru_use_own_prompt() {
    # Los de serie de zsh, macOS y Fedora: si hay otro, lo eligió el usuario.
    local -a defaults=('%m%# ' '%n@%m %1~ %# ' '[%n@%m]%~%# ')
    ((${defaults[(Ie)$PROMPT]})) && PROMPT=$_kanmuru_prompt_text
    [[ $PROMPT == "$_kanmuru_prompt_text" ]] || return
    # Con psvar, el nombre de la rama nunca se interpreta como código.
    psvar[1]=$(git branch --show-current 2>/dev/null)
}
