# Contributing

Issues and pull requests are welcome, in English or Spanish.

## Reporting a bug

Open an [issue](https://github.com/PedroZPS/kanmuru/issues/new/choose) with your system, your version and the
steps to reproduce it. A screenshot helps when something looks wrong.

## Proposing a change

For anything bigger than a small fix, open an issue first, so nobody works on something that will not fit.
Kanmuru aims to stay small: no built-in AI, accounts, cloud, telemetry or code editor.

## Building

You need stable Rust. `cargo run` builds and opens it. Before sending a pull request:

```
tools/check.sh
```

GitHub runs the same checks on Linux and macOS. They also compare the window with the images in `snapshots/`. If you
changed the look on purpose, `tools/snapshots.sh` updates the ones of your system, and `tools/demo.sh`, on Linux, the
pictures of the README.

## Code

- Names are in English. The existing comments are in Spanish; write yours in either language.
- Comments explain why, not what.
- Every text in the interface goes in both languages, with `tr` or `tr_format!` (`src/language.rs`). If you do
  not speak one of them, say so in the pull request.
- Each fixed bug comes with a test, if it can be reproduced in one.
- Before adding a dependency, check that it saves more than it weighs.

[`CLAUDE.md`](CLAUDE.md) has the full conventions, in Spanish. The copies in `vendor/` are explained in their
`NOTAS.md`.
