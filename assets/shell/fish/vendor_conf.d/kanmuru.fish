# Kanmuru añade su carpeta a XDG_DATA_DIRS para que fish encuentre su prompt. Aquí
# ya la ha leído: se quita para que no la hereden los demás programas. Solo la suya,
# porque flatpak y snap añaden las suyas al arrancar fish.
set -l folder (string replace -r '/fish/vendor_conf\.d/?$' '' -- (status dirname))
set -l others
for other in (string split : -- $XDG_DATA_DIRS)
    test "$other" = "$folder"
    or set -a others $other
end
set -gx XDG_DATA_DIRS (string join : -- $others)

# Donde Kanmuru pregunta cómo sigue un comando. No es para los demás programas.
set -g _kanmuru_asks $KANMURU_ASKS
set -e KANMURU_ASKS

status is-interactive
or exit 0

if test -n "$_kanmuru_asks"
    # También en los modos de vi.
    for mode in default insert
        bind -M $mode \e\[63000u _kanmuru_answer
    end
end

# --- Marcas alrededor del prompt, como en `marks.zsh` -------------------------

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
    printf '\e[22;2t\e]2;terminal:shell;%s\a\e[23;2t' $told >/dev/tty
end

function _kanmuru_before_prompt --on-event fish_prompt
    set -g _kanmuru_report $_kanmuru_next
    set -e _kanmuru_next
    set -g _kanmuru_prompt (math 0$_kanmuru_prompt + 1)
    _kanmuru_tell_names
    # `config.fish`, `fish_config` o starship pueden haber puesto otro.
    _kanmuru_wrap fish_prompt _kanmuru_mark_prompt
    functions -q fish_right_prompt
    and _kanmuru_wrap fish_right_prompt _kanmuru_mark_right
end

# Cambia una función por otra que la llama.
function _kanmuru_wrap -a name wrapper
    string match -q "*$wrapper*" -- (functions $name)
    and return
    functions -e _kanmuru_plain_$name
    functions -c $name _kanmuru_plain_$name
    function $name -V wrapper
        $wrapper $argv
    end
end

function _kanmuru_return
    return $argv[1]
end

function _kanmuru_mark_prompt
    set -l code $status
    # El modo de vi va delante del prompt: las marcas no quedarían en su sitio.
    if functions -q fish_mode_prompt; and string length -q -- (fish_mode_prompt)
        _kanmuru_return $code
        _kanmuru_plain_fish_prompt $argv
        return
    end
    _kanmuru_return $code
    set -l text (_kanmuru_plain_fish_prompt $argv | string collect -N)
    if string match -q '*terminal:command*' -- $text
        printf %s $text
        return
    end
    # Sin número, Kanmuru deja la línea a fish: aún no sabe editar como vi.
    set -l number "?prompt=$fish_pid-$_kanmuru_prompt"
    string match -q '*vi*' -- $fish_key_bindings
    and set number ''
    printf '\e]8;;terminal:command%s\a \e]8;;\a' "$_kanmuru_report"
    # Si ya empieza por una fila vacía, como el de starship, se aprovecha.
    string match -qr '^(\e\[[\d;]*m)*\n' -- $text
    or printf '\n'
    printf '\e]8;;terminal:input%s\a%s\e]8;;\a' $number $text
end

function _kanmuru_mark_right
    set -l text (_kanmuru_plain_fish_right_prompt $argv | string collect)
    test -n "$text"
    and printf '\e]8;;terminal:right\a%s\e]8;;\a' $text
end
