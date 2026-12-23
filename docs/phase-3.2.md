# Phase 3.2: Parts

The second step of [Phase 3](phase-3.md): long rests, instrument changes and cue
notes, so that the part of one instrument reads correctly on its own. The file
format already holds all of it, so no field is added.

**Gate:** a part with a cue, an instrument change and long rests is entered in
Notare alone, and reads correctly in the editor's Preview and both viewers.

## Pull requests

| # | What it adds | State |
| --- | --- | --- |
| 1 | Multi-bar rests: drawing, scrolling, and the setting in Preview and both viewers | Done |
| 2 | Instrument changes: drawing, the text written for them, Change Instrument in all three key maps | Done |
| 3 | Cue notes: drawing, their label on the canvas, adding them in all three key maps | Done |

## Decisions

1. Multi-bar rests appear only when one instrument is shown, in Preview and the
   viewers. The full score, saved views and the canvas keep every bar.
2. A long rest is split at section names, Rehearsal Marks, double barlines,
   system text, and changes of key, time or tempo.
3. The reader can turn multi-bar rests off. They are on by default.
4. An instrument change lasts until the section ends, or to the end of the
   passage selected for it. Each section starts on the main instrument unless a
   change is at its start, so reordering sections never changes who plays what.
5. Notare writes the text: "To Piccolo" after the last note before the change,
   and "Piccolo" where it starts. The full score shows only "Piccolo".
6. On the canvas a cue is a label over the resting bars, such as "Cue: Guitar",
   which can be selected, resized and deleted. Its notes appear when the part
   is read alone.
7. A cue is shown at the pitch that sounds, transposed for its reader. When it
   would need more than three ledger lines it gets its own clef, and the
   reader's clef returns after it.
8. Rests, ties, slurs, tuplets, articulations and lyrics come along with the
   cued notes. Dynamics stay out.

## Multi-bar rests

- **Worked out, not stored.** They are found each time a part is drawn, so a
  note typed in the middle splits one at once.
- **What they look like** and what splits them is in the
  [layout rules](layout-rules.md#multi-bar-rests).
- **Playback** crosses a rest in its real time, and a jump to a bar inside it
  lands at the right place.
- **Turning them off.** Multi-bar rests is in the View tab, in the Preview panel
  and in the Command palette. In the Sibelius key map it is Ctrl+Shift+M. The
  viewers have an [input](viewers.md#inputs) for it.

## Instrument changes

- **Change Instrument** is in the Home tab, the Notations menu and the Command
  palette. In the Sibelius key map it is Ctrl+Shift+Alt+I; Finale and Dorico have
  no key for it. It works from the note, bar or caret on, or for the passage
  selected, and lists the player's own instrument first, to go back to it, then
  those of its family.
- **What follows it.** The notes keep the pitch that sounds. The written notes,
  the key signature, the clef, typed letters and the name beside the staff follow
  the instrument in use.
- **What is written**, and when, is in the
  [layout rules](layout-rules.md#instrument-changes).
- **Editing it.** Click the name to select it: Return or a double-click picks
  another instrument, and Delete removes it. Deleting bars keeps the change back
  after them, and an alternate ending starts on the instrument in use.
- **Limits.** The new instrument needs as many staves as the player's own, and
  tab and drum staves can't change.
- **More instruments to add or change to:** Piccolo, Alto Flute, Oboe, English
  Horn, Clarinet in A, Bass Clarinet, Soprano, Tenor and Baritone Saxophone, and
  Flugelhorn.

## Cue notes

- **A cue is a link, not a copy.** It names a stretch of another staff, so it
  follows every edit made there. It is never played.
- **Adding one**, with the keys of the program you know:
  - Sibelius: copy the music to hear, select the resting bars, and press
    Ctrl+Shift+Alt+V (Paste as cue). One bar selected gets all that was copied.
  - Finale: select the music to hear, choose Add cue notes, and tick the players
    who get it.
  - Dorico: select the resting bars, press Shift+U and type the instrument, such
    as `Clarinet`. The instruments of the score are listed under the field.
- **Every way works in every key map**, from the Text tab, the menus and the
  Command palette.
- **On the canvas** a label such as "Cue: Clarinet" stands over the resting bars.
  Click it to select it. Drag either end to make it longer or shorter, or press
  Shift+Left and Shift+Right for a beat and Ctrl+Shift+Left and Ctrl+Shift+Right
  for a bar. Return or a double-click names another instrument, and Delete removes
  the cue.
- **Where its notes show.** Only while the player rests. When the player comes in
  sooner, the cue stops there.
- **Cues that meet** and come from the same staff become one.
- **How they are drawn** is in the [layout rules](layout-rules.md#cue-notes).

## Not in this step

Sound (step 3.5), and cues, instrument changes and long rests in MusicXML (steps
3.3 and 3.4). Suggested cues and a number that counts down over a long rest are
ideas for later.
