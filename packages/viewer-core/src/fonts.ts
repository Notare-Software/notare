/** Font families the painter uses by default. */
export const MUSIC_FONT = 'Bravura';
export const TEXT_FONT = 'Inter';

let loaded: Promise<void> | undefined;

/**
 * Registers the bundled Bravura and Inter fonts with the document and waits for
 * them, so the first paint uses them. Safe to call more than once.
 */
export function loadFonts(base: URL = new URL('./fonts/', import.meta.url)): Promise<void> {
  loaded ??= (async () => {
    if (typeof document === 'undefined' || typeof FontFace === 'undefined') return;
    const faces = [
      new FontFace(MUSIC_FONT, `url(${new URL('Bravura.woff2', base)})`),
      new FontFace(TEXT_FONT, `url(${new URL('Inter-Regular.woff2', base)})`, { weight: '400' }),
      new FontFace(TEXT_FONT, `url(${new URL('Inter-Bold.woff2', base)})`, { weight: '700' }),
    ];
    await Promise.all(faces.map(async (face) => document.fonts.add(await face.load())));
  })();
  return loaded;
}
