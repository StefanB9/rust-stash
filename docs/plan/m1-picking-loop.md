# Milestone 1: the core picking loop

Status: approved 2026-12-09.

## Goal

On Windows, keyboard first: import files → filter to a person and tags → pick → copy the file →
paste it into an upload field. Censoring, captions, detection, video decoding, smart filters
and suggestions come in later milestones (see the end).

## Decisions taken in planning

| Topic | Decision |
|---|---|
| Platform | Windows 10/11 only in M1. Developed in a Linux container: every change type-checks for `x86_64-pc-windows-msvc`; you run the app and send screenshots |
| GUI | GPUI from `zed-industries/gpui`, git dependency pinned to `72729192` (the rev Zed ships). Upgrades move the pin to Zed's current rev: a documented exception to the `cargo upgrade` workflow |
| Storage | `<library>/.stash/library.json`, written atomically (temp file + rename); thumbnails in `.stash/thumbs/` |
| Import | Files are **moved** into `<library>/<person-slug>/` (or `_unfiled/`, or `_multiple/` for several people) and named `<readable-stem>-<hash8>.<ext>`; relabelling a file moves it |
| Own code | Pure-Rust crates are fine; no external binaries, no C libraries. What does not exist in Rust, we write |
| Video in M1 | Imported, tagged, filtered and copied like anything else; shown as a placeholder tile with the duration read from the container by our own minimal MP4 and WebM readers |
| Size presets | Not in M1: copy hands over the original file |
| Checks | `cargo xtask check` gains `cargo check --workspace --all-targets --target x86_64-pc-windows-msvc` |

## Defaults I would take unless you say otherwise

1. **Duplicates:** exact duplicates (same BLAKE3) are skipped with "jump to existing". Near
   duplicates (64-bit dHash, Hamming distance ≤ 6) are imported but flagged "possible
   duplicate of …", with the same jump.
2. **Filter bar:** typed query language that turns into chips as you type. Plain words match a
   person or alias first, then a tag:
   `@belle #feet -#anal kind:gif rating>=4 portrait res>=1080 after:2025-01-01 unfiled`.
   People OR together; tags AND together. Backspace on an empty bar removes the last chip;
   `Ctrl+Backspace` clears all.
3. **Sort:** date added (default, newest first), rating, resolution, random. `S` cycles the
   sort, `R` reshuffles (a new seed: the core takes the seed, the app makes it).
4. **Grid:** justified rows (row height adjustable with `Ctrl+=`/`Ctrl+-`), virtualised, with
   thumbnails decoded off the UI thread. Hovering a GIF animates it in place.
5. **Viewer:** `Enter`/`Space` opens full screen; arrows move; `Esc` back to the grid.
6. **Labelling:** `P` assigns people (autocomplete over names and aliases, Enter to create a
   new person), `T` tags (autocomplete, Enter commits, comma separates several), `0`–`5`
   rate. The unfiled pile is a filter (`U`).
7. **Copy:** `C` copies as a file (CF_HDROP: pastes into upload fields and Explorer),
   `Shift+C` as an image (stills only), `Ctrl+Shift+C` as a path. `N` copies and moves to the
   next item.
8. **Import:** drag and drop onto the window, or `Ctrl+O` opens the system file dialog.
   Watch folders and URL import come later.
9. **Help:** `?` shows every binding, generated from the same table the app dispatches on.
10. **Library location:** chosen on first start; remembered in
    `%APPDATA%\stash\config.json`.
11. **Clipboard on Windows:** `clipboard-win` (pure Rust over Win32), behind a `Clipboard`
    trait. GPUI's own clipboard has text and images but no file lists.

## Crates

| Crate | Holds | New dependencies |
|---|---|---|
| `stash-core` | Domain types and logic, no I/O: `ItemId`, `Tag`, `Person`/`Roster`, `Item`, `Library`, filter model + query parser + chips, sort and seeded shuffle, file-name guessing, dHash distance, key map (actions, chords, help text) | `serde` |
| `stash-media` (new) | All file I/O behind a `Fs` trait: library store, import pipeline (hash, dedup, decode, thumbnail, move), MP4/WebM duration readers | `blake3`, `image` (jpeg, png, gif, webp only), `serde_json` |
| `stash` | The GPUI app. View-model logic (selection, navigation, filter editing, key dispatch) in plain Rust, tested without GPUI; views kept thin | `gpui`, `gpui_platform`, `clipboard-win` (Windows only) |

The existing `Name` example and the `run` command are removed; `Stopwatch`/`WallClock` stay.
Each new dependency gets its justification in the commit that adds it.

## Order of work (each step is a feature branch → PR into `dev`)

1. **Core domain:** ids, tags, people and aliases, media values, `Item`, `Library` + serde.
2. **Core querying:** filter model, query parser, chips, sort and shuffle, file-name guessing.
3. **Media layer:** `Fs` trait, store, import pipeline with dedup, thumbnails, container readers.
4. **xtask:** the Windows type-check step.
5. **App shell:** GPUI window, library picker, grid with thumbnails, viewer, key map, help
   overlay. **First screenshot round with you.**
6. **App copy** (moved ahead of labelling on 2026-12-13, so the clipboard is tested on
   Windows early): file, picture and path copy, copy-and-next.
7. **App labelling and filtering:** filter bar + chips, people and tag entry, rating, unfiled.
8. **App import:** drag-and-drop and dialog import, duplicate prompt. **Second screenshot round, end-to-end test on Windows.**

Tests follow `CLAUDE.md`: test first, property tests for the parsers, filter evaluation and
sorting (1000 cases), fakes for files, clock and clipboard.

## Later milestones (order to be planned together)

- **Censoring:** manual regions (box, brush, polygon), five styles, one-key toggle, per-part
  toggles, presets; the render pipeline; Reddit size presets.
- **Captions:** templates, styling, auto-fit, variants.
- **Detection:** ONNX body-part detector (`tract-onnx`, a model you supply); face suggestions.
- **Video:** our own H.264 decoding for thumbnails and trimming; GIF, MP4 and WebM export.
- **Smart filters and tag suggestions; watch folders; URL import and link archiving.**
