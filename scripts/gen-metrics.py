# Writes crates/notare-layout/src/metrics.rs from the bundled fonts:
# pip install fonttools && python3 scripts/gen-metrics.py .
import json, sys
from fontTools.ttLib import TTFont
root = sys.argv[1]
G = {
 'G_CLEF':('gClef',0xE050),'G_CLEF_8VA':('gClef8va',0xE053),'G_CLEF_8VB':('gClef8vb',0xE052),'C_CLEF':('cClef',0xE05C),'F_CLEF':('fClef',0xE062),
 'F_CLEF_8VA':('fClef8va',0xE065),'F_CLEF_8VB':('fClef8vb',0xE064),
 'PERCUSSION_CLEF':('unpitchedPercussionClef1',0xE069),
 'TAB_CLEF_6':('6stringTabClef',0xE06D),'TAB_CLEF_4':('4stringTabClef',0xE06E),
 **{f'TIME_SIG_{i}':(f'timeSig{i}',0xE080+i) for i in range(10)},
 'NOTEHEAD_BREVE':('noteheadDoubleWhole',0xE0A0),'NOTEHEAD_WHOLE':('noteheadWhole',0xE0A2),'NOTEHEAD_HALF':('noteheadHalf',0xE0A3),'NOTEHEAD_BLACK':('noteheadBlack',0xE0A4),
 'SLASH_WHOLE':('noteheadSlashWhiteWhole',0xE102),'SLASH_HALF':('noteheadSlashWhiteHalf',0xE103),'SLASH_BLACK':('noteheadSlashHorizontalEnds',0xE101),
 'AUGMENTATION_DOT':('augmentationDot',0xE1E7),
 'FLAG_8TH_UP':('flag8thUp',0xE240),'FLAG_8TH_DOWN':('flag8thDown',0xE241),'FLAG_16TH_UP':('flag16thUp',0xE242),'FLAG_16TH_DOWN':('flag16thDown',0xE243),
 'FLAG_32ND_UP':('flag32ndUp',0xE244),'FLAG_32ND_DOWN':('flag32ndDown',0xE245),
 'FLAG_64TH_UP':('flag64thUp',0xE246),'FLAG_64TH_DOWN':('flag64thDown',0xE247),'FLAG_128TH_UP':('flag128thUp',0xE248),'FLAG_128TH_DOWN':('flag128thDown',0xE249),
 'FLAT':('accidentalFlat',0xE260),'NATURAL':('accidentalNatural',0xE261),'SHARP':('accidentalSharp',0xE262),
 'DOUBLE_SHARP':('accidentalDoubleSharp',0xE263),'DOUBLE_FLAT':('accidentalDoubleFlat',0xE264),
 'PAREN_LEFT':('accidentalParensLeft',0xE26A),'PAREN_RIGHT':('accidentalParensRight',0xE26B),
 'REST_BREVE':('restDoubleWhole',0xE4E2),'REST_WHOLE':('restWhole',0xE4E3),'REST_HALF':('restHalf',0xE4E4),'REST_QUARTER':('restQuarter',0xE4E5),
 'REST_8TH':('rest8th',0xE4E6),'REST_16TH':('rest16th',0xE4E7),'REST_32ND':('rest32nd',0xE4E8),
 'REST_64TH':('rest64th',0xE4E9),'REST_128TH':('rest128th',0xE4EA),
 'ACCENT_ABOVE':('articAccentAbove',0xE4A0),'ACCENT_BELOW':('articAccentBelow',0xE4A1),
 'STACCATO_ABOVE':('articStaccatoAbove',0xE4A2),'STACCATO_BELOW':('articStaccatoBelow',0xE4A3),
 'TENUTO_ABOVE':('articTenutoAbove',0xE4A4),'TENUTO_BELOW':('articTenutoBelow',0xE4A5),
 'STACCATISSIMO_ABOVE':('articStaccatissimoAbove',0xE4A6),'STACCATISSIMO_BELOW':('articStaccatissimoBelow',0xE4A7),
 'MARCATO_ABOVE':('articMarcatoAbove',0xE4AC),'MARCATO_BELOW':('articMarcatoBelow',0xE4AD),
 'FERMATA_ABOVE':('fermataAbove',0xE4C0),'FERMATA_BELOW':('fermataBelow',0xE4C1),
 'BREATH_MARK':('breathMarkComma',0xE4CE),'CAESURA':('caesura',0xE4D1),
 'DYNAMIC_P':('dynamicPiano',0xE520),'DYNAMIC_M':('dynamicMezzo',0xE521),'DYNAMIC_F':('dynamicForte',0xE522),
 'DYNAMIC_R':('dynamicRinforzando',0xE523),'DYNAMIC_S':('dynamicSforzando',0xE524),'DYNAMIC_Z':('dynamicZ',0xE525),
 'DYNAMIC_N':('dynamicNiente',0xE526),
 **{f'TUPLET_{i}':(f'tuplet{i}',0xE880+i) for i in range(10)},'TUPLET_COLON':('tupletColon',0xE88A),
 'OTTAVA':('ottava',0xE510),'OTTAVA_ALTA':('ottavaAlta',0xE511),'OTTAVA_BASSA':('ottavaBassa',0xE512),
 'OTTAVA_BASSA_BA':('ottavaBassaBa',0xE513),'QUINDICESIMA':('quindicesima',0xE514),
 'QUINDICESIMA_ALTA':('quindicesimaAlta',0xE515),'QUINDICESIMA_BASSA':('quindicesimaBassa',0xE516),
 'BRACE':('brace',0xE000),'BRACKET_TOP':('bracketTop',0xE003),'BRACKET_BOTTOM':('bracketBottom',0xE004),
 'MET_NOTE_WHOLE':('metNoteWhole',0xE1D2),'MET_NOTE_HALF_UP':('metNoteHalfUp',0xE1D3),'MET_NOTE_QUARTER_UP':('metNoteQuarterUp',0xE1D5),
 'ORNAMENT_TRILL':('ornamentTrill',0xE566),'WIGGLE_TRILL':('wiggleTrill',0xE59D),'PEDAL_PED':('keyboardPedalPed',0xE650),
 'MET_NOTE_8TH_UP':('metNote8thUp',0xE1D7),'MET_AUGMENTATION_DOT':('metAugmentationDot',0xECB7),
 'STRESS_ABOVE':('articStressAbove',0xE4B6),'STRESS_BELOW':('articStressBelow',0xE4B7),
 'UNSTRESS_ABOVE':('articUnstressAbove',0xE4B8),'UNSTRESS_BELOW':('articUnstressBelow',0xE4B9),
 'SCOOP':('brassScoop',0xE5D0),'PLOP':('brassPlop',0xE5E0),'FALL':('brassFallLipShort',0xE5D7),'DOIT':('brassDoitShort',0xE5D4),
 'MUTE_CLOSED':('brassMuteClosed',0xE5E5),'MUTE_OPEN':('brassMuteOpen',0xE5E7),
 'DOWN_BOW':('stringsDownBow',0xE610),'UP_BOW':('stringsUpBow',0xE612),'HARMONIC':('stringsHarmonic',0xE614),
 'SNAP_PIZZICATO':('pluckedSnapPizzicatoAbove',0xE631),
 'TIME_SIG_COMMON':('timeSigCommon',0xE08A),'TIME_SIG_CUT':('timeSigCutCommon',0xE08B),'TIME_SIG_PLUS':('timeSigPlusSmall',0xE08D),
 'CROSS_BREVE':('noteheadXDoubleWhole',0xE0A6),'CROSS_WHOLE':('noteheadXWhole',0xE0A7),'CROSS_HALF':('noteheadXHalf',0xE0A8),'CROSS_BLACK':('noteheadXBlack',0xE0A9),
 'CIRCLE_CROSS_BREVE':('noteheadCircleXDoubleWhole',0xE0B0),'CIRCLE_CROSS_WHOLE':('noteheadCircleXWhole',0xE0B1),'CIRCLE_CROSS_HALF':('noteheadCircleXHalf',0xE0B2),'CIRCLE_CROSS_BLACK':('noteheadCircleX',0xE0B3),
 'DIAMOND_BREVE':('noteheadDiamondDoubleWhole',0xE0D7),'DIAMOND_WHOLE':('noteheadDiamondWhole',0xE0D8),'DIAMOND_HALF':('noteheadDiamondHalf',0xE0D9),'DIAMOND_BLACK':('noteheadDiamondBlack',0xE0DB),
 'TRIANGLE_UP_BREVE':('noteheadTriangleUpDoubleWhole',0xE0BA),'TRIANGLE_UP_WHOLE':('noteheadTriangleUpWhole',0xE0BB),'TRIANGLE_UP_HALF':('noteheadTriangleUpHalf',0xE0BC),'TRIANGLE_UP_BLACK':('noteheadTriangleUpBlack',0xE0BE),
 'TRIANGLE_DOWN_BREVE':('noteheadTriangleDownDoubleWhole',0xE0C3),'TRIANGLE_DOWN_WHOLE':('noteheadTriangleDownWhole',0xE0C4),'TRIANGLE_DOWN_HALF':('noteheadTriangleDownHalf',0xE0C5),'TRIANGLE_DOWN_BLACK':('noteheadTriangleDownBlack',0xE0C7),
 'SQUARE_WHITE':('noteheadSquareWhite',0xE0B8),'SQUARE_BLACK':('noteheadSquareBlack',0xE0B9),
 'HEAD_PAREN_LEFT':('noteheadParenthesisLeft',0xE0F5),'HEAD_PAREN_RIGHT':('noteheadParenthesisRight',0xE0F6),
 **{f'TREMOLO_{i}':(f'tremolo{i}',0xE21F+i) for i in range(1,6)},'BUZZ_ROLL':('buzzRoll',0xE22A),
 **{f'FINGERING_{i}':(f'fingering{i}',0xED10+i) for i in range(6)},
}
m = json.load(open(f'{root}/fonts/bravura/bravura_metadata.json'))
adv = m['glyphAdvanceWidths']; bb = m['glyphBBoxes']
out = ['//! Font metrics the layout needs, generated from the bundled fonts by',
'//! `scripts/gen-metrics.py`. Do not edit by hand.',
'//!',
'//! Bravura values are in staff spaces at the normal size; Inter advances are',
'//! in em units (multiply by the font size).',
'',
'#![allow(missing_docs)]',
'',
'/// A SMuFL glyph: code point, advance width and bounding box (staff spaces, y up).',
'#[derive(Debug, Clone, Copy, PartialEq)]',
'pub struct GlyphMetrics {',
'    pub codepoint: u32,',
'    pub advance: f32,',
'    /// South-west corner: (x, y), y up from the baseline.',
'    pub sw: (f32, f32),',
'    /// North-east corner.',
'    pub ne: (f32, f32),',
'}',
'']
for const,(name,cp) in G.items():
    a = adv.get(name, 0.0); b = bb[name]
    out.append(f'pub const {const}: GlyphMetrics = GlyphMetrics {{ codepoint: 0x{cp:04X}, advance: {float(a)!r}, sw: ({float(b["bBoxSW"][0])!r}, {float(b["bBoxSW"][1])!r}), ne: ({float(b["bBoxNE"][0])!r}, {float(b["bBoxNE"][1])!r}) }};'.replace('advance: 0.0,','advance: 0.0,'))
def inter(path):
    f = TTFont(path); upm = f['head'].unitsPerEm; cmap = f.getBestCmap(); hm = f['hmtx']
    chars = [chr(c) for c in range(32,127)] + list('‘’“”–—…éèêëáàâäíóöúüñçÉ♭♯°')
    rows = []
    for ch in chars:
        g = cmap.get(ord(ch))
        if g: rows.append((ord(ch), round(hm[g][0]/upm, 4)))
    return rows
for label, file in [('REGULAR','Inter-Regular.ttf'),('BOLD','Inter-Bold.ttf')]:
    rows = inter(f'{root}/fonts/inter/{file}')
    out.append('')
    out.append(f'/// Inter {label.lower()} advance widths in em, sorted by code point.')
    out.append(f'pub static INTER_{label}: &[(u32, f32)] = &[')
    for cp,w in rows: out.append(f'    (0x{cp:04X}, {w!r}),')
    out.append('];')
open(f'{root}/crates/notare-layout/src/metrics.rs','w').write('\n'.join(out)+'\n')
