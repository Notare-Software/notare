# Dorico keys

A cheat sheet for Notare's Dorico key map, chosen in **Note Input ›
Keyboard** or Preferences. On macOS, Ctrl is Cmd and Alt is Option, except
where a row says otherwise.

This page is generated; see `apps/desktop/src/cheat_sheet.rs`.

## Note input

| | Keys |
| --- | --- |
| Start at the selection, or stop | `Shift+N`, `Return` |
| Stop note input, then clear the selection | `Esc` |
| Move the caret on by the chosen duration | `Space` |
| Move the caret by the grid, or to the next note | `Left`, `Right` |
| Move the caret by a bar | `Ctrl+Left`, `Ctrl+Right` |
| Move the caret to the staff above or below | `Up`, `Down` |
| Move the caret to the top or bottom staff | `Ctrl+Up`, `Ctrl+Down` |
| Grid finer or coarser | `Alt+[`, `Alt+]` |

## Notes and rests

| | Keys |
| --- | --- |
| Choose a duration: 1 a 128th, 4 a 16th, 5 an eighth, 6 a quarter, 7 a half, 8 a whole, 9 a double whole | `1` to `9` |
| Dotted notes on or off (or the duration twice quickly) | `.` |
| One to four dots, then none | `Alt+.` |
| Add a note, at the octave nearest the last one | `A` to `G` |
| Add a note above the last one | `Shift+Alt+A` to `Shift+Alt+G` |
| Add a note below the last one (on macOS, Control and the letter) | `Ctrl+Alt+A` to `Ctrl+Alt+G` |
| Flat, sharp or natural for the next note | `-`, `=`, `0` |
| Rests on or off: letters then type rests | `,` |
| A rest, while rests are on | `Y` |
| Tie | `T` |
| Delete | `Delete`, `Backspace` |

## Ways of typing

| | Keys |
| --- | --- |
| Chord mode: letters stack above the last note | `Q` |
| Insert mode | `I` |
| What Insert mode moves: the voice, the staff or all staves | `Alt+I` |
| Where Insert mode stops moving | `Shift+Alt+I` |
| Pitch before duration | `K` |
| Lock duration: new pitches over the rhythm there | `L` |
| Force Duration: notes exactly as typed | `O` |
| Tuplet, such as 3:2 | `;` |
| End the tuplet | `:`, `Shift+;` |
| Grace notes on or off | `/` |
| Grace notes with or without a slash | `Alt+/` |
| Next voice | `V` |
| New voice | `Shift+V` |
| New voice for slashes | `Shift+Alt+V` |
| Start a slur, and end it on the selected note | `S`, `Shift+S` |

## Articulations, before the note or on the selection

