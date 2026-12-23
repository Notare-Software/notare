# Finale keys

A cheat sheet for Notare's two Finale key maps, chosen in **Note Input ›
Keyboard** or Preferences: **Finale** is Finale's Full keyboard set and
**Finale Laptop** its Laptop Set. On macOS, Ctrl is Cmd and Alt is Option.
"The last note" is the one just typed, or the selected one.

This page is generated; see `apps/desktop/src/cheat_sheet.rs`.

## Durations

| | Finale | Finale Laptop |
| --- | --- | --- |
| Choose a duration: 0 a 128th, 1 a 64th, 5 a quarter, 7 a whole, 8 a double whole | `Keypad 1` to `Keypad 8` | `0` to `8` |
| Choose a duration, with or without a keypad (0 a 128th) | `Ctrl+Shift+Alt+0` to `Ctrl+Shift+Alt+8` | `Ctrl+Shift+Alt+0` to `Ctrl+Shift+Alt+8` |
| Change the last note's duration | `Alt+0` to `Alt+8` | `Alt+0` to `Alt+8` |
| Dot, or undot, the last note | `.`, `Keypad .` | `.` |
| Start a triplet on the last note | `9`, `Keypad 9` | `9` |
| Start a tuplet of any ratio on the last note | `Alt+9`, `Alt+Keypad 9` | `Alt+9` |

## Notes and rests

| | Finale | Finale Laptop |
| --- | --- | --- |
| Add a note, at the octave nearest the last one | `A` to `G` | `A` to `G` |
| Add a note at the caret's height | `Return`, `Keypad Enter` | `Return` |
| Move the caret up or down | `Up`, `Down` | `Up`, `Down` |
| Move the caret an octave | `Shift+Up`, `Shift+Down` | `Shift+Up`, `Shift+Down` |
| Rest | `Keypad 0`, `0`, `Tab`, `Shift+Return`, `Alt+Return` | `Tab`, `Shift+Return`, `Alt+Return` |
| Turn a note into a rest, or back | `R` | `R` |
| Make the last note a grace note | `Alt+G` | `Alt+G` |
| Grace note before the next note | `Ctrl+G` | `Ctrl+G` |
| Appoggiatura before the next note | `Ctrl+Alt+G`, `Ctrl+Shift+Alt+G` | `Ctrl+Alt+G`, `Ctrl+Shift+Alt+G` |
| Delete | `Delete`, `Backspace`, `Shift+Backspace` | `Delete`, `Backspace`, `Shift+Backspace` |

## Chords

| | Finale | Finale Laptop |
| --- | --- | --- |
| Add a letter to the chord | `Shift+A` to `Shift+G` | `Shift+A` to `Shift+G` |
| Add the caret's height to the chord | `Ctrl+Return` | `Ctrl+Return` |
| Add an interval above, unison to octave | `1` to `8` | `F2` to `F8` |
| Add a ninth above | `Ctrl+Shift+9` | `Ctrl+Shift+F9` |
| Add an interval below, second to ninth | `Shift+2` to `Shift+9` | `Shift+F2` to `Shift+F9` |

## Pitch

