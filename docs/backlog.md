# Backlog

Ideas held for later. Nothing here is planned for a phase yet; each item is
evaluated before it moves into one. **For** names the program whose users expect
the feature: a Dorico, Finale or Sibelius item belongs to that key map, and All
means everyone.

| For | Item | From | Why it waits | What it needs |
| --- | --- | --- | --- | --- |
| Sibelius | Keypad layout F9: beam groups, single-note and two-note tremolos, buzz rolls | [Phase 2.6](phase-2.6.md) | The model already holds beam overrides, but not tremolos or buzz rolls | Tremolos and buzz rolls in the model and layout; keys for the beam overrides that already exist |
| Sibelius | Keypad layout F11: jazz articulations (plop, scoop, fall, doit), arpeggio lines, repeat bars | [Phase 2.6](phase-2.6.md) | None of these are in the model yet | Jazz articulations, arpeggio lines and repeat bars in the model, layout and viewers |
| Sibelius | Keypad layout F12: quarter tones and other unusual accidentals | [Phase 2.6](phase-2.6.md) | Quarter tones and other microtonal accidentals aren't in the model yet | Microtonal accidentals in the model, layout, playback and MusicXML |
| Sibelius | Hide or show (Ctrl+Shift+H) | [Phase 2.6](phase-2.6.md) | File format v1 is frozen and has no hidden flag | File format v2 with a hidden flag on events, text and lines; layout, viewers and MusicXML that skip hidden objects; the Sibelius key and a command |
| Sibelius | Irregular bar (Alt+B): a short bar in the middle or at the end of a section, with no time signature shown | Phase 2.6 testing | File format v1 can hold a short bar only as the pick-up, as a short last bar, or next to a visible time signature change | File format v2 with irregular bars (with hide/show, in the same change); Alt+B asks for the bar's length and inserts it after the selected bar |
| Finale | Hide or show a note (H) | [Phase 2.7](phase-2.7.md) | File format v1 is frozen and has no hidden flag | The same file format v2 hidden flag as the Sibelius item; the Finale key |
| Finale | Flip a tie (Ctrl+F) and return it to automatic (Ctrl+Shift+F) | [Phase 2.7](phase-2.7.md) | File format v1 has no tie direction | File format v2 with a direction on ties; layout and viewers that follow it; the Finale keys |
| Finale | Flatten a beam (Alt+/) | [Phase 2.7](phase-2.7.md) | File format v1 has no beam slope | File format v2 with a flat beam setting; layout and viewers that follow it; the Finale key |
| Finale | Programmable transpositions (6 to 9 on a selection) | [Phase 2.7](phase-2.7.md) | Not needed to enter music; the arrows and the Inspector already transpose | Four stored transpositions in Preferences, Finale's defaults for them, and the Finale keys |
| Finale | Paste several times (Ctrl+Alt+V) | [Phase 2.7](phase-2.7.md) | Not needed to enter music; Ctrl+V can be repeated | A prompt for the number of copies; the Finale key |
| Finale | Paste through a filter (Ctrl+Shift+V) | [Phase 2.7](phase-2.7.md) | The clipboard pastes everything it holds | A dialog that picks what to paste (notes, articulations, lyrics, lines, text); the Finale key |
| Dorico | Caret across several staves (Shift+Up and Shift+Down during note input): notes typed once go onto every staff it covers. This is a known gap for Dorico users | [Phase 2.8](phase-2.8.md) plan | Mostly duplicates entry: the line can be typed once and pasted onto the other staves, and a popover can write a marking to every selected staff | Note input that writes to several staves as one undo step, with ties, tuplets and transposing instruments kept in step; the Dorico keys |
| Dorico | Fingerings and their popover (Shift+F) | [Phase 2.8](phase-2.8.md) | File format v1 is frozen and has no fingerings | File format v2 with fingerings on notes; layout, viewers and MusicXML; the popover's parser (`3`, `1,3,5`) and key |
| Dorico | Tremolos and bar repeats, and their popover (Shift+R) | [Phase 2.8](phase-2.8.md) | File format v1 has no tremolos or bar repeats | The same model and layout work as the Sibelius Keypad items above; the popover's parser (`//`, `///2`, `%`) and key |
| Dorico | Arpeggios in the ornaments popover (`arp`) | [Phase 2.8](phase-2.8.md) | File format v1 has no arpeggio lines | File format v2 with arpeggios (with the Sibelius Keypad item above); layout and viewers; the popover entries |
| Dorico | Mordents, turns and trill intervals in the ornaments popover (`mor`, `turn`, `tr m3`) | [Phase 2.8](phase-2.8.md) | File format v1 has plain trills only | File format v2 with ornaments and a trill interval; layout, viewers and playback; the popover entries |
| Dorico | Stressed and unstressed marks (`{` and `@`, or `"` on macOS) | [Phase 2.8](phase-2.8.md) | File format v1 has neither articulation | File format v2 with both; layout and viewers; the Dorico keys |
| Dorico | Meters written in groups (`2+3/8`) and an open key signature (`open`) | [Phase 2.8](phase-2.8.md) | File format v1 stores a meter as two numbers and a key as sharps or flats | File format v2 with beat groups and an open key; layout and beaming that follow the groups; the popover entries |
| Dorico | Bars of a typed length in the bars popover (`2q`) | [Phase 2.8](phase-2.8.md) | A short bar in the middle of a section needs file format v2 | The irregular bars of the Sibelius item above; the popover entry |
| All | Mark one note of a chord: click a single notehead, see it highlighted, and give it its own markings | Phase 2.8 testing | It needs a decision first on which markings belong to one note (accidentals, ties, fingerings, notehead shape) and which to the whole chord (articulations, dynamics, stems) | Notehead hit testing and a highlight for the chosen note. The keyboard part exists but shows nothing on the score: Alt+Up and Alt+Down (Up and Down in Dorico) choose one note of a chord, and pitch changes and accidentals then change only that note |
| All | Sections without a name | Phase 2.8 testing | To be discussed first: what the Arrangement panel, the section header, Find and the score show for a section with no name, and how MusicXML names it | The file format already allows an empty name, but the editor refuses one, so Rename and Add section would need to allow one, with a stand-in such as “Section 2” wherever a name is needed to find it |
| All | First time startup wizard: when the app first opens, it asks for the user's preferences, such as the key map, Force Duration and the theme | [Phase 2.8](phase-2.8.md) | Every setting is in Preferences already, with defaults that work | A short set of pages before the Start page, which can be skipped and opened again from Preferences; what it asks and in which order |
| All (low priority) | CPU rendering: shadows of the Keypad, menus and dialogs build up into dark smudges as the window redraws | Phase 2.7 testing | Cosmetic, and only on machines that draw without a GPU or with Force CPU rendering; the music and every control still work | The bug is in the UI toolkit: iced_tiny_skia 0.14.1 (`Engine::draw_quad`) draws a whole shadow without clipping it to the part being redrawn. Either a fix in iced, or a thin border instead of a shadow when Notare draws with the CPU |

Until the Keypad layouts exist, F9, F11 and F12 are unbound in the Sibelius
profile and keypad `+` cycles only through F7, F8 and F10.
Ctrl+Shift+H and Alt+B are unbound in the Sibelius profile until hide and
show, and irregular bars, exist.
The keys of the Finale items are unbound in both Finale key sets until those
features exist.
In the Dorico profile, Shift+Up and Shift+Down do nothing during note input
until the caret can cover several staves, Shift+F and Shift+R say that
fingerings and tremolos are not supported yet, and `{`, `@` and `"` do
nothing until stressed and unstressed marks exist.
