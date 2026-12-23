# Phase 3.1: Tab and percussion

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
| 2 | Entering tab: strings and frets in all three key maps, adding and removing a tab staff, tunings, capo | Done |
| 3 | Entering drums: keys in all three key maps, a list of the drums beside the canvas, a dialog for the drum map | Done |
| 4 | Chord Diagrams: shapes for guitar and ukulele, and an editor for others | Done |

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

- **Where the notes are.** A tab staff below its notation has no notes of its
  own. The caret is shown on the tab staff, and what is typed there goes on the
  notation staff with its string.
- **Staves.** Tab staff and Tab only are on Home › Instruments and in the
  Command palette. Turning them on and off changes no note.
- **Tuning and capo.** They are in the Score panel, below each guitar and bass:
  the common tunings, a field for any other (`D2 A2 D3 G3 B3 E4`, from the
  lowest string) and the capo. A new tuning or capo keeps the notes and changes
  the frets.

### Keys

These apply while the caret or the selection is on a tab staff.

| | Sibelius | Finale | Dorico |
| --- | --- | --- | --- |
| String | Up, Down | Number row | Up, Down |
| Fret | Number row; two digits typed quickly for 10 and up | Keypad, or Ctrl+Shift+number; Ctrl+keypad adds 10; in the Laptop Set two digits typed quickly | Number row; two digits typed quickly for 10 and up |
| Duration | Keypad; `=` and `-` in laptop mode | Ctrl+Alt+keypad, or Ctrl+Alt+Shift+number | `=` longer, `-` shorter |
| Chord | Another string before moving on | Alt+string, then the fret | Another string before moving on |
| Move on | Right | By itself | Space or Right |

A digit within half a second of another makes one fret with it. Outside note
input a fret changes the selected note. In every key map, Play on the string
above and below (Note Input › Edit) keep the pitch and change the string;
Finale has Alt+Up and Alt+Down for them. In Dorico's a letter enters the note
of that name at its lowest fret on the string.

A click on a tab staff during note input chooses the place and the string; the
fret is typed.

## Percussion

- **The drum map** gives every drum its line, notehead and stem. A drum staff
  has no key signature and no accidentals, and transposing leaves it alone.
- **Instruments.** Drum Kit on five lines; Cajon, Tambourine, Shaker and Claps
  on one.
- **Pitches** cannot be entered on a drum staff, and drums only on theirs. A
  passage of one does not move or paste to the other.
- **Voices.** A drum whose stem points down in the drum map goes into voice 2
  and any other into voice 1, whichever of the two the caret is in. Voices 3
  and 4 are the user's own choice and stay, and so does the voice of a tuplet.
- **The list of drums** is at the top of the Inspector while the caret or the
  selection is on a drum staff, from the highest drum to the lowest.
- **With the mouse,** a click during note input enters the drum written nearest
  the pointer, and Shift-click adds it to the notes there.
- **The Drum map dialog** opens from that list, Home › Instruments and the
  Command palette. Everything changed in it is one edit. A drum that the music
  uses can't be removed.

### Keys

| | Sibelius | Finale | Dorico |
| --- | --- | --- | --- |
| Choose a drum | A letter enters the drum on that line, read in the treble clef | Up, Down | Up, Down |
| Enter it | The letter; Shift+Alt+1 changes to the drum with the cross notehead there | Return, or the letter of its line | Y, or the letter of its line |
| Chord | Shift+letter | Shift+letter, or Ctrl+Return | Chord mode (Q) |
| Change the drum | Up, Down | Alt+Up, Alt+Down | Alt+Up, Alt+Down |

When several drums are on lines with the same letter, it is the one nearest the
last drum. The key map's octave arrows go to the drum with the same letter above
or below. Up and Down stop at every drum, also at several on one line. The only
drum of a staff answers to every letter. An interval adds the drum written that
far from the note, and does nothing where the drum map has none.

A click in the list of drums enters that drum at the caret in every key map.

## Chord Diagrams

- **What is drawn.** Strings, frets, finger dots, barres, open and muted
  strings, the fingers when the file has them, and the fret number of a shape
  up the neck. The diagram is above its Chord Symbol and is selected with it.
- **Turning them on.** Chord Diagrams is in the Text tab, in the Score panel
  below each guitar and ukulele, and in the Command palette. It is on or off for
  each instrument. Turning it on shows its Chord Symbols too.
- **Built-in shapes** are for the standard guitar and ukulele tunings, and for
  tunings with the same distances between the strings, such as a half step down.
  In any other tuning, such as Drop D, or for a chord without a shape, the
  symbol is alone until the user makes a shape. N.C. has no diagram.
- **Slash chords** have the bass note on the lowest string played.
- **Capo.** Shapes are counted from the capo: D with a capo on the second fret
  is a C shape.
- **Transposing,** also in a viewer, gives the new chord its built-in shape.
- **Choosing another.** Change Chord Diagram opens from the Inspector, the Text
  tab, a right-click on a Chord Symbol and the Command palette. It offers the
  other shapes, and a fretboard to click one on: a fret puts a finger there or
  takes it off, and above the nut a string is open or not played. The fretboard
  moves up the neck, and one finger can lie across the lowest fret.
- **Where it counts.** The shape is for every symbol of that chord or only for
  the selected one. It is used by the instruments with that many strings, so a
  guitar and a ukulele can share a score. A stored shape that no longer fits the
  chord, because the capo or the tuning changed, is passed over.

## Not in this step

Sound (step 3.5), bar repeat signs, tab and drums in MusicXML (steps 3.3 and
3.4).
