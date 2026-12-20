# Design assets

The Notare logo and app icons. How they are used, the brand colors and the
rest of the design system are in [docs/design.md](../docs/design.md).

- `logo/notare-logo.svg` and `logo/notare-logo-n.svg` are the masters. Every
  other file is exported from them; change a master first, then re-export.
- The wordmark is outlined text (Poppins converted to paths), so no font is
  needed to use or ship any of these files.
- `icons/` holds one folder per platform: macOS, Windows, Linux, iOS, Android
  and web.
- `editor-window.png` is the editor window wireframe shown in the design doc.
