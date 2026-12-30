# Roadmap

What Barchasb gets next, compared with gLabels, Label LIVE and BarTender
UltraLite. Each plan is complete enough to be built in sessions of its own.

| Order | Plan | Parts |
|---|---|---|
| 1 | [Barcodes](barcodes.md) | 3 |
| 2 | [Editing](editing.md) | 3 |
| 3 | [Shapes and pictures](shapes-and-pictures.md) | 3 |
| 4 | [Text](text.md) | 4 |
| 5 | [Data](data.md) | 3 |
| 6 | [Printing and labels](printing.md) | 5 |
| 7 | [Templates, the command, Windows and Mac](templates-and-platform.md) | 3 |

The order is a proposal. Only these parts need another one first:

| Part | Needs |
|---|---|
| Shapes and pictures 2 (white inside, shadows) | Editing 1 (white that covers) |
| Text 1 (white on black) | Editing 1 (white that covers) |
| Text 2 (symbols) | Shapes and pictures 1 (SVG) |
| Data 2 (own values) | Data 1 (`{now}` and the new formulas) |
| Data 3 (serial numbers) | Data 2 |
| Printing 5 (sheets) | Printing 2 (PDF) and 4 (normal printers) |
| Templates 2 (lists in the command) | Best after Data 2 and 3, else asked values and serial numbers come later |

## How to build a part

Every part is built with the `/agent-team` skill. Only you can start it, by
typing it in a new session, with Opus 5.6 or newer and `/effort xhigh`:

```
/agent-team Build part 1 of roadmap/barcodes.md, 2 review rounds
```

Each part has its own line to copy. Build one part per session, in the order of
the plan. The number of review rounds is a proposal: 2 where label files, lists
or real prints are at risk, else 1.

## Rules for every part

The team lead copies these into the `design.md` of the session.

1. **Read first.** The plan, this page, and the code it names. The line numbers
   are those of commit `17efaaa`; later the code has moved, so look for the
   names. If the code and the plan do not agree, the code is right.
2. **Ask the open questions** of the part before anything is built, with the
   recommended answer first. Everything else in the plan is decided.
3. **Old label files stay as they are.** They open, look and print exactly as
   before, byte for byte. A new field has a default that means "as before", and it
   is not written when it has its default (`skip_serializing_if`, as in
   `src/label.rs:113`). An older Barchasb refuses a file with a new field. That is
   accepted. A new kind of data inside a `.barchasb` file gets a folder of its own
   and a higher `VERSION` (`src/file.rs`).
4. **What you see is what is printed.** The window shows the bitmap of the core
   (`render::draw_object`). Nothing is drawn a second time in the window.
5. **One wrong label stops the whole print** (`print_labels`,
   `app/src/commands.rs`). A new way to go wrong becomes a `Problem`
   (`src/painter.rs:16`): `Broken` is red, everything else is yellow.
6. **Two languages.** Every text of the window has its name in
   `app/src/texts.rs` and its words in `app/src/texts/english.rs` and
   `persian.rs`. Every message of `src/` and `app/src/` has a line in
   `app/src/texts/messages.rs`. `app/tests/logic/persian.rs` fails if one is
   missing. In core messages about an object, the sentence starts with a verb
   ("has no data.").
7. **No real print.** Tests use only the fake `lp` in `tests/data/fake-lp`. For a
   print on the real printer, ask the user first and say how many labels it
   uses, as few as possible. The roll of the user is 101 x 63.5 mm.
8. **No size corrections.** The printer was measured at 11.81 dots per mm, which
   is what 300 dpi gives.
9. **Git.** Work on `master`, no new branch. Commit and push only when the user
   asks.
10. **New libraries** must have a licence that fits GPL-3.0-or-later (MIT,
    Apache-2.0, BSD, ISC and OFL do). Take the version of the plan or a newer
    one, and commit `Cargo.lock`.
