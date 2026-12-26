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
| 6 | Chord Symbols, once above each instrument that shows them, over its top staff | 1.0 |
| 7 | Chord Diagrams, on the instruments that show them, each centered over its Chord Symbol | 0.5 |
| 8 | Bar numbers, then section names (2 sp Inter Bold, top staff), always at least 3 sp above the staff | 0.5 / 0.8 |
| 9 | Tempo marks, Rehearsal Marks, system text (top staff) | 1.0 |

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
them and 4 sp from the bottom line of one to the top line of the next, which is
8 sp from top to top for staves of five lines.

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

- **H8. Notes side by side.** Where a 2nd puts a notehead out of its usual
  place, the notes before and after it on the staff stay 0.4 sp clear of its
  noteheads, accidentals and dots.

## 2nds and shared staves

The code is in `seats.rs`, which works out everything that starts at one
moment on one staff together.

- **N1. A 2nd in a chord** has a notehead on each side of the stem, the lower
  note always on the left. In a cluster the notes alternate, from the one the
  stem starts at. An altered unison (F and F♯) is drawn like a 2nd. A note
  without a stem follows the side its stem would be on.
- **N2. A 2nd between two voices** puts the lower voice right of the upper one,
  0.15 sp from notehead to notehead, or 0.25 sp beside a whole note. The upper
  voice keeps its place in the column. Where the voices cross, the upper one
  moves instead, so that no stem runs through a note.
- **N3. A unison between two voices** shares one notehead when both would draw
  the same one: both black or both half notes, with the same dots. Any other is
  drawn side by side as in N2, and so are two whole notes.
- **N4. Accidentals** go left of all the noteheads of the moment, in both
  voices. The highest is closest to them; one less than a 7th below another goes
  in a column further left.
- **N5. Dots** line up right of all the noteheads. A note on a line has its dot
  in the space above, or below when the other note of a 2nd has that space. When
  only the voice on the left is dotted, its dots stay next to it and the other
  voice moves right of them.

## Marks on one note

- **Bows, mutes, harmonics and snap pizzicato** go above the staff whatever the
  stem does, 0.4 sp clear of what is there. The other articulations go on the
  notehead's side.
- **An arpeggio sign** runs 0.6 sp past the top and bottom notes. One that goes
  on to another staff of the instrument is a single sign through both.
- **Tremolo strokes** cross the stem outside its beams and flags. A tremolo
  between two notes is drawn as strokes between their stems, and both notes
  show the whole value.
- **A tie** goes on the side away from the stem, unless its side is set. Where
  voices share the staff it goes on the stem side instead, above for the upper
  voice and below for the lower one, so that their ties never cross. It starts
  after the note's dot when the dot is on its side. Let ring draws a short tie
  that leads to no note.

## Multi-bar rests

Only in the part of one instrument, unless the reader turns them off.

- Two or more full bars with nothing in them but rests become one bar 11 sp
  wide: a line 0.7 sp thick on the middle of the staff between two thin ones,
  1.2 sp from the barlines, with the number of bars in time signature digits
  above the staff.
- A section name, a Rehearsal Mark, system text, a tempo mark, a barline other
  than a single one, a new key, time signature or clef and the name of a new
  instrument start a new rest.
- A bar stays by itself when the part shows something in it: a Chord Symbol, a
  text, a fermata or a line such as a hairpin. So do a pick-up and a bar of an
  irregular length.
- Every bar keeps an equal share of the width, and a line never breaks inside a
  rest.

## Instrument changes

- The new instrument's name stands above the player's first staff where it
  starts, as Technique text. So does the player's own when the next section goes
  back to it.
- In the part of one instrument, "To Piccolo" stands where the last note before
  the change is over, or at the start when there is none. With no rest between
  the two, it is left out.
- An instrument the player puts down before a note is played on it is not named
  in the part. In the score a stored change always is, so it can be selected.
- A new key signature or clef is drawn where the change is, also inside a bar:
  the clef first, then the key signature, then the note.
- The name beside the staff is that of the instrument in use where the line
  starts.

## Cue notes

- They are drawn only in the part of one instrument, at 70% of the usual size,
  over the bars where the player rests. All of a cue's stems go one way, away
  from the staff's middle, and the player's own rest moves to the other side.
- The short name of the instrument that plays stands above the staff where the
  cue starts.
- They sound at their own pitch, so they are transposed for the reader. A cue
  that needs more than three ledger lines in the reader's clef gets the clef that
  needs the fewest. The reader's clef returns before the player's next note, or at
  the end of the bar when none follows in it. After the last bar it is left out.
- Rests, ties, slurs, tuplets, articulations, grace notes and lyrics come along.
  Dynamics and other texts don't.
- Drums on a staff with pitches, and any cue on a staff without five lines, show
  only the rhythm, as crosses.
- A note that is still held when the player comes in is cut off there.
- A bar with cue notes is never part of a long rest.
- An event stored with `cue` is small too, in the score as well as the part.
- On the editor's canvas a bracket with "Cue: Clarinet" stands above the staff in
  place of the notes. The name is short when the full one does not fit.

## Time signatures

Every staff shows its time signature on one vertical line, past the widest key
signature of the staves shown.

## Tab staves

- The strings are 1.5 sp apart. Frets are 1.6 sp Inter, centered on the notehead
  of the staff above, and the string is left out behind them with 0.12 sp on
  each side. Wide numbers move the notes apart.
- A staff that follows another shows the TAB clef and the frets alone: no time
  signature, rests, ties, slurs, tuplets or texts, which the staff above has.
- A tab staff that stands alone shows its rhythm. Stems go down and start 0.85 sp
  outside the strings, whatever string the note is on; with two voices the first
  one's go up. A half note has a short stem and a whole note none. Dots stand by
  the stem.
- Neither has a key signature or accidentals.
- "Capo 2" stands at the start above the instrument's top staff.

## Percussion staves

- Each drum has the place, notehead and stem of the drum map; a notehead or stem
  set on the note itself wins.
- There is no key signature and no accidental.
- A staff with fewer than five lines is centered where the middle line of five
  would be. Its barlines reach 1 sp past the middle when there is one line.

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
