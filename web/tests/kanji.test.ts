import { describe, expect, it } from 'vitest';
import { pieceKanji } from '../src/data/kanji';
import piecesDb from '../src/data/pieces.json';

describe('kanji piece symbols', () => {
  it('maps the royal and basic pieces', () => {
    expect(pieceKanji('K')).toBe('王将');
    expect(pieceKanji('P')).toBe('歩兵');
    expect(pieceKanji('G')).toBe('金将');
  });

  it('maps promoted forms as well as the 209 base pieces', () => {
    expect(pieceKanji('FB')).toBe('奔猪');
    expect(pieceKanji('DDR')).toBe('神龍');
    expect(pieceKanji('HTK')).toBe('四天王');
  });

  it('falls back to the abbreviation for unknown codes', () => {
    expect(pieceKanji('ZZ')).toBe('ZZ');
    expect(pieceKanji('')).toBe('');
  });

  it('has a glyph for every one of the 301 engine piece classes', () => {
    for (const piece of (piecesDb as { pieces: { abbrev: string }[] }).pieces) {
      const code = piece.abbrev.startsWith('+') ? piece.abbrev.slice(1) : piece.abbrev;
      expect(pieceKanji(code), piece.abbrev).not.toBe(code);
    }
  });
});
