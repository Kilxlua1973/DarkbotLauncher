// Farbrollen eines Themes. Muss zu `Colors` in crates/dbl-core/src/theme.rs passen
// (dort kebab-case, im JSON camelCase). Ein Test prüft beide Seiten gegen die eingebauten Themes.

export const COLOR_ROLES = [
  'background',
  'surface',
  'surfaceHover',
  'border',
  'text',
  'textMuted',
  'primary',
  'primaryHover',
  'primaryText',
  'accent',
  'danger',
  'success',
  'warning',
] as const;

export type ColorRole = (typeof COLOR_ROLES)[number];

export type Background =
  | { kind: 'none' }
  | { kind: 'image' | 'gif' | 'video'; src: string; blur: number; dim: number };

export interface Theme {
  format: number;
  id: string;
  name: { de: string; en: string };
  author: string;
  base: 'dark' | 'light';
  colors: Record<ColorRole, string>;
  background: Background;
  glass: boolean;
  radius: number;
  font: { family: string; size: number };
  layout: { sidebar: 'left' | 'right' | 'top'; variant: 'classic' | 'minimal'; compact: boolean };
  animations: boolean;
}

/** `surfaceHover` → `--dbl-surface-hover` (gleiche Namen wie in Rust). */
export function cssVarName(role: ColorRole): string {
  return `--dbl-${role.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
}
