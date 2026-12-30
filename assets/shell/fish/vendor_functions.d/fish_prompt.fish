# El prompt de Kanmuru, igual que `prompt.zsh`. Si el usuario tiene el suyo, fish no
# lee este archivo.

# Aparte de `fish_prompt`, que se repite cada vez que se redibuja la línea.
function _kanmuru_find_branch --on-event fish_prompt
    set -g _kanmuru_branch (git branch --show-current 2>/dev/null)
end
_kanmuru_find_branch

function fish_prompt
    # La ruta entera, como en zsh: fish deja cada carpeta en una letra, salvo que el
    # usuario elija otra cosa. Exportada, o `prompt_pwd` no la vería.
    set -q fish_prompt_pwd_dir_length
    or set -lx fish_prompt_pwd_dir_length 0
    printf '%s%s%s' (set_color blue) (prompt_pwd) (set_color normal)
    test -n "$_kanmuru_branch"
    and printf ' %s%s%s' (set_color magenta) $_kanmuru_branch (set_color normal)
    printf '\n%s❯%s ' (set_color green) (set_color normal)
end
