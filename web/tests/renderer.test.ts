import { describe, expect, it } from 'vitest';
import { tokenFontSize } from '../src/ui/renderer';

describe('piece token font sizing', () => {
  it('shrinks the font as kanji get longer', () => {
    const one = tokenFontSize('王', 28);
    const two = tokenFontSize('王将', 28);
    const three = tokenFontSize('左山鷲', 28);
    expect(one).toBeGreaterThan(two);
    expect(two).toBeGreaterThan(three);
  });

  it('fits the stacked kanji inside the piece at every cell size', () => {
    for (const cell of [10, 28, 56]) {
      for (const symbol of ['P', '王将', '左山鷲', '二十四方位']) {
        const size = tokenFontSize(symbol, cell);
        const pad = Math.max(1, Math.round(cell * 0.04));
        const usableH = (cell - pad * 2) * 0.78;
        const stacked = [...symbol].length * size * 0.92;
        expect(stacked).toBeLessThanOrEqual(usableH + 0.01);
        expect(size).toBeLessThanOrEqual(cell * 0.72);
      }
    }
  });
});
