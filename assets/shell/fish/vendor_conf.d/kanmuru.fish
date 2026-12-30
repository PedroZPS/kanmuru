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
if set -q KANMURU_ASKS
    set -g _kanmuru_asks $KANMURU_ASKS
    set -e KANMURU_ASKS
    if status is-interactive
        # También en los modos de vi.
        for mode in default insert
            bind -M $mode \e\[63000u _kanmuru_answer
        end
    end
end
