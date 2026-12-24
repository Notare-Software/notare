/** Font families the painter uses by default. */
export const MUSIC_FONT = 'Bravura';
export const TEXT_FONT = 'Inter';

let loaded: Promise<void> | undefined;

/**
 * Registers the bundled Bravura and Inter fonts with the document and waits for
 * them, so the first paint uses them. Safe to call more than once. Pass `base`,
 * the address of a folder, when you serve the font files from somewhere else.
 */
export function loadFonts(base?: URL): Promise<void> {
  loaded ??= (async () => {
    if (typeof document === 'undefined' || typeof FontFace === 'undefined') return;
    // Each address is written out in full, so that bundlers find the files.
    const bravura = base ? new URL('Bravura.woff2', base) : new URL('./fonts/Bravura.woff2', import.meta.url);
    const regular = base ? new URL('Inter-Regular.woff2', base) : new URL('./fonts/Inter-Regular.woff2', import.meta.url);
    const bold = base ? new URL('Inter-Bold.woff2', base) : new URL('./fonts/Inter-Bold.woff2', import.meta.url);
    const faces = [
      new FontFace(MUSIC_FONT, `url(${bravura})`),
      new FontFace(TEXT_FONT, `url(${regular})`, { weight: '400' }),
      new FontFace(TEXT_FONT, `url(${bold})`, { weight: '700' }),
    ];
    await Promise.all(faces.map(async (face) => document.fonts.add(await face.load())));
  })();
  return loaded;
}
