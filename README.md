# Kanmuru

[Español](README.es.md)

A lightweight terminal with tabs and split panes for Linux (x86_64) and macOS 13+ (Intel and Apple Silicon).

![Completing commands, splitting panes, searching actions and changing the theme](assets/demo.gif)

- **Small.** It draws text on the CPU: about 20 MB of memory with one idle tab (Linux, X11).
- **Tabs and panes** that come back, with their folders, when you reopen it.
- **Commands as blocks:** jump between them and copy the output of one.
- **No AI, accounts, cloud or telemetry.**

The interface is in Spanish if your system is, and in English otherwise; you can change it in the settings. On macOS it works, but it has been tested less, and on Apple Silicon only
by automated tests.

## Install

```
curl -fsSL https://github.com/PedroZPS/kanmuru/releases/latest/download/install.sh | sh
```

It installs to `~/.local/bin/kanmuru`. Run it again to update.

On Linux it also adds a menu entry, and needs glibc 2.35 or later (Ubuntu 22.04, Debian 12). On macOS it
creates `Kanmuru` in `~/Applications`, to open it from Spotlight or the Dock.

If you had it when it was called `terminal`, `install.sh` removes the old program, and your settings and tabs
are copied the first time you open it. In your shell files, change `TERM_PROGRAM == terminal` to
`TERM_PROGRAM == kanmuru`.

## Build

```
cargo run --release
```

