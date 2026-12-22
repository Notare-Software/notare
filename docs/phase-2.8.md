# Phase 2.8: Dorico experience (planned)

From the roadmap: give Dorico users a home by adding a third key map,
alongside Sibelius and Finale. Dorico's defaults are built for a laptop
keyboard: durations on the number row, pitches on A to G, and a Shift plus a
letter popover for nearly every notation. Notare's engine already has most
of what the map needs (overwrite and Insert entry, tuplets of any ratio,
grace notes, voices, rests that fill gaps in voice 1, splitting at
barlines), so most of this phase is the key map and a popover layer.
Popovers are an app-wide feature: Sibelius and Finale users get them too, on
the keys they already use.

**Gate:** a Dorico user enters the Phase 2 lead sheet and choir score using
only Dorico's default keys, and no key does something other than what
Dorico does. In every key map, a time signature, key signature, clef, tempo
and dynamic can each be typed into a popover opened from the ribbon, the
Command palette or, where the key map has one, its key.

The study behind this list is the Dorico UX and keyboard shortcuts
reference, taken from Steinberg's Dorico Pro 6.2 help (the 6.2.40 release,
November 2026). Dorico Elements and SE share these defaults. Windows keys
are shown; on macOS, Ctrl is Cmd and Alt is Option, except where a row says
otherwise.

