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

export const THEMES: Readonly<Record<Exclude<Theme, 'system'>, ThemeColors>> = {
  light: { ink: '#000000', paper: '#ffffff', cursor: 'rgba(37, 99, 235, 0.55)' },
  dark: { ink: '#e8e6e3', paper: '#121212', cursor: 'rgba(96, 165, 250, 0.6)' },
  sepia: { ink: '#3b2f1e', paper: '#f4ecd8', cursor: 'rgba(180, 83, 9, 0.5)' },
};

/** The colours for a theme; `system` asks `prefers-color-scheme`. */
export function resolveTheme(theme: Theme | string | null | undefined): ThemeColors {
  if (theme === 'light' || theme === 'dark' || theme === 'sepia') return THEMES[theme];
  const dark = typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches;
  return dark ? THEMES.dark : THEMES.light;
}
