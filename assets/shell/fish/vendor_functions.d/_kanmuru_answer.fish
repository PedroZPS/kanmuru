# Contesta a Kanmuru cómo puede seguir un comando, como `complete.zsh`.
function _kanmuru_answer
    read -lz question <$_kanmuru_asks/question
    # La primera línea es el número de la pregunta.
    set -l parts (string split -m 1 \n -- $question)
    # Sin las letras que sustituye ni si es un archivo: fish da la palabra entera, y
    # las carpetas ya acaban en barra.
    _kanmuru_complete "$parts[2]" 2>/dev/null | string replace -r '^' \t\t >$_kanmuru_asks/answer
    printf '\e[22;2t\e]2;terminal:complete;%s\a\e[23;2t' $parts[1] >/dev/tty
end

function _kanmuru_complete
    if string match -qr '^([4-9]|[12]\d|3\.([4-9]|\d\d))' -- $version
        complete --escape -C $argv[1]
        return
    end
    # Hasta la 3.4 no sabe poner las barras que necesita cada palabra.
    for line in (complete -C $argv[1])
        set -l parts (string split -m 1 \t -- $line)
        set parts[1] (string replace -ra '[\s\'"()<>&|;*?\[\]{}#\\\\]' '\\\\$0' -- $parts[1])
        string join \t -- $parts
    end
end
