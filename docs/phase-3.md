# Phase 3: Interchange and playback

Phase 3 is taken one step at a time. Each step has its own short plan, reviewed
before any code, its own pull requests, and a gate. The next step starts only
when the one before it is merged and its gate is met. The file format already
holds the notation these steps add.

| Step | Focus | Work | Gate |
| --- | --- | --- | --- |
| [3.1](phase-3.1.md) | Tab and percussion | Tab staves drawn from the notation staff's notes, with string and fret entry; Chord Diagrams; percussion staves whose noteheads and positions come from the drum map, with entry | A guitar part with tab and Chord Diagrams and a drum part are entered in Notare alone, and look the same in the editor and both viewers |
| [3.2](phase-3.2.md) | Parts | Cue notes; a player changing instruments; multi-bar rests in instrument parts | A part with a cue, an instrument change and long rests reads correctly in the editor's Preview and both viewers |
| 3.3 | MusicXML import | Partwise and timewise files, plain or compressed; sections from Rehearsal Marks and double barlines; repeats, endings and jumps unrolled; a report of anything not mapped. Paste as a linked repeat, since import creates them too | Real Sibelius, Finale and Dorico exports import with no lost notes |
| 3.4 | MusicXML export | One linear score in arrangement order; copying music to other apps | An exported score opens in Sibelius and Dorico and imports into Notare again with no lost notes |
| 3.5 | Playback | Sound in the editor with swing, tempo changes and dynamics; the playback line; the Mixer; each key map's playback keys | A lead sheet and the choir score play from start to end in arrangement order, started and stopped with each key map's own keys |
| 3.6 | MIDI | MIDI file export from the playback events; step-time input from a MIDI keyboard in every key map | An exported MIDI file plays back the same as the editor, and a melody with chords is entered from a MIDI keyboard |

## Why this order

- **Notation before import.** Imported scores contain tab, drums and cue notes.
  When Notare already draws them, a wrong import can be seen.
- **Import before export.** Import brings existing libraries over, and exports
  can then be checked by importing them again.
- **Playback before MIDI.** MIDI file export reuses the events playback makes,
  and step-time input should sound the notes it enters.

What MusicXML and MIDI must do is in the
[spec](spec.md#musicxml-and-midi). Real-time MIDI input, sound in the viewers,
the page view and printing stay in Phase 4.