| | Keys |
| --- | --- |
| Accent | `[` |
| Staccato | `]` |
| Marcato | `'` |
| Tenuto | `#`, `Shift+3`, `\` |
| Staccatissimo | `}`, `Shift+]` |
| Stressed | `{`, `Shift+[` |
| Unstressed (on macOS, `"`) | `@`, `Shift+2`, `"`, `Shift+'` |
| Tenuto and staccato | `~`, `` Shift+` ``, `|`, `Shift+\` |

## Popovers

| | Keys |
| --- | --- |
| Dynamics and hairpins: `p`, `mp<f`, `cresc` | `Shift+D` |
| Key signature: `Eb`, `f#` for F♯ minor, `open` | `Shift+K` |
| Time signature and pick-up: `3/4`, `2+3/8`, `C`, `4/4,1` | `Shift+M` |
| Tempo: `Allegro`, `q=120`, `rit.` | `Shift+T` |
| Clef or octave line: `bass`, `8va` | `Shift+C` |
| Bars and barlines: `2` adds two bars, `-1` deletes one, `2q` adds an irregular bar | `Shift+B` |
| Ornaments: `tr`, `gliss`, `arp`, `fall` | `Shift+O` |
| Playing techniques: `pizz.`, `arco` | `Shift+P` |
| Holds and pauses: `fermata`, `breath`, `caesura` | `Shift+H` |
| Staff text | `Shift+X` |
| System text | `Shift+Alt+X` |
| Lyrics: Space, `-` in a word, `_` for two words on a note | `Shift+L` |
| Chord Symbols: Space and Tab move on, with Shift back | `Shift+Q` |
| Rehearsal Mark | `Shift+A` |
| Add intervals or transpose: `3`, `-6`, `t3` | `Shift+I` |
| Fingering, one for each note of a chord: `1,3,5` | `Shift+F` |
| Tremolos: `///`, `///2` between two notes, `z` a buzz roll | `Shift+R` |
| Cue notes over the selected rests, by instrument: `Clarinet` | `Shift+U` |

## Changing the selection, or the note just typed

| | Keys |
| --- | --- |
| Up or down a step | `Alt+Up`, `Alt+Down` |
| Up or down a half step | `Shift+Alt+Up`, `Shift+Alt+Down` |
| Up or down an octave | `Ctrl+Alt+Up`, `Ctrl+Alt+Down` |
| Respell with the letter above or below | `Alt+=`, `Alt+-` |
| Earlier or later by the grid | `Alt+Left`, `Alt+Right`, `Ctrl+Alt+Left`, `Ctrl+Alt+Right` |
| Shorter or longer by the grid | `Shift+Alt+Left`, `Shift+Alt+Right` |
| Half or twice as long | `Ctrl+Shift+Alt+Left`, `Ctrl+Shift+Alt+Right` |
| Split by the grid, or at the caret | `Alt+U` |
| Move to the staff above or below | `Alt+N`, `Alt+M` |
| Repeat after itself | `R` |
| Flip stems and lines, outside note input | `F` |

## Selecting, outside note input

| | Keys |
| --- | --- |
| Next or previous item | `Tab`, `Shift+Tab` |
| Extend by item | `Shift+Left`, `Shift+Right` |
| Extend by bar | `Ctrl+Shift+Left`, `Ctrl+Shift+Right` |
| Extend by staff | `Shift+Up`, `Shift+Down` |
| More of the same: the bar, the staff, every staff | `Ctrl+Shift+A` |
| Clear the selection | `Ctrl+D` |

## On a tab staff

These keys are different there, during note input. The others work as
above: Space moves on.

| | Keys |
| --- | --- |
| Enter a fret on the string; two digits typed quickly are one fret | `0` to `9` |
| The same, with a keypad | `Keypad 0` to `Keypad 9` |
| Enter a note by name, at its lowest fret on the string | `A` to `G` |
| Go to the string above or below, then to the next staff | `Up`, `Down` |
| A longer duration | `=` |
| A shorter duration | `-` |

## On a percussion staff

These keys work with the drums of the drum map there. The others work as
above, but a drum has no pitch and no accidentals. Kick and hi-hat pedal go
into voice 2 by themselves.

| | Keys |
| --- | --- |
| Choose the next drum up or down, then go to the next staff | `Up`, `Down` |
| Enter the chosen drum | `Y` |
| Enter the drum on that line, read in the treble clef | `A` to `G` |
| Chord mode: drums go on the same beat until it is off | `Q` |
| Change the last note to the next drum up or down | `Alt+Up`, `Alt+Down` |

## Window

| | Keys |
| --- | --- |
| Command palette | `J`, `Ctrl+Shift+K` |
| Arrangement panel | `Ctrl+7` |
| Inspector | `Ctrl+9` |
| Hide panels | `Ctrl+0` |
| Go to bar | `Ctrl+G` |
| Redo | `Ctrl+Shift+Z`, `Ctrl+Y` |
| Zoom in | `Z`, `Ctrl+=`, `Ctrl++` |
| Zoom out | `X`, `Ctrl+-` |
| New score | `Ctrl+N` |
| Open | `Ctrl+O` |
| Save | `Ctrl+S` |
| Save as | `Ctrl+Shift+S` |
| Quit | `Ctrl+Q` |
| Undo | `Ctrl+Z` |
| Cut | `Ctrl+X` |
| Copy | `Ctrl+C` |
| Paste | `Ctrl+V` |
| Select all | `Ctrl+A` |
| Collapse ribbon | `Ctrl+F1` |

## In a popover

Return writes the entry and Esc closes the field. Dynamics and techniques
go once on each selected instrument, and holds on every staff of it;
Alt+Return writes to the selected staves only. Up and Down choose from the
list. During note input a marking goes on the note about to be typed.

To change a marking that is there, click it and press Return, or
double-click it. Delete removes it.

## Different from Dorico

- **Ctrl+1 to Ctrl+5** do nothing: Notare has no Setup, Write, Engrave, Play
  and Print modes.
- **Shift+Up and Shift+Down** do nothing during note input: the caret stays
  on one staff.
- **Space and P** don't play yet; playback comes later.

Change Instrument has no key of its own, as in Dorico: it is in the Home tab,
the Notations menu and the Command palette.

Dorico notations Notare does not have yet are in the [backlog](backlog.md).
