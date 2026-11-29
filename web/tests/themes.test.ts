import { describe, expect, it } from 'vitest';
import {
  BUILTIN_THEMES,
  mixHex,
  parseTheme,
  themeTemplate,
  themeToJson,
} from '../src/game/themes';
import { fitZoom, layoutWidth, MAX_ZOOM, MIN_ZOOM } from '../src/game/view';

describe('theme format', () => {
  it('parses the published template', () => {
    const template = themeTemplate();
    expect(parseTheme(JSON.parse(themeToJson(template)))).toEqual(template);
  });

  it('rejects malformed themes instead of painting an unreadable board', () => {
    const good = themeTemplate();
    expect(parseTheme({ ...good, scheme: 'neon' })).toBeNull();
    expect(parseTheme({ ...good, boardStyle: 'checkerboard' })).toBeNull();
    expect(parseTheme({ ...good, id: 'bad id!' })).toBeNull();
    expect(parseTheme({ ...good, colors: { ...good.colors, boardDark: '' } })).toBeNull();
    const { boardLight: _unused, ...missing } = good.colors;
    expect(parseTheme({ ...good, colors: missing })).toBeNull();
  });

  it('ships eight distinct built-in schemes', () => {
    expect(BUILTIN_THEMES).toHaveLength(8);
    expect(new Set(BUILTIN_THEMES.map((t) => t.id)).size).toBe(8);
  });

  it('mixes hex colours for the contrast board style', () => {
    expect(mixHex('#ffffff', '#000000', 0.5)).toBe('#808080');
    expect(mixHex('rgba(0,0,0,0)', '#000000', 0.5)).toBe('rgba(0,0,0,0)');
  });
});

describe('fit zoom', () => {
  it('fits the board and stays within the supported range', () => {
    for (const width of [320, 360, 800, 1400, 5000]) {
      const zoom = fitZoom(width);
      expect(zoom).toBeGreaterThanOrEqual(MIN_ZOOM);
      expect(zoom).toBeLessThanOrEqual(MAX_ZOOM);
      expect(layoutWidth(zoom)).toBeLessThanOrEqual(width);
    }
    expect(fitZoom(Number.NaN)).toBe(1);
  });
});
