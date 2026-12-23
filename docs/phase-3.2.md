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
| 2 | Instrument changes: drawing, the text written for them, Change Instrument in all three key maps | |
| 3 | Cue notes: drawing, their label on the canvas, adding them in all three key maps | |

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

## Not in this step

Sound (step 3.5), and cues, instrument changes and long rests in MusicXML (steps
3.3 and 3.4). Suggested cues and a number that counts down over a long rest are
ideas for later.
