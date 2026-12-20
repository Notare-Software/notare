# Phase 2: editor MVP

From the roadmap: the Iced canvas with sections, arrangement, linked repeats,
views and Preview; Sibelius and Finale Simple keyboard entry, mouse entry and
undo; voices, grace notes, alternate endings and Rehearsal Marks; a CPU
rendering fallback (tiny-skia for the UI, `vello_cpu` for the canvas) and a
Force CPU rendering setting.

**Gate:** a lead sheet and a 4-part choir score can be entered end to end in
Notare alone, including on a machine with no GPU.

The work landed in three pull requests.

## 1. Editing engine (#11)

- **Commands** in `notare-engine::edit`: score info, instruments, sections
  (name, pick-up, key, time, tempo, changes, transpose, hidden instruments),
  the arrangement (move, remove, linked repeat, duplicate, make independent,
  alternate endings), views, and the music itself (notes and chords, rests,
  tuplets, ties, articulations, grace notes, Chord Symbols, lyrics for a
  section or for one linked repeat, Rehearsal Marks, text and lines).
- **Overwrite and Insert.** Overwrite trims what the new note covers and ties
  a note across a barline; Insert pushes later music along.
- **Undo** keeps a copy of the score before each command (up to 500 steps),
  with the command's name for the menu.
- **Key maps** in `notare-engine::input`: Sibelius (keypad values, letters,
  intervals, arrows) and Finale Simple (number values, letters, Enter at the
  caret, R, T, F2–F8 intervals). Both share voices (Alt+1–4), grace notes
  (Ctrl+G) and the text shortcuts (Ctrl+L, K, E, T, R).
- **Templates**: blank, lead sheet, SATB choir, voice and piano.
- `notare-layout` returns an **editor map** with each staff, bar and event's
  position, which the canvas uses for hit testing.

## 2. CPU rendering fallback (#12)

- The display list becomes **shared primitives** painted by Vello on the GPU
  or by `vello_cpu` on the CPU. The CPU goldens match the GPU goldens under
  the usual tolerance.
- The editor picks a backend at start: GPU when a hardware adapter is found,
  otherwise CPU, with the UI drawn by tiny-skia. `--cpu-render`,
  `NOTARE_RENDERER` and **Force CPU rendering** in About override it.
- `--smoke-test` opens the window, takes a screenshot and checks that music
  was drawn. CI runs it with forced CPU under Xvfb.

## 3. The editor (this PR)

- **The board.** Each section in the arrangement is its own strip, laid out
  by the shared engraver, stacked from top to bottom. Alternate endings sit to
  the right of the section they end. A linked repeat is a slim row that opens
  (click its header) to show the source's music greyed, with its own lyrics.
  Sections that are not in the arrangement wait on the Shelf. Instrument
  names stay pinned on the left as the board scrolls.
- **Note input** with either key map, the toolbar Keypad, or the mouse: in
  note input a shadow note follows the pointer and a click places it;
  Shift-click adds a note to a chord. Clicking selects a note or places the
  caret in a bar.
- **Lyrics, Chord Symbols, Rehearsal Marks and text** are typed in a box under
  the canvas. For lyrics, Space moves to the next note and a hyphen splits a
  word; for Chord Symbols, Space moves on.
- **Arrangement, Views and Score panels** on the left; the **Inspector** on the
  right sets the selected section's name, key, time, pick-up, tempo,
  transposition and instruments.
- **Preview** lays the song out as the viewer would on a phone, tablet or
  desktop, portrait or landscape, for the full score, a view or one part, and
  transposed.
- **Files**: New from a template, Open and Save (`.notare`, or plain
  `.notare.json`). Files from a newer schema open read-only.

### How the gate was met

`apps/desktop/src/gate.rs` drives the editor through the same messages the
window sends (key presses from both key maps, clicks on the canvas at the
positions the board reports, the panels' buttons), with the CPU renderer:

- **Lead sheet** (Sibelius keys): pick-up, key, tempo, notes with a flat and
  eighth notes, Chord Symbols, two-syllable lyrics, a Rehearsal Mark, a grace
  note, a chorus entered with the mouse including a Shift-click chord, two
  alternate endings, and the repeated verse's own lyrics; then undo and redo.
- **Choir** (Finale Simple keys): four staves, a second voice in the alto,
  lyrics under soprano and bass, a linked repeat, an Amen section, and a view
  for the women's voices.

Each score is saved, opened again, compared, validated and painted on the
board and in Preview with `vello_cpu`; the pictures are written to
`target/gate/`. The same steps were also run by hand in the real window under
Xvfb with forced CPU rendering.

### Not in this phase

- Sections are reordered with Up and Down, not dragged. There is no minimap.
- Hidden instruments are left out of a section's strip rather than drawn as
  thin lines.
- Copy and paste, slurs and hairpins by mouse, and MusicXML and MIDI come
  later (Phase 3).
