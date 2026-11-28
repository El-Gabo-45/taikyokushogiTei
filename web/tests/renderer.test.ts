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

  it('never produces an unreadable font or one larger than the cell', () => {
    for (const cell of [10, 28, 56]) {
      for (const symbol of ['P', '王将', '左山鷲', '二十四方位']) {
        const size = tokenFontSize(symbol, cell);
        expect(size).toBeGreaterThanOrEqual(7);
        expect(size).toBeLessThanOrEqual(cell * 0.8);
      }
    }
  });
});