11. **Documents.** Update `docs/guide.md` (the window), `docs/label-files.md` (the
    fields of the label file), the features in `README.md`, the user parts of
    `README.fa.md`, and `examples/all-objects.json` for a new kind of object. Then
    take the finished features out of the plans in both READMEs, and write "Done"
    beside the part in its plan.
12. **As simple as possible.** Reuse what is there. No setting that nobody asked
    for, no dead code.
13. **The page on GitHub.** Its description and topics must stay true. Change them
    when something in them is no longer right, or when a feature is added that
    people would search for: another printer language (ZPL), another system
    (Windows, macOS), another kind of list or code, another language of the
    window, or a new name. Small features and fixes do not belong there. Do it when
    the change is pushed, not before, and tell the user the old and the new text:
    ```sh
    gh repo view --json description,repositoryTopics
    gh repo edit --description "…" --add-topic zpl --remove-topic …
    ```
    The description is one or two short sentences. Every topic is a word that
    people search for, and there can be at most 20.
14. **Releases.** Make one only when the user asks. Every release has a changelog,
    in `CHANGELOG.md` and on its page on GitHub. `release.yml` copies it to the
    page, and stops when the version has none.
    - **Number:** as [Semantic Versioning](https://semver.org) says. Until 1.0, new
      features raise the middle number (0.5.0 to 0.6.0), and a release with only
      fixes raises the last one. It is the same in `Cargo.toml`, `app/Cargo.toml`
      and `Cargo.lock`.
    - **Changelog:** a new section on top, `## [0.6.0] - 2027-01-31`, as
      [Keep a Changelog](https://keepachangelog.com) says: Added, Changed,
      Deprecated, Removed, Fixed, Security, only those that are needed. It holds
      everything since the last tag (`git log v0.5.0..HEAD`) that a user notices, in
      their words. Each point is one line, because GitHub would show a line break.
      The link of the version goes to the end of the file.
    - **Then**, when the tests pass:
      ```sh
      git commit -m "Release 0.6.0"
      git tag -a v0.6.0 -m "Barchasb 0.6.0"
      git push origin master v0.6.0
      ```
      Wait for the run on GitHub, and look at the page: the notes and the files.
    - **At last**, put the new `version` and `sha256` into `flake.nix`, for those who
      have it from Nix. With the first release after 0.6.0, the package there also
      needs `gtk4` and `wrapGAppsHook4` in place of WebKitGTK, `gtk3`, `libsoup_3`,
      `glib-networking` and `wrapGAppsHook3`. GitHub knows the checksum, and `sha256`
      takes it as printed, with `sha256:` in front. The command does not draw a
      window, so open the window once too, and in it the file window (Ctrl+O):
      ```sh
      gh release view v0.6.0 --json assets --jq '.assets[] | .name + " " + .digest'
      nix build && result/bin/barchasb preview examples/test-label.json /tmp/label.png
      result/bin/barchasb-app
      git commit -m "Update the Nix package to 0.6.0" flake.nix && git push
      ```

## A new kind of object

These places have to know it. The compiler finds most of them, but not the last
three.

- `src/label.rs`: the struct, `Object` (line 98), `check` (424), `content` (470),
  `area` (480), `kind` (494)
- `src/render.rs:38`: drawing it
- `src/fill.rs:31`: only if it takes `{values}`
- `src/painter.rs:222` `dots_to_keep_free`: only if it needs a white border
- `app/src/objects.rs`: `ObjectType` and `new_object`
- `app/src/texts/english.rs` and `persian.rs`: the names
- `app/src/list.rs` `drawn_with`: only if it takes `{values}`
- `app/src/add_bar.rs`: its button, and `app/src/settings/`: its settings
- `app/src/texts/messages.rs`: its name in the messages

## Commands

All inside `nix develop`:

```sh
cargo test                                # the library and the command
cargo test -p barchasb-app                # the window, without a screen
cargo clippy --workspace --all-targets
cargo fmt --all
cargo build --release -p barchasb-app     # before the next command
python3 app/tests/real_window.py check    # the real window on a hidden screen
```
