/**
 * Theme definitions and validation.
 *
 * A theme is plain JSON: it maps to one of the page colour schemes in
 * `styles/vars.css` and carries every colour the canvas renderer needs for
 * the board, pieces and highlights. Custom themes are loaded from a file or
 * pasted as JSON, validated with Zod, and persisted in localStorage. The
 * public format is documented in docs/THEMES.md.
 */

import { z } from 'zod';

export const THEME_SCHEMES = [
  'auto',
  'dark',
  'light',
  'parchment',
  'midnight',
  'forest',
  'crimson',
  'solar',
] as const;
export const BOARD_STYLES = ['classic', 'plain', 'contrast'] as const;
export const PIECE_STYLES = ['classic', 'flat', 'outline'] as const;

export type ThemeScheme = (typeof THEME_SCHEMES)[number];
export type BoardStyle = (typeof BOARD_STYLES)[number];
export type PieceStyle = (typeof PIECE_STYLES)[number];

/** Canvas colours. Hex (`#rgb`, `#rrggbb`, `#rrggbbaa`) or CSS `rgb()/rgba()`. */
export interface ThemeColors {
  boardLight: string;
  boardDark: string;
  grid: string;
  bg: string;
  pieceLight: string;
  pieceDark: string;
  pieceInk: string;
  promotedInk: string;
  pieceBorder: string;
  coord: string;
  select: string;
  legalEmpty: string;
  legalCapture: string;
  lastMove: string;
  hover: string;
  inspect: string;
}

export interface Theme {
  id: string;
  name: string;
  /** Page colour scheme (the `data-theme` value in vars.css). */
  scheme: ThemeScheme;
  boardStyle: BoardStyle;
  pieceStyle: PieceStyle;
  colors: ThemeColors;
}

