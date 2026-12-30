# Prompt para fish con las marcas que usa Kanmuru para separar los comandos, igual
# que `prompt.zsh`. Si el usuario tiene el suyo, fish no lee este archivo.

function _kanmuru_after_command --on-event fish_postexec
    set -l code $status
    set -l lines (string split \n -- $argv[1])
    set -g _kanmuru_next "?"(count $lines)",$code,$CMD_DURATION,"(string escape --style=url -- $argv[1])
end

# Lo que se puede ejecutar aquí, para que Kanmuru sepa darle color. Va como título
# de la ventana, y se recupera el que hubiera.
function _kanmuru_tell_names
    set -l names (functions -n) (builtin -n) (abbr --list)
    set -l told (string join : -- $PATH)";$names"
    test "$told" = "$_kanmuru_names"
    and return
    set -g _kanmuru_names $told
    # No por la salida: la primera vez es la del propio prompt.
    printf '\e[22;2t\e]2;terminal:shell;%s\a\e[23;2t' $told >/dev/tty
end

# Aparte de `fish_prompt`, que se repite cada vez que se redibuja la línea.
function _kanmuru_before_prompt --on-event fish_prompt
    set -g _kanmuru_report $_kanmuru_next
    set -e _kanmuru_next
    _kanmuru_tell_names
    set -g _kanmuru_prompt (math 0$_kanmuru_prompt + 1)
    set -g _kanmuru_branch (git branch --show-current 2>/dev/null)
end
_kanmuru_before_prompt

function fish_prompt
    # La ruta entera, como en zsh: fish deja cada carpeta en una letra, salvo que el
    # usuario elija otra cosa. Exportada, o `prompt_pwd` no la vería.
    set -q fish_prompt_pwd_dir_length
    or set -lx fish_prompt_pwd_dir_length 0
    printf '\e]8;;terminal:command%s\a \e]8;;\a\n' "$_kanmuru_report"
    printf '%s%s%s' (set_color blue) (prompt_pwd) (set_color normal)
    test -n "$_kanmuru_branch"
    and printf ' %s%s%s' (set_color magenta) $_kanmuru_branch (set_color normal)
    printf '\n\e]8;;terminal:input?prompt=%s\a%s❯%s\e]8;;\a ' $fish_pid-$_kanmuru_prompt (set_color green) (set_color normal)
end