On Debian and Ubuntu you can also install the `.deb` from the
[latest release](https://github.com/PedroZPS/kanmuru/releases/latest). To build it yourself, with
[cargo-deb](https://github.com/kornelski/cargo-deb):

```
cargo deb
sudo apt install ./target/debian/kanmuru_*.deb
```

To publish a version: `git tag v0.1.0 && git push origin v0.1.0`.

## Shortcuts

| Action | Linux | macOS |
|---|---|---|
| Copy | Select, or `Ctrl+Shift+C` | Select, or `Cmd+C` |
| Paste | `Ctrl+Shift+V` or middle click | `Cmd+V` |
| Select what you are typing | `Shift+arrows`; by word, `Ctrl+Shift+←/→` | `Shift+arrows`; by word, `Option+Shift+←/→`; to the edge, `Cmd+Shift+←/→` |
| Select all, undo | `Ctrl+Shift+A`, `Ctrl+Z` | `Cmd+A`, `Cmd+Z` |
| Cut | `Ctrl+Shift+X` | `Cmd+X` |
| Go to the start or end | `Home`, `End` | `Cmd+←/→` |
| Delete to the start | `Ctrl+U` | `Cmd+Backspace` |
| New tab | `Ctrl+Shift+T` | `Cmd+T` |
| Switch tabs | `Ctrl+Tab`, `Ctrl+Shift+Tab` | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| Go to a tab | `Alt+1` to `Alt+9` | `Cmd+1` to `Cmd+9` |
| Move a tab | Drag it, or `Ctrl+Shift+PgUp/PgDn` | Same |
| Rename a tab | Double click | Double click |
| Split right | `Ctrl+Shift+D` | `Cmd+D` |
| Split down | `Ctrl+Shift+E` | `Cmd+Shift+D` |
| Move between panes | `Alt+Shift+arrows` | `Cmd+Option+arrows` |
| Maximize a pane, or restore it | `Ctrl+Shift+Enter` | `Cmd+Shift+Enter` |
| Close the window | `×` button | `Cmd+Q` or its button |
| Close a pane | Its `×` button or `Ctrl+Shift+W` | Its `×` button or `Cmd+W` |
| Previous or next command | `Ctrl+Shift+↑/↓` | `Cmd+↑/↓` |
| Copy the output of a command | "Copy output" button, on hover | Same |
| Back to the bottom | `↓` button, or start typing | Same |
| Search | `Ctrl+Shift+F`; `Enter` and `Shift+Enter` to move | `Cmd+F`; same |
| Open a link | `Ctrl` + click | `Cmd` + click |
| Command palette | `Ctrl+Shift+P` | `Cmd+Shift+P` |
| Settings | `Ctrl+,` | `Cmd+,` |
| Font size | `Ctrl +`, `Ctrl -`, `Ctrl 0` | `Cmd +`, `Cmd -`, `Cmd 0` |

If a program uses the mouse, `Shift` + drag selects text.

## Notifications

A tab shows a ring while a program is running in it. If one that took over 10 seconds ends, or any rings the
bell, the tab is marked with `●` when you are not looking at it. If the window is in the background, you also
get a desktop notification.

To get them from Claude Code, choose `terminal_bell` in `/config`, under notifications.

## Reopening

It restores tabs, panes and their folders, but not the programs that were running. It starts fresh if:

- you closed the last tab instead of the window;
- you open it from a specific folder, or another window is already open.

## Writing commands

Commands are written in Kanmuru's own editor, the same in zsh, fish and bash 5.1 or later:

- **Editing.** Click to place the cursor, select with the mouse or `Shift`, undo with `Ctrl+Z` (`Cmd+Z`), and add a
  line with `Shift+Enter`.
- **History**, shared by every window and shell; it starts with a copy of theirs. `↑` goes back through the commands
  that start like yours, `→` accepts the gray suggestion (`Alt+→`, a word) and `Ctrl+R` searches. A space in front
  keeps a command out of it. When nothing in it matches, the suggestion is a file or folder: `cd ~/Doc` → `uments/`.
- **`Tab`** finishes the word or opens a menu, which narrows as you type: `Tab` or the arrows move through it,
  `Enter` or a click chooses, and `Esc` closes it.
- **Colors.** Commands that do not exist are red, and paths that exist are underlined.

A line separates each command from the next, and points out the ones that fail or take long. If you have your own
prompt, such as starship, powerlevel10k or oh-my-zsh, yours stays; if not, you get Kanmuru's.

Your files are not touched, and nothing changes outside Kanmuru. The shell keeps its own line inside other programs,
in SSH and tmux, with the keys of vi, and in the bash that comes with macOS, which is too old: `brew install bash`
gives you a newer one. To always write in the line of the shell, set `editor = false`; `shell_integration = false` also removes the prompt
and the separation between commands. If your `~/.zshrc` loaded `prompt.zsh`, `editing.zsh` or `completion.zsh`,
remove that line.

## Settings

Use the `⚙` button or `Ctrl+,` (`Cmd+,` on macOS). Changes apply immediately and are saved to
`~/.config/kanmuru/config.toml`, which you can also edit by hand: everything is optional and it is read at
startup.

```toml
language = "system"       # system, es or en
theme = "dracula"         # dracula, tokyo-night, catppuccin, original or light
opacity = 0.93
blur = 40                 # 0 to 80 on macOS; on KDE Wayland, only on or off, at startup
padding = 12
cursor = "block"          # block, beam or underline
system_title_bar = false
notifications = true
restore_tabs = true
side_tabs = true          # false: on top
font_family = "JetBrains Mono"
font_size = 14
font_weight = "medium"    # medium or normal
shell = "/usr/bin/fish"
shell_args = []
shell_integration = true  # prompt and separation between commands
editor = true             # false: write in the line of the shell

# Only to change colors of the theme.
[colors]
foreground = "#d8d8d8"
background = "#16181d"
selection = "#3b4a66"
# Black, red, green, yellow, blue, magenta, cyan and white; then the bright ones.
ansi = [
  "#24272e", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#c8ccd4",
  "#6b7280", "#f0868e", "#b1d696", "#f2d399", "#82c4f8", "#d79be8", "#7accd6", "#ffffff",
]
```

## License

[MIT](LICENSE). `vendor/iced_tiny_skia` (MIT) and `vendor/softbuffer` (MIT or Apache-2.0) keep their own. The JetBrains Mono and Noto Sans
fonts, in `assets/fonts`, are under the OFL.