// Keep validation permissive enough for named colours and rgba() highlights,
// but strict enough to reject typos that would otherwise paint a black board.
const color = z
  .string()
  .min(1)
  .max(64)
  .regex(
    /^(#[0-9a-f]{3,8}|rgba?\([^)]*\)|[a-zA-Z]+)$/,
    'Use a hex colour (#rrggbb), rgb()/rgba(), or a CSS colour name',
  );

const colorKeys = [
  'boardLight',
  'boardDark',
  'grid',
  'bg',
  'pieceLight',
  'pieceDark',
  'pieceInk',
  'promotedInk',
  'pieceBorder',
  'coord',
  'select',
  'legalEmpty',
  'legalCapture',
  'lastMove',
  'hover',
  'inspect',
] as const satisfies ReadonlyArray<keyof ThemeColors>;

const themeSchema = z.object({
  id: z.string().min(1).max(64).regex(/^[a-zA-Z0-9_-]+$/, 'Use letters, digits, - or _'),
  name: z.string().min(1).max(60),
  scheme: z.enum(THEME_SCHEMES),
  boardStyle: z.enum(BOARD_STYLES),
  pieceStyle: z.enum(PIECE_STYLES),
  colors: z.object(
    Object.fromEntries(colorKeys.map((key) => [key, color])) as Record<
      (typeof colorKeys)[number],
      typeof color
    >,
  ),
});

/** Parse an unknown value (e.g. file contents) into a validated Theme. */
export function parseTheme(value: unknown): Theme | null {
  const result = themeSchema.safeParse(value);
  return result.success ? (result.data as Theme) : null;
}

/** Pretty-printed JSON ready to download, paste into docs, or share. */
export function themeToJson(theme: Theme): string {
  return `${JSON.stringify(theme, null, 2)}\n`;
}

const BASE_COLORS: ThemeColors = {
  boardLight: '#d8b87a',
  boardDark: '#d1ae6d',
  grid: 'rgba(0, 0, 0, 0.65)',
  bg: '#0a0a1a',
  pieceLight: '#ddd190',
  pieceDark: '#d3ae5f',
  pieceInk: '#000000',
  promotedInk: '#b40100',
  pieceBorder: '#000000',
  coord: '#888888',
  select: '#ffd700',
  legalEmpty: 'rgba(92, 184, 92, 0.55)',
  legalCapture: 'rgba(217, 83, 79, 0.55)',
  lastMove: 'rgba(74, 144, 217, 0.45)',
  hover: 'rgba(255, 215, 0, 0.20)',
  inspect: '#4ad9d9',
};

function make(
  id: ThemeScheme,
  name: string,
  overrides: Partial<ThemeColors> = {},
  boardStyle: BoardStyle = 'classic',
  pieceStyle: PieceStyle = 'classic',
): Theme {
  return {
    id,
    name,
    scheme: id,
    boardStyle,
    pieceStyle,
    colors: { ...BASE_COLORS, ...overrides },
  };
}

/** Themes available without importing anything. Order drives the Theme button. */
export const BUILTIN_THEMES: readonly Theme[] = [
  make('auto', 'Auto'),
  make('dark', 'Dark'),
  make('light', 'Light', {
    bg: '#e8eaf0',
    grid: 'rgba(0, 0, 0, 0.35)',
    coord: '#5a6070',
  }),
  make('parchment', 'Parchment', {
    boardLight: '#efe9d8',
    boardDark: '#d2c7a8',
    bg: '#e6dfcc',
    grid: 'rgba(60, 50, 30, 0.45)',
    pieceLight: '#efe5bd',
    pieceDark: '#d9c894',
    coord: '#6a6356',
    select: '#c47a2c',
  }),
  make('midnight', 'Midnight', {
    boardLight: '#34426b',
    boardDark: '#283556',
    grid: 'rgba(0, 0, 0, 0.5)',
    bg: '#0b1020',
    pieceLight: '#d5dced',
    pieceDark: '#9aa8c8',
    pieceInk: '#111a30',
    promotedInk: '#ff6b6b',
    pieceBorder: '#0b1020',
    coord: '#8a99bd',
    select: '#ffd166',
    legalEmpty: 'rgba(72, 219, 181, 0.5)',
    legalCapture: 'rgba(255, 107, 107, 0.5)',
    lastMove: 'rgba(102, 169, 255, 0.45)',
    hover: 'rgba(255, 209, 102, 0.20)',
    inspect: '#48dbfb',
  }),
  make('forest', 'Forest', {
    boardLight: '#d3ddb0',
    boardDark: '#b9ca98',
    grid: 'rgba(20, 40, 20, 0.5)',
    bg: '#101c14',
    pieceLight: '#ece5bd',
    pieceDark: '#cfc79c',
    pieceInk: '#1a2b1c',
    promotedInk: '#b3402f',
    pieceBorder: '#243b26',
    coord: '#8ba482',
    select: '#f2c14e',
    legalEmpty: 'rgba(80, 190, 110, 0.5)',
    legalCapture: 'rgba(220, 90, 70, 0.5)',
    lastMove: 'rgba(120, 190, 230, 0.45)',
    hover: 'rgba(242, 193, 78, 0.2)',
    inspect: '#7ee081',
  }),
  make('crimson', 'Crimson', {
    boardLight: '#e9cbb2',
    boardDark: '#d6ae91',
    grid: 'rgba(50, 20, 20, 0.5)',
    bg: '#23131a',
    pieceLight: '#f2dec0',
    pieceDark: '#d9bfa1',
    pieceInk: '#32171c',
    promotedInk: '#a3122c',
    pieceBorder: '#3a1e24',
    coord: '#a88b83',
    select: '#ffd166',
    legalEmpty: 'rgba(90, 180, 110, 0.5)',
    legalCapture: 'rgba(255, 110, 90, 0.5)',
    lastMove: 'rgba(120, 170, 230, 0.45)',
    hover: 'rgba(255, 209, 102, 0.2)',
    inspect: '#ff9f68',
  }),
  make('solar', 'Solar', {
    boardLight: '#f6e3b4',
    boardDark: '#e6cb92',
    bg: '#fdf3dc',
    grid: 'rgba(90, 60, 20, 0.45)',
    pieceLight: '#fff4cf',
    pieceDark: '#ecd9a4',
    pieceInk: '#4a3510',
    promotedInk: '#c0431a',
    pieceBorder: '#7a5a24',
    coord: '#7a6640',
    select: '#c47a2c',
    legalEmpty: 'rgba(70, 160, 100, 0.5)',
    legalCapture: 'rgba(210, 80, 60, 0.5)',
    lastMove: 'rgba(90, 150, 210, 0.45)',
    hover: 'rgba(196, 122, 44, 0.2)',
    inspect: '#3a8fb7',
  }),
];

/** A starting point for the "copy template" button and docs/THEMES.md. */
export function themeTemplate(): Theme {
  const base = BUILTIN_THEMES[3]!;
  return {
    ...base,
    id: 'my-theme',
    name: 'My theme',
    colors: { ...base.colors },
  };
}

/** Resolve a theme id against the built-ins and the user's imported themes. */
export function resolveTheme(id: string, custom: readonly Theme[] = []): Theme {
  return (
    BUILTIN_THEMES.find((t) => t.id === id) ??
    custom.find((t) => t.id === id) ??
    BUILTIN_THEMES[0]!
  );
}

/** True when `id` names an existing built-in or imported theme. */
export function isThemeId(id: string, custom: readonly Theme[] = []): boolean {
  return BUILTIN_THEMES.some((t) => t.id === id) || custom.some((t) => t.id === id);
}

/** Blend two hex colours; used by the "contrast" board style. */
export function mixHex(a: string, b: string, t: number): string {
  const parse = (hex: string): [number, number, number] | null => {
    const m = /^#([0-9a-f]{6})$/i.exec(hex);
    if (!m) return null;
    const n = Number.parseInt(m[1]!, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  };
  const ca = parse(a);
  const cb = parse(b);
  if (!ca || !cb) return a;
  const blend = ca.map((v, i) => Math.round(v + (cb[i]! - v) * Math.min(1, Math.max(0, t))));
  return `#${blend.map((v) => v.toString(16).padStart(2, '0')).join('')}`;
}
