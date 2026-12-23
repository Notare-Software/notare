# Layout and collision rules

Every mark the layout engine draws gets its place from these rules, so the
same score always renders the same way and no two marks overlap. Distances are
in staff spaces (sp), the gap between two staff lines; device scaling
multiplies them all equally. The rules apply to Panorama and Wrapped layouts.

The code lives in `crates/notare-layout`: horizontal room in
`prepare.rs` (`space_bar`), vertical placement in `placement.rs`, the rows
of one staff in `rows.rs` (`StaffRows::draw` has their order) and the rows
above the top staff in `system.rs` (`Engraver::system_rows`). The test
`rule_tests::marks_never_collide` checks every fixture against them.

## Core model

- **R1. Every mark has a box.** Glyphs use their SMuFL bounding box; text uses
  measured Inter widths, with ascent 0.75 and descent 0.25 of its size.
- **R2. Skylines.** Each staff on each line records the box of everything it
  draws: staff lines, notes, stems, beams, accidentals, dots, articulations,
  tuplets, ties and slurs, then each mark as it is placed.
- **R3. Fixed order, inside out.** Marks are placed one row at a time in the
  order of the tables below. A row moves outward until every one of its boxes
  clears the skyline by the row's padding. Earlier means closer to the staff.
- **R4. Rows stay level.** Every mark in a row on one staff and line shares one
  baseline, set by the member that needs the most room.
- **R5. Explicit placement wins the side, not the order.** A mark set Above or
  Below goes on that side, in its normal place in that side's order. Dynamics
  set Above are placed just inside the Chord Symbols.
- **R6. User offsets.** A horizontal offset moves the mark before its row is
  placed, so the row makes room for it where it lands. Vertical offsets are
  not applied yet.
- **R7. Deterministic ties.** If two marks in one row would still overlap, the
  later one moves out to a further row just outside it. Overlap never stands.

## Above the staff (1 = closest)

| Order | Mark | Padding (sp) |
| --- | --- | --- |
| 1 | Articulations, when the stem points down | drawn with the note |
| 2 | Tuplet brackets and numbers, stems up | drawn with the notes |
| 3 | Fingerings, one over the other with the highest note's on top; then Technique and plain text (pizz., straight mute), each on its own | 0.35 / 0.5 |
| 4 | Ottava lines (8va, 15ma) | 0.6 |
| 5 | Trills, rit. and accel. | 0.6 |
| 6 | Chord Symbols | 1.0 |
| 7 | Bar numbers, then section names (2 sp Inter Bold, top staff), always at least 3 sp above the staff | 0.5 / 0.8 |
| 8 | Tempo marks, Rehearsal Marks, system text (top staff) | 1.0 |

## Below the staff (1 = closest)

| Order | Mark | Padding (sp) |
| --- | --- | --- |
| 1 | Articulations, when the stem points up | drawn with the note |
| 2 | Tuplet brackets and numbers, stems down; then the fingerings of a second voice and of an instrument's lower staves | drawn with the notes / 0.35 |
| 3 | Ottava lines (8vb, 15mb) | 0.6 |
| 4 | Lyrics, always nearest the notes | 1.0 |
| 5 | Dynamics, hairpins and expression text, below the lyrics, with any Technique or plain text set Below | 0.8 |
| 6 | Pedal marks and lines | 0.8 |

Dynamics and hairpins share one baseline; a hairpin is centered 0.5 sp above
it. Staves are stacked by their overall bounds with at least 1.5 sp between
them and 8 sp from staff to staff.

A section name sits over the first full bar of its section. A pick-up bar
before it is left unlabeled; a section that is only a pick-up keeps its name
over that bar.

## Horizontal spacing

Each rule is a minimum distance; a bar widens until every minimum holds.
Stretching a Wrapped line only adds space, so it keeps them. Line breaks use
the widened bars, so a crowded bar moves to the next line instead of being
squeezed.

- **H1. Rhythm.** The gap after a note is 1.3 + 2.3 × √(length in quarter
  notes) sp.
- **H2. Notehead extras.** Accidentals add 1.1 sp, plus 0.3 sp for each extra
  one in a chord (up to three) and 0.8 sp if bracketed. Each grace note adds
  1.3 sp. A clef change adds 3.0 sp; a key change adds its width plus 1.0 sp.
  A bracket around a notehead adds 0.45 sp on its side, an arpeggio sign
  1.1 sp before the note, and each scoop, plop, fall or doit 1.4 sp on its side.
  When a section starts partway along a line with another clef than the music
  before it, the new clef is drawn before its first bar line and adds its width
  plus 0.6 sp.
- **H3. Lyrics** are centered on the notehead. Neighbours need 0.8 sp between
  them, or 1.6 sp when a hyphen joins them.
- **H4. Bar lines.** Lyrics, dynamics, expression text and Chord Symbols stay
  0.5 sp clear of the ink of both bar lines of their bar, including the extra
  width of double and final bar lines. A first mark too wide for the room
  before the first note moves every note in the bar right; a last mark too
  wide widens the bar's end. Lyric hyphens and extender lines may cross.
- **H5. Dynamics** (words of dynamic letters) are centered on the notehead;
  other expression text starts at the note. Neighbours need 0.8 sp. A hairpin
  starts 0.4 sp after a dynamic at its start, ends 0.4 sp before one at its
  end, and is at least 2.0 sp long; within a bar the notes move apart to fit.
- **H6. Chord Symbols** are centered on their beat's notehead. Neighbours
  need 1.0 sp.
- **H7. System row.** Tempo marks, Rehearsal Marks and system text start at
  least 1.0 sp after the one before.

## Marks on one note

- **Bows, mutes, harmonics and snap pizzicato** go above the staff whatever the
  stem does, 0.4 sp clear of what is there. The other articulations go on the
  notehead's side.
- **An arpeggio sign** runs 0.6 sp past the top and bottom notes. One that goes
  on to another staff of the instrument is a single sign through both.
- **Tremolo strokes** cross the stem outside its beams and flags. A tremolo
  between two notes is drawn as strokes between their stems, and both notes
  show the whole value.
- **A tie** goes on the side away from the stem, unless its side is set. Let
  ring draws a short tie that leads to no note.

## Slurs

A slur goes above unless every stemmed note at its ends has its stem up. Its
ends sit past the notehead, or by the stem tip on the stem side, and clear
articulations on the notehead side by 0.4 sp. The ends stay at their notes
however steep the slur. The curve has steep ends and a flatter middle, and
bends further (up to 0.8 + 0.15 × width sp, at most 4 sp) until it clears the
notes in between; only past that limit do the ends move out. Tuplet brackets move outside any slur on their side. The skyline
follows the curve itself, not its control points, so marks above a slur sit
close to it.

The = in a metronome mark is drawn as two strokes rather than text, so every
renderer puts it on the same pixels.

## Not covered yet

- Staff-to-staff spacing uses each staff's overall bounds, not its skylines.
- Hairpins that cross a bar line are not lengthened.
- One verse of lyrics; more verses would stack as further rows.
