# Kanmuru añade su carpeta a XDG_DATA_DIRS para que fish encuentre su prompt. Aquí
# ya la ha leído: se quita para que no la hereden los demás programas.
if set -q KANMURU_DATA_DIRS
    set -gx XDG_DATA_DIRS $KANMURU_DATA_DIRS
    set -e KANMURU_DATA_DIRS
else
    set -e XDG_DATA_DIRS
end
