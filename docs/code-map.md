# Code map

Where things are, and where to add the usual ones. Each file starts with a
comment that says what is in it.

## From a key to the screen

1. **A key, click or button** reaches the editor window
   (`apps/desktop/src/app.rs`) as a `Message`.
2. **Note input** (`crates/notare-engine/src/input.rs`) turns keys into
   commands. It knows the three key maps, the caret and the selection, and
   nothing about windows.
3. **A command** (`crates/notare-engine/src/edit/command.rs`) changes the
   score. Nothing else does, which is why everything can be undone.
4. **The layout** (`crates/notare-layout`) turns the score into a display list:
   glyphs, lines and text with a position each.
5. **A painter** draws the display list: `notare-vello` in the editor, a canvas
   in `packages/viewer-core`, and a Flutter painter in
   `packages/viewer-flutter`.

## Crates

| Crate | What is in it |
| --- | --- |
| `notare-model` | The score as it is stored (`score.rs`), loading and saving, versions (`migrate.rs`), what the notation means (`theory.rs`), the string and fret of a note (`fretting.rs`) and the kinds of line (`line_kind.rs`) |
| `notare-engine` | Commands (`edit/`), note input and popovers (`input/`), bars, tempo, transposition, the instruments to add (`templates.rs`), their drum maps (`percussion.rs`) and common tunings (`tunings.rs`). A player who changes instrument is in `edit/instruments.rs`, cue notes in `edit/cues.rs` and `input/cues.rs`. Tab is in `edit/fretted.rs` and `input/tab.rs`, drums in `edit/drums.rs` and `input/drums.rs`. The built-in Chord Diagrams are in `diagrams.rs` |
| `notare-layout` | `prepare.rs` works out what each bar holds and its width, `bar_rests.rs` the multi-bar rests, `instruments.rs` the names where a player changes instrument, `cues.rs` the cue notes, `line_breaks.rs` the lines, `shape.rs` the lines of each kind of staff, `seats.rs` where the notes of one moment sit beside each other, `engrave.rs` the notes, `tab.rs` the frets, `diagram.rs` the Chord Diagrams, `tremolo.rs` and `marks.rs` what stands on and beside them, `curves.rs` ties and slurs, `rows.rs` and `system.rs` the marks around the staves, `draw.rs` puts them together |
| `notare-vello`, `notare-theme` | Painting on the desktop, and the design tokens |
| `notare-wasm`, `notare-ffi` | What the web and Flutter viewers call |

A crate uses only the ones above it in this table (`notare-theme` uses none).
A rule about music that two of them need goes in `notare-model`.

## The editor window (`apps/desktop/src`)

| File | What is in it |
| --- | --- |
| `app.rs`, `app/` | The window's state. Messages are grouped by area in `app/message.rs`, and each group is handled in one file of `app/` |
| `commands.rs`, `commands/table.rs` | Every command: its name, icon, when it can run and what it does |
| `shell.rs` | Running a command, and the rules for when one can run |
| `ui.rs`, `ribbon.rs`, `menus.rs`, `overlays.rs`, `popovers.rs` | What the window shows |
| `board.rs`, `painter.rs`, `surface.rs` | The canvas: where the sections are, drawing them, and the mouse on them |
| `gate*.rs` | Tests that use the editor as a person would |

## Where to add

**A change to the score.** Add a `Command` in `edit/command.rs`, its line in
`apply` (`edit.rs`) and its function in the file of `edit/` for that area. Add
an example to `crates/notare-engine/tests/commands.rs`, which does not compile
without one, and refresh its snapshot.

**A button or a palette command.** Add it to `Cmd` and `Cmd::all` in
`commands.rs`, and a line for it in `commands/table.rs`. Then put it in a
group in `ribbon.rs` or a menu in `menus.rs`.

**A key.** Note input keys are in `input/sibelius.rs`, `finale.rs` and
`dorico.rs` of the engine; keys for the window are in
`apps/desktop/src/keymaps/`. The key map snapshots in
`crates/notare-engine/tests/key-maps` show what each key does.

**A kind of line.** Add it to `LineKind`, and draw it in `rows.rs`.

**Another marking.** Store it in `score.rs`, add the command that writes it,
give it a function in `rows.rs` or `system.rs` and a place in the order there
(see the [layout rules](layout-rules.md)), and let a popover in
`input/popover.rs` type it.

**A clef, barline, articulation or other name.** Add it to its list in
`names.rs` and to the schema (a test compares the two), then draw it.

**A field in the file.** Follow the steps in the
[file format](file-format.md#changing-the-format). If a command could leave it
pointing at something that is gone, `edit/tidy.rs` puts that right.

## Snapshots

Three sets of files record what the code does, and change only on purpose. Run
the test with `UPDATE_SNAPSHOTS=1` and commit the result:

| Test | Records |
| --- | --- |
| `cargo test -p notare-layout` | The display list of every fixture |
| `cargo test -p notare-engine --test key_maps` | What every key does in each key map |
| `cargo test -p notare-engine --test commands` | What every command does to a score |
