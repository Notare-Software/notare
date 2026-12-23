# Phase 3.1: Tab and percussion (in progress)

The first step of [Phase 3](phase-3.md): tab staves, drum staves and Chord
Diagrams, drawn the same everywhere and entered with each key map's own keys.
The file format already holds all of it, so no field is added.

**Gate:** a guitar part with tab and Chord Diagrams and a drum part are entered
in Notare alone, with each key map's own keys, and look the same in the editor
and both viewers.

## Pull requests

| # | What it adds | State |
| --- | --- | --- |
| 1 | Tab and drum staves drawn in the editor and both viewers; the new instruments in the Add instrument list | Done |
| 2 | Entering tab: strings and frets in all three key maps, adding and removing a tab staff, tunings, capo | Next |
| 3 | Entering drums: keys in all three key maps, a list of the drums beside the canvas, a dialog for the drum map | Planned |
| 4 | Chord Diagrams: shapes for guitar and ukulele, and an editor for others | Planned |

## Decisions

1. A tab staff below its notation staff shows only the fret numbers. A tab staff
   that stands alone shows the rhythm too, with stems, flags and beams.
2. A new guitar starts with notation only. One command adds or removes a tab
   staff, and another shows the tab alone.
3. Chord Diagrams come from built-in guitar and ukulele shapes. The user can
   pick another shape or click one in a small fretboard.
4. They stand above every Chord Symbol, on the instruments they are turned on
   for.
5. With a capo, tab and diagrams count from the capo and Chord Symbols keep the
   chord that sounds. "Capo 2" stands at the start.
6. Kick and hi-hat pedal go into voice 2 on their own: hands up, feet down.
7. The drum map can be changed in a small dialog: add, remove and rename drums,
   and set the line, notehead, stem and sound of each.
8. Bends, slides, hammer-ons and pull-offs are not part of this step. They need
   new fields in the file and are the next guitar item in the
   [backlog](backlog.md).

## Tab

- **Strings.** Without a stored `string`, a note goes on the string where the
  chord as a whole has the lowest frets. The string is stored only when the user
  chooses it. When a stored string cannot play the note, another one is used,
  and when none can, the staff shows a question mark.
- **Transposing.** The fret comes from the pitch, so tab stays right after any
  transposition, also the viewer's.
- **Notes.** A cross notehead is an X, a ghost note is in brackets and a
  harmonic is in angle brackets. A tied note is not repeated. A slash has no
  fret.

### Keys

| | Sibelius | Finale | Dorico |
| --- | --- | --- | --- |
| String | Up, Down | Number row | Up, Down |
| Fret | Number row; two digits typed quickly for 10 and up | Keypad, or Ctrl+Shift+number; Ctrl+keypad adds 10 | Number row; two digits typed quickly for 10 and up |
| Duration | Keypad; `=` and `-` in laptop mode | Ctrl+Alt+keypad, or Ctrl+Alt+Shift+number | `=` longer, `-` shorter |
| Move on | Right | By itself | Space or Right |

## Percussion

- **The drum map** gives every drum its line, notehead and stem. A drum staff
  has no key signature and no accidentals, and transposing leaves it alone.
- **Instruments.** Drum Kit on five lines; Cajon, Tambourine, Shaker and Claps
  on one.
- **Pitches** cannot be entered on a drum staff.

### Keys

| | Sibelius | Finale | Dorico |
| --- | --- | --- | --- |
| Choose a drum | A letter enters the drum on that line, read in the treble clef | Up, Down | Up, Down |
| Enter it | The letter; Shift+Alt+1 changes to the drum with the cross notehead there | Return | Y, or the letter of its line |

A click in the list of drums enters that drum at the caret in every key map.

## Not in this step

Sound (step 3.5), bar repeat signs, tab and drums in MusicXML (steps 3.3 and
3.4).