**Groundwork, done before the phase:** each key map now owns all of its keys,
including text, voices, arrows and Esc, and its shortcuts, Keypad and
preferences, and buttons run commands without pressing another profile's
keys. [Adding a key map](development.md#adding-a-key-map) has the steps.

## 1. App-wide keys and the Dorico profile

The Dorico profile's keys win. Only the short app-wide list in the
[spec](spec.md#note-input) works the same in every profile: Ctrl+N, O, S,
Shift+S and Q; Ctrl+Z and Ctrl+Y; Ctrl+X, C, V and A; Ctrl+= and Ctrl+- (and
Ctrl+scroll) to zoom; Esc; Ctrl+F1 for the ribbon; and F6 to move focus.
Dorico uses those keys the same way, or does not use them. Every other key
is bound by this profile, and a key press reaches the app-wide list only
when the profile leaves the key unbound.

Notare's own keys that Dorico gives another meaning, and what this profile
does with them:

| Key | Notare's own meaning | Dorico | In the Dorico profile |
| --- | --- | --- | --- |
| Space | Hold and drag to pan | Advance the caret by the current duration; play or stop outside note input | Advance the caret; play and stop once playback exists (Phase 3); pan with middle-drag |
| Up, Down | Change pitch (Sibelius) or the caret's height (Finale) | Move the caret or selection to the staff above or below | Dorico's meaning; pitch moves to Alt+Up and Down |
| F9, F10 | Arrangement and Inspector panels | F9 fast forward (F7 rewinds) | Panels on Ctrl+7 (left zone) and Ctrl+9 (right zone), Ctrl+0 hides both, as Dorico's zones do; F7 and F9 wind once playback exists |
| Ctrl+Shift+K | Command palette | Not used | The palette opens on J, like Dorico's jump bar; Ctrl+Shift+K stays as an alias |
| Ctrl+Shift+P | Edit or Preview | Playback Options | Edit or Preview has no key here; Ctrl+Shift+P opens playback settings once they exist |
| Ctrl+Shift+Z | Redo | Redo | Redo (no override) |
| Ctrl+L, K, E, T, R | Lyrics, chord symbol, expression, technique, rehearsal mark | Not used, except Ctrl+T (new tab) and Ctrl+R (record MIDI) | Text comes from popovers: Shift+L, Shift+Q, Shift+D, Shift+P, Shift+A |
| Ctrl+G, Ctrl+Alt+G | Grace notes | Ctrl+G goes to a bar | Ctrl+G goes to a bar; grace notes on `/` |
| Alt+1 to 4 | Voices | Not used | Voices on V and Shift+V; Alt+1 to 4 do nothing |
| Ctrl+0, Ctrl+1 | Fit keys not chosen yet | Hide all zones; Setup mode | Ctrl+0 hides the panels; Fit has no key here and stays in the View tab and palette |

## 2. The key map

### Note input

| Action | Key |
| --- | --- |
| Start note input at the selection | Shift+N or Return (or double-click a staff) |
| Stop note input | Esc or Return |
| Advance the caret by the current duration | Space |
| Move the caret by the grid, or to the next note | Right, Left |
| Caret to the next or previous bar | Ctrl+Right, Ctrl+Left |
| Caret to the staff above or below; to the top or bottom staff | Up, Down; Ctrl+Up, Ctrl+Down |
| Extend the caret to the staff above or below | Shift+Up, Shift+Down do nothing during note input: a Dorico gap, in the [backlog](backlog.md) |
| Choose a duration | 1 to 9 on the number row: 4 a 16th, 5 an 8th, 6 a quarter, 7 a half, each step halving or doubling (1 a 128th, 9 a double whole, values Phase 2.7 adds) |
| Dotted notes; cycle up to four dots | `.` (or press the duration twice quickly); Alt+. |
| Flat, sharp, natural for the next note | `-`, `=`, `0`, pressed before the letter |
| Type a pitch at the nearest octave, key signature applied | A to G |
| Force the octave above or below the last note | Shift+Alt+letter; Ctrl+Alt+letter (Ctrl+letter on macOS) |
| Rest mode on or off (a letter or Y then types a rest) | `,` (comma) |
| Tie | T |
| Chord mode (letters stack above the top note) | Q |
| Insert mode; cycle its scope; set a stop position | I; Alt+I; Shift+Alt+I |
| Pitch before duration | K |
| Lock duration: re-pitch an existing rhythm | L |
| Force Duration on or off (see section 3) | O |
| Tuplet popover (`3:2`, `3:2e`, `5:4x`); end the tuplet | `;`; `:` |
| Grace notes on or off; slashed or not | `/`; Alt+/ |
| New voice; new slash voice; next voice | Shift+V; Shift+Alt+V; V |
| Start a slur; end it on the selected note | S; Shift+S |
| Delete the last note or item | Backspace |
| Grid finer or coarser | Alt+[, Alt+] |

Articulations, pressed before or after the note: `[` accent, `]` staccato,
`'` marcato, `#` tenuto (`\` on macOS), `}` staccatissimo, `{` stressed,
`@` unstressed (`"` on macOS), `~` tenuto-staccato (`|` on macOS).

### Editing

| Action | Key |
| --- | --- |
| Raise or lower by a staff step; a semitone; an octave | Alt+Up/Down; Shift+Alt+Up/Down; Ctrl+Alt+Up/Down |
| Respell using the note name above or below | Alt+=, Alt+- |
| Lengthen or shorten by the grid; double or halve | Shift+Alt+Right/Left; Ctrl+Shift+Alt+Right/Left |
| Split notes by the grid, or at the caret | Alt+U |
| Move notes later or earlier; by a grid step | Alt+Right/Left; Ctrl+Alt+Right/Left |
| Move notes to the staff above or below | Alt+N, Alt+M |
| Repeat the selection after itself | R |
| Flip stems, slurs, ties, tuplet brackets and lines | F |
| Next or previous item; nearest note above or below | Right, Left; Up, Down |
| Extend the selection by item, to the bar's end, by staff | Shift+Right/Left; Ctrl+Shift+Right/Left; Shift+Up/Down |
| Select more of the same type | Ctrl+Shift+A |
| Deselect | Ctrl+D |
| Go to a bar | Ctrl+G |
| Command palette (Dorico's jump bar) | J |

### Popovers (every key map)

One small text field opens at the caret or selection, takes a short entry
and closes on Return; Esc cancels. The field and what it understands are the
same in every key map; only the key that opens it differs. Return writes to
every staff of the selected instruments and Alt+Return to the selected staves
or voice only.
In the Dorico profile, selecting an existing item and pressing Return reopens
its popover. Return has other jobs in Sibelius and Finale, so there a
double-click on the item reopens it. Space
and Shift+Space move a chord symbol, fingering or figured bass popover by
beat or note, and Tab and Shift+Tab by bar.

| Popover | Dorico key | Entries to parse first |
| --- | --- | --- |
| Dynamics | Shift+D | `p` to `fff`, `sfz`, `mp<f`, `<`, `>`, `cresc`, `dim` |
| Key signature | Shift+K | `Eb`, `f#` (lower case is minor) |
| Time signature and pick-up | Shift+M | `3/4`, `6/8`, `2+3/8`, `4/4,1` |
| Tempo | Shift+T | `Allegro`, `q=120`, `rit.`, `a tempo` |
| Clef and octave lines | Shift+C | `treble`, `bass`, `alto`, `8va` |
| Bars and barlines | Shift+B | `2`, `-2`, `2q`, `\|`, `\|\|` |
| Ornaments, arpeggios, glissandi | Shift+O | `tr`, `tr m3`, `arp`, `gliss` |
| Playing techniques | Shift+P | `pizz`, `arco` |
| Holds and pauses | Shift+H | `fermata`, `caesura`, `breath` |
| Repeats and tremolos | Shift+R | `//`, `///2` |
| Text (staff, system) | Shift+X, Shift+Alt+X | free text |
| Lyrics | Shift+L | Space ends a word, `-` continues it, `_` elides |
| Chord symbols | Shift+Q | `Cmaj7`, `F#m7b5`, `G/B` |
| Fingering | Shift+F | `3`, `1,3,5` |
| Rehearsal mark | Shift+A | (Return adds the next mark) |
| Note tools (add intervals, transpose) | Shift+I | `3`, `-6`, `t3`, `t-min6` |

Figured bass (Shift+G), cues (Shift+U) and MIDI trigger regions (Shift+0)
wait until Notare has those notations. Lines that Dorico adds from its Lines
panel stay in the Notations tab.

In the Sibelius and Finale profiles, the keys that open a list or a text box
today open the popover instead. Where there was a list, it stays under the
field to pick from.

| Popover | Sibelius | Finale |
| --- | --- | --- |
| Time signature | T | Alt+T |
| Key signature | K | Alt+K |
| Clef | Q | Alt+C |
| Dynamics | Ctrl+E | Ctrl+E |
| Playing techniques | Ctrl+T | Ctrl+T |
| Lyrics | Ctrl+L | Ctrl+L |
| Chord symbols | Ctrl+K | Ctrl+K |
| Rehearsal mark | Ctrl+R | Ctrl+R |
| Tempo and the others | To decide | To decide |

For those still to decide, follow the key Sibelius or Finale uses itself
where it is free; otherwise the popover has no key there. The ribbon button,
the menu and the Command palette open the same popover in every key map.

## 3. Work, in priority order

1. **The profile.** A Dorico profile beside Sibelius and Finale in the key
   map, Preferences and the Note Input tab's profile dropdown, with its own
   duration table and the keys in section 2.
2. **The caret.** Space to advance, Up and Down between staves, Ctrl plus
   arrows to bars and outer staves. A caret across several staves is in the
   [backlog](backlog.md).
3. **Latched input.** Accidentals before the letter (one note), dots and
   articulations latched across notes, rest mode on comma, forced octaves on
   letters, Q chord mode, K pitch before duration.
4. **Popovers, in every profile.** One popover component at the caret, opened
   by each profile's own keys, the ribbon, the menus and the palette, with
   parsers for dynamics, key, time, tempo, clef, bars, tuplets and note tools
   first, then the rest of section 2.
5. **Editing keys.** The Alt, Shift+Alt and Ctrl+Alt arrow grammar, Alt+N
   and Alt+M, R, F, respelling and splitting.
6. **Lock duration** (re-pitch over an existing rhythm, ending at the last
   note on the staff), shared with Sibelius's re-input pitches in Phase 2.6.
7. **Force Duration, in every profile.** A toggle during note input. Off,
   Notare writes a typed value the standard way for the meter (a half note
   on beat 2 of 4/4 becomes two tied quarters). On, the note is written
   exactly as typed (one half note). The file stores what is shown, with no
   flag on the note, so later edits treat it like any other note. The
   toggle is on the Note Input tab and in the palette for every profile;
   the Dorico profile binds it to O.
8. **Force Duration keys in the other profiles (add-on).** Neither
   Sibelius nor Finale has a Force Duration key, so each profile gets one:
   O in the Sibelius profile, where O is free, and Shift+O in the Finale
   profile, because O already hides or shows the note in Finale's Simple
   Entry. Both show the same caret state and Note Input tab toggle as
   Dorico's.
9. **Caret shapes.** Show Insert, chord, lock, Force Duration and grace states on the caret
   itself, as Dorico does, and in the status bar.
10. **Later, with Phase 3 playback:** Space and P to play, Alt+P to move the
   playhead, F7 and F9 to wind, Ctrl+R to record MIDI.

## 4. Deferred: Dorico's modes

Dorico splits its window into five modes, switched with Ctrl+1 to Ctrl+5:
Setup (players, instruments, flows and layouts), Write (notes and
notations), Engrave (hand-tuning positions and spacing on the page), Play
(mixer, sounds and piano roll) and Print (printing and PDF export). Notare
has Edit and Preview only, and its page view arrives in Phase 4, so the
Dorico profile leaves Ctrl+1 to Ctrl+5 unbound for now. They are revisited
once Notare has pages, print and playback to switch between.

## 5. Behaviors to keep

- Every default works without a numeric keypad.
- One modifier grammar: Alt changes the selection, Shift+Alt changes its
  duration, Ctrl makes either change larger.
- Rests between notes and ties across barlines are never typed. Gaps fill
  with rests in voice 1 only, as Notare does today; other voices keep their
  gaps empty, by design.
- Every popover entry is also a ribbon button, and every command can be
  found by name in the Command palette.
- Each profile owns its keys; a change for one profile never moves a key in
  another.
