# Phase 2.7: Finale experience (done)

From the roadmap: close the gaps a Finale user hits first. Notare's Finale
Simple Entry key map already covered the core typing loop. This phase fixes the
keys that did nothing or the wrong thing for a Finale user, splits the key map
into Finale's two sets, and adds the single-key edits Finale users make after
every note. Every key is in the [Finale cheat sheet](finale-keys.md).

**Gate:** a Finale user enters the Phase 2 lead sheet and choir score using
only Finale's default Simple Entry keys, once with the full-keyboard set and
once with the Laptop Set, and no key does something other than what Finale
does, apart from the exceptions listed in section 6. All notes and rhythms
are entered with Finale keys; lyrics and Chord Symbols use Notare's own Ctrl+L
and Ctrl+K, because Finale enters them with tools, not Simple Entry keys.

## Decisions

Settled before building:

1. **File format v1 stays.** Anything that needs file format v2 waits in the
   [backlog](backlog.md) and its keys do nothing: H (hide or show), Ctrl+F and
   Ctrl+Shift+F (flip a tie, and back) and Alt+/ (flatten a beam). 128th and
   double whole notes fit in v1. (Before Phase 3 the format grew, and Ctrl+F
   and Ctrl+Shift+F were added; the other two were decided against.)
2. **Full keyboard is the default set.** Choosing Finale says that the Laptop
   Set exists; Notare never switches by itself.
3. **Alt+E respells** in the Finale profile. Make alternate endings has no key
   there; it is in the right-click menu, the Sections menu and the ribbon.
4. **F6 adds a sixth** in the Laptop Set. Moving focus with F6 isn't built
   yet; it needs another key in that set.
5. **The gate** allows Notare's Ctrl+L and Ctrl+K, and the differences in
   section 6.
6. **Selection keys.** Shift plus arrows extend the selection. 4 and 5
   (respace) are dropped, because Notare always spaces the music. Programmable
   transpositions, paste several times and filtered paste are in the backlog,
   marked Finale.

The study behind this list compares Notare with the Simple Entry and Speedy
Entry tables in MakeMusic's Finale v27 reference, *Keyboard shortcuts and
special mouse clicks* (Windows and Mac editions). Windows keys are shown; on
macOS, Ctrl is Cmd and Alt is Option. MakeMusic ended Finale development in
August 2024, so its users are choosing a new editor now; a faithful Finale
key map is how Notare earns them.

## 1. App-wide keys and the Finale profile

