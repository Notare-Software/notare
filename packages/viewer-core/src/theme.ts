import { tokens } from './tokens.js';

/** Viewer themes from the product spec. `system` follows the platform's light or dark setting. */
export type Theme = 'system' | 'light' | 'dark' | 'sepia';

export interface ThemeColors {
  /** Ink: notes, lines and text. */
  ink: string;
  /** Page background. */
  paper: string;
  /** The playback cursor. */
  cursor: string;
}

/** The page themes, from the design tokens (`page.*` in design/tokens.json). */
export const THEMES: Readonly<Record<Exclude<Theme, 'system'>, ThemeColors>> = {
  light: { ...tokens.page.light },
  dark: { ...tokens.page.dark },
  sepia: { ...tokens.page.sepia },
};

/** The colours for a theme; `system` asks `prefers-color-scheme`. */
export function resolveTheme(theme: Theme | string | null | undefined): ThemeColors {
  if (theme === 'light' || theme === 'dark' || theme === 'sepia') return THEMES[theme];
  const dark = typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches;
  return dark ? THEMES.dark : THEMES.light;
}

/**
 * A theme with the host page's overrides applied: `--notare-ink`, `--notare-page`
 * and `--notare-accent` (the playback cursor) set on the element or an ancestor.
 */
export function withOverrides(colors: ThemeColors, style: Pick<CSSStyleDeclaration, 'getPropertyValue'>): ThemeColors {
  const read = (name: string) => style.getPropertyValue(name).trim();
  return {
    ink: read('--notare-ink') || colors.ink,
    paper: read('--notare-page') || colors.paper,
    cursor: read('--notare-accent') || colors.cursor,
  };
}