| | Finale | Finale Laptop |
| --- | --- | --- |
| Sharp | `=` | `Alt+=` |
| Flat | `-` | `Alt+-` |
| Natural | `N` | `N` |
| Double sharp | `Shift+=` | `Shift+=` |
| Double flat | `Shift+-` | `Shift+-` |
| Up a half step | `Keypad +` | `=` |
| Down a half step | `Keypad -` | `-` |
| Move the last note up or down a step | `Alt+Up`, `Alt+Down` | `Alt+Up`, `Alt+Down` |
| Move the last note an octave | `Shift+Alt+Up`, `Shift+Alt+Down` | `Shift+Alt+Up`, `Shift+Alt+Down` |
| Respell enharmonically | `\`, `Alt+E` | `\`, `Alt+E` |

## Ties, stems and beams

| | Finale | Finale Laptop |
| --- | --- | --- |
| Tie to the next note | `T`, `Keypad /` | `T` |
| Tie to the note before | `Shift+T`, `Ctrl+Keypad /` | `Shift+T` |
| Flip the tie | `Ctrl+F` | `Ctrl+F` |
| Automatic tie direction | `Ctrl+Shift+F` | `Ctrl+Shift+F` |
| Flip the stem | `L` | `L` |
| Force Duration on or off (Notare's own key) | `Shift+O` | `Shift+O` |
| Automatic stem | `Shift+L` | `Shift+L` |
| Break or join the beam from the note before | `/` | `/` |
| Automatic beam | `Shift+/` | `Shift+/` |

## Markings

| | Finale | Finale Laptop |
| --- | --- | --- |
| Articulation: then S staccato, A accent, T tenuto | `Alt+A`, `Keypad *` | `` ` ``, `Alt+A` |
| The same, and keep it for the notes that follow | `Ctrl+Shift+Alt+A`, `Ctrl+Keypad *` | `` Shift+Alt+` ``, `Ctrl+Shift+Alt+A` |
| Clef | `Alt+C` | `Alt+C` |
| Key signature | `Alt+K` | `Alt+K` |
| Time signature | `Alt+T` | `Alt+T` |

## Moving and selecting

| | Finale | Finale Laptop |
| --- | --- | --- |
| Note before or after | `Left`, `Right` | `Left`, `Right` |
| Bar before or after | `Ctrl+Left`, `Ctrl+Right` | `Ctrl+Left`, `Ctrl+Right` |
| Next note of the chord, then the staff above or below | `Ctrl+Up`, `Ctrl+Down` | `Ctrl+Up`, `Ctrl+Down` |
| Layer (voice) 1 to 4 | `Shift+Alt+1`, `Shift+Alt+2`, `Shift+Alt+3`, `Shift+Alt+4` | `Shift+Alt+1`, `Shift+Alt+2`, `Shift+Alt+3`, `Shift+Alt+4` |
| Extend the selection, when the caret is off | `Shift+Left`, `Shift+Right`, `Shift+Up`, `Shift+Down` | `Shift+Left`, `Shift+Right`, `Shift+Up`, `Shift+Down` |
| Extend the selection by bars, when the caret is off | `Ctrl+Shift+Left`, `Ctrl+Shift+Right` | `Ctrl+Shift+Left`, `Ctrl+Shift+Right` |
| Stop note input, then clear the selection | `Esc` | `Esc` |

## Text (Notare's own keys)

| | Finale | Finale Laptop |
| --- | --- | --- |
| Lyrics | `Ctrl+L` | `Ctrl+L` |
| Chord Symbol | `Ctrl+K` | `Ctrl+K` |
| Dynamics and Expression | `Ctrl+E`, `X`, `Alt+X` | `Ctrl+E`, `X`, `Alt+X` |
| Technique | `Ctrl+T` | `Ctrl+T` |
| Rehearsal Mark | `Ctrl+R` | `Ctrl+R` |

## On a tab staff

These keys are different there. The others work as above. In the Laptop Set,
two digits typed quickly are one fret: Ctrl+Shift with 1 and 2 for 12.

| | Both |
| --- | --- |
| Choose a string | `1` to `8` |
| Go to the string above or below | `Up`, `Down` |
| Enter a fret on the string and move on | `Keypad 0` to `Keypad 9` |
| Enter frets 10 to 19 | `Ctrl+Keypad 0` to `Ctrl+Keypad 9` |
| Enter a fret without a keypad | `Ctrl+Shift+0` to `Ctrl+Shift+9` |
| Enter fret 0 | `Return`, `Keypad Enter` |
| Choose a string, and add the next fret to the last note | `Alt+1` to `Alt+8` |
| Choose a duration: 0 a 128th, 5 a quarter, 7 a whole | `Ctrl+Alt+Keypad 0` to `Ctrl+Alt+Keypad 8` |
| Change the last note's duration | `Ctrl+Alt+0` to `Ctrl+Alt+8` |
| Play the last note on the string above or below | `Alt+Up`, `Alt+Down` |

## On a percussion staff

These keys work with the drums of the drum map there. The others work as
above, but a drum has no pitch and no accidentals. Kick and hi-hat pedal go
into voice 2 by themselves.

| | Finale | Finale Laptop |
| --- | --- | --- |
| Choose the next drum up or down; two on one line are two steps | `Up`, `Down` | `Up`, `Down` |
| Enter the chosen drum | `Return`, `Keypad Enter` | `Return` |
| Add the chosen drum to the last note | `Ctrl+Return` | `Ctrl+Return` |
| Enter the drum on that line, read in the treble clef | `A` to `G` | `A` to `G` |
| Add the drum on that line to the last note | `Shift+A` to `Shift+G` | `Shift+A` to `Shift+G` |
| Change the last note to the next drum up or down | `Alt+Up`, `Alt+Down` | `Alt+Up`, `Alt+Down` |

## Window

| | Both |
| --- | --- |
| Command palette | `Ctrl+Shift+K` |
| Arrangement panel | `F9` |
| Inspector | `F10` |
| Preview | `Ctrl+Shift+P` |
| Undo history | `Ctrl+Shift+Z` |
| New score | `Ctrl+N` |
| Open | `Ctrl+O` |
| Save | `Ctrl+S` |
| Save as | `Ctrl+Shift+S` |
| Quit | `Ctrl+Q` |
| Undo | `Ctrl+Z` |
| Redo | `Ctrl+Y` |
| Cut | `Ctrl+X` |
| Copy | `Ctrl+C` |
| Paste | `Ctrl+V` |
| Select all | `Ctrl+A` |
| Zoom in | `Ctrl+=` |
| Zoom out | `Ctrl+-` |
| Collapse ribbon | `Ctrl+F1` |

## Different from Finale

- **Backspace** deletes, as Delete does. In Finale it clears the caret and
  Shift+Backspace deletes; both delete here.
- **Ctrl+E** opens Expression text. In Finale it switches between Page and
  Scroll view, which the View tab does here.
- **Ctrl+L, Ctrl+K, Ctrl+T and Ctrl+R** open lyrics, Chord Symbols, Technique
  text and Rehearsal Marks, which Finale enters with its tools.
- **Esc** stops note input, then clears the selection. There are no tools to
  return to.
- **4 and 5** outside note input don't respace the music: Notare always
  spaces it.
- **F6** adds a sixth in the Laptop Set, as in Finale.

Change Instrument has no key of its own, as in Finale: it is in the Home tab,
the Notations menu and the Command palette.

These Finale keys do nothing yet. They are in the [backlog](backlog.md),
marked Finale: **6 to 9** outside note input (programmable
transpositions), **Ctrl+Alt+V** (paste several times) and **Ctrl+Shift+V**
(paste through a filter). **H** (hide or
show) and **Alt+/** (flatten a beam) do nothing: Notare has neither.