The Finale profile's keys win. Only the short app-wide list in the
[spec](spec.md#note-input) works the same in every profile: Ctrl+N, O, S,
Shift+S and Q; Ctrl+Z and Ctrl+Y; Ctrl+X, C, V and A; Ctrl+= and Ctrl+- (and
Ctrl+scroll) to zoom; Esc; Ctrl+F1 for the ribbon; and F6 to move focus
(planned; see decision 4).
Finale uses those keys the same way, or does not use them. Every other key,
including Space, the panel keys, the Command palette key, Find, Fit, Edit or
Preview and Ctrl+Shift+Z, is bound by this profile, and a key press reaches
the app-wide list only when the profile leaves the key unbound.

Three keys that Notare planned as app-wide mean something else in Finale, so
this profile follows Finale:

| Key | Was planned app-wide as | Finale | In the Finale profile |
| --- | --- | --- | --- |
| Space | Hold and drag to pan | Hold Space and click a staff to play from that bar | Space+click plays from the clicked bar once playback exists (Phase 3); pan with middle-drag |
| Ctrl+F | Find bar | Flip a tie (SmartFind in the Selection tool) | Ctrl+F flips a tie, since the markings added before Phase 3; the Find bar has no key in this profile and opens from the Edit menu |
| Ctrl+Shift+Z | Redo | Undo history list | Redo stays on Ctrl+Y; Ctrl+Shift+Z opens the undo history |

Finale binds none of the other Notare keys in question (F9 and F10 without
modifiers, Ctrl+Shift+K, Ctrl+Shift+P), so the Finale profile keeps Notare's
own: F9 and F10 for the panels, Ctrl+Shift+K for the Command palette and
Ctrl+Shift+P for Edit or Preview.

## 2. Bugs fixed in the Finale key map

| Key | Notare before | Finale | Change |
| --- | --- | --- | --- |
| Numpad 1 to 8 | Nothing: keypad keys reach only the Sibelius map | Choose the duration, 64th to double whole (5 is a quarter) | Numpad digits choose the duration in the Finale map |
| Alt+1 to Alt+4 | Switch voice, because the shared voice keys are checked first | Change the last note to a 64th, 32nd, 16th or 8th | Alt+1 to 8 change the duration in the Finale map; voices move to Shift+Alt+1 to 4, Finale's layer keys |
| Shift+T | Ties to the next note (Shift ignored) | Tie to the previous note | Tie backwards |
| Shift+2 to 9 | Choose a duration while the caret is active | Add an interval below | Intervals below, in the full-keyboard set |
| `.` | Dots the next note | Dots the note just typed | Dots the note just typed, or the next note when none has been typed |
| 9 | Starts a triplet at the caret, before its first note | Makes the note just typed the first of a triplet | As in Finale |

The last two came from Finale's own manual while building: [Tuplets in Simple
Entry](http://usermanuals.finalemusic.com/Finale2012Mac/Content/Finale/Tuplets_Simple_Entry.htm)
and [Simple Entry](https://usermanuals.finalemusic.com/Finale2012Win/Content/Finale/Simple_Entry2.htm).

## 3. Two key sets, as in Finale

Finale ships two Simple Entry maps, and Notare's Finale map was a blend of
them. It is now two, **Finale** (Full keyboard, the default) and **Finale
Laptop**, chosen in **Note Input › Keyboard** and Preferences. The Keypad panel
shows which one is active.

| Action | Full keyboard | Laptop Set |
| --- | --- | --- |
| Choose duration (128th to double whole) | Numpad 1 to 8 (Ctrl+Alt+Shift+0 for 128th) | 0 to 8 |
| Change the last note's duration | Alt+1 to 8 | Alt+0 to 8 |
| Add interval above (unison to octave) | 1 to 8 | F2 to F8 |
| Add a ninth above | Ctrl+Shift+9 | Ctrl+Shift+F9 |
| Add interval below (second to ninth) | Shift+2 to 9 | Shift+F2 to F9 |
| Half step up or down | Numpad + and − | = and − |
| Sharp, flat | = and − | Alt+= and Alt+− |
| Rest | Numpad 0, 0, Tab, Shift+Enter, Alt+Enter | Tab, Shift+Enter, Alt+Enter |
| Articulation | Alt+A or Numpad * | ` (backtick) |
| Tuplet | 9 or Numpad 9 | 9 |

## 4. Keys added, in priority order

1. **\\ or Alt+E** respells the selected or last note enharmonically.
2. **Shift+= and Shift+−** add a double sharp and double flat; **=** and
   **−** set a sharp and flat (Full keyboard), rather than raise or lower a
   half step.
3. **L** flips the stem and **Shift+L** returns it to automatic.
4. **/** breaks or joins the beam to the previous note; **Shift+/** restores
   default beaming. Alt+/ (flatten the beam) is in the backlog.
5. **Alt+A, then a letter** adds an articulation to the last note: S
   staccato, A accent, T tenuto, as Finale's default metatools. Pressing
   Ctrl+Alt+Shift+A makes the choice sticky for the notes that follow;
   pressing it again with the same letter ends that.
6. **Alt+C, Alt+K, Alt+T** add a clef, key signature or time signature at the
   caret and return to it.
7. **Alt+9** asks for a tuplet's ratio, such as 5:4; 9 makes a triplet.
8. **Double whole and 128th durations** (8 and Ctrl+Alt+Shift+0). Both
   can be entered in every profile, and Phase 2.8's Dorico map uses them too.
   64ths, 128ths and double whole notes now have their own flags, rests and
   noteheads; before, 64ths were drawn as 32nds.
9. **Ctrl+Left and Right** move by a bar; **Ctrl+Up and Down** move between
   notes of a chord, then to the staff above or below.
10. **H** (hide or show) is in the backlog and does nothing yet.
11. **Alt+G** makes the last note a grace note (Ctrl+G stays as well). Ctrl+F
    and Ctrl+Shift+F flip a tie, and back; they were added before Phase 3.
12. **Shift plus arrows** extend the selection while no caret is active.
    Finale's other Selection tool keys are dropped or in the backlog (decision
    6).

## 5. Speedy Entry, folded into the Finale map

Speedy Entry is a second Finale method in which pitch comes first and the
duration key commits the note. Its keys clash with Simple Entry (= is a tie
in Speedy and a sharp in Simple; 9 respells in Speedy and makes a tuplet in
Simple; the number row commits durations in Speedy and adds intervals in
Simple), so Notare does not ship it as a separate key map. Its two useful
ideas come in instead:

- **Duration commits (this phase).** An option in the Finale map, off by
  default: with the caret active, a duration key enters a note at the
  caret's height, so Up, Down and a number enter music with no letters. Enter
  still adds a note at the caret.
- **MIDI step-time (Phase 3).** Hold one or more keys on a MIDI keyboard and
  press a duration to enter that note or chord; press a duration with no keys
  held for a rest. This is how most Speedy users work, and it comes with MIDI
  input in Phase 3, in every key map.

## 6. Keys that stay as they are

These differ from Finale on purpose, and the Finale cheat sheet says so.

- **Backspace** deletes, as Delete does. In Finale it clears the caret and
  Shift+Backspace deletes; new users expect Backspace to delete.
- **Ctrl+E** opens Expression text. In Finale it toggles Page and Scroll
  view, which Notare does from the View tab.
- **Esc** stops note input, then clears the selection. In Finale it returns
  to the Selection tool, which is the same effect.
- **Ctrl+L, Ctrl+K, Ctrl+T and Ctrl+R** open lyrics, Chord Symbols, Technique
  text and Rehearsal Marks in every key map.
- **No tool palette.** Finale's power is in its keys, not its tools; every
  marking stays editable by selecting it.

## 7. Behaviors to keep

- Letters land at the octave nearest the last note.
- Every edit to the note just entered is one key, with no reselecting.
- Durations latch across notes; accidentals apply to one note.
- Keys that Phase 2.6 changes for Sibelius stay as Finale has them in the
  Finale map (Ctrl+G grace notes, for example). Each profile owns its keys;
  a change for one profile never moves a key in another.
- A printable [cheat sheet](finale-keys.md) for both key sets is generated and
  checked against the key handler, the menus and the tooltips.

## How the gate was met

`apps/desktop/src/gate.rs` enters both Phase 2 scores twice, once with each key
set, through the editor's own key handler. Each score is saved, opened again,
validated and painted.

- **Lead sheet** (`a_lead_sheet_with_finale_full_keyboard_keys` and
  `..._laptop_keys`). The melody, with a grace note made with Alt+G and an
  accidental set after its note, then lyrics, Chord Symbols and the rest of the
  arrangement. The Sibelius run of the same test is unchanged.
- **Choir** (`a_four_part_choir_score_with_finale_full_keyboard_keys` and
  `..._laptop_keys`). Four parts, a second layer with Shift+Alt+2, an accent
  with Alt+A or `` ` ``, and a key change with Alt+K.
- **Window keys** (`finale_window_keys`). Alt+E respells, Alt+9 asks for a
  ratio, Ctrl+Shift+Z opens the undo history, Ctrl+F does nothing, and a
  duration enters a note when that option is on.
- **Every other key** (`cheat_sheet.rs`). A test presses every key with every
  mix of Ctrl, Shift and Alt in both sets, and fails if one does something that
  the cheat sheet doesn't list, or lists a key that does nothing.

Phase 2.7 also changed the engine for every key map: changing a note's duration
keeps its articulations, stem, beam, ties, grace notes, lyrics and lines.

## Known limits

- H, Ctrl+F, Ctrl+Shift+F, Alt+/, 6 to 9 on a selection, Ctrl+Alt+V and
  Ctrl+Shift+V do nothing yet. They are in the [backlog](backlog.md), marked
  Finale.
- Articulation letters are Finale's defaults for staccato, accent and tenuto.
  The others are on the Notations tab.
- MIDI step-time entry arrives with MIDI input in Phase 3.
