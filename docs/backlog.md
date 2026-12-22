# Backlog

Ideas held for later. Nothing here is planned for a phase yet; each item is
evaluated before it moves into one.

| Item | From | Why it waits | What it needs |
| --- | --- | --- | --- |
| Sibelius Keypad layout F9: beam groups, single-note and two-note tremolos, buzz rolls | [Phase 2.6](phase-2.6.md) | The model already holds beam overrides, but not tremolos or buzz rolls | Tremolos and buzz rolls in the model and layout; keys for the beam overrides that already exist |
| Sibelius Keypad layout F11: jazz articulations (plop, scoop, fall, doit), arpeggio lines, repeat bars | [Phase 2.6](phase-2.6.md) | None of these are in the model yet | Jazz articulations, arpeggio lines and repeat bars in the model, layout and viewers |
| Sibelius Keypad layout F12: quarter tones and other unusual accidentals | [Phase 2.6](phase-2.6.md) | Quarter tones and other microtonal accidentals aren't in the model yet | Microtonal accidentals in the model, layout, playback and MusicXML |
| Sibelius hide or show (Ctrl+Shift+H) | [Phase 2.6](phase-2.6.md) | File format v1 is frozen and has no hidden flag | File format v2 with a hidden flag on events, text and lines; layout, viewers and MusicXML that skip hidden objects; the Sibelius key and a command |
| Sibelius irregular bar (Alt+B): a short bar in the middle or at the end of a section, with no time signature shown | Phase 2.6 testing | File format v1 can hold a short bar only as the pick-up, as a short last bar, or next to a visible time signature change | File format v2 with irregular bars (with hide/show, in the same change); Alt+B asks for the bar's length and inserts it after the selected bar |

Until these layouts exist, F9, F11 and F12 are unbound in the Sibelius
profile and keypad `+` cycles only through F7, F8 and F10.
Ctrl+Shift+H and Alt+B are unbound in the Sibelius profile until hide and
show, and irregular bars, exist.
