import { describe, expect, it } from 'vitest';
import { filterPieces, pieceByAbbrev, pieceGlyph, pieceLabel } from '../src/ui/pieces';

describe('piece index lexicon', () => {
  it('lists every piece type when the query is empty', () => {
    // The generated database holds the full 301-type lexicon.
    expect(filterPieces('')).toHaveLength(301);
  });

  it('matches pieces by English name, case-insensitively', () => {
    const kings = filterPieces('King').map((piece) => piece.abbrev);
    expect(kings).toContain('K');
  });

  it('matches pieces by kanji glyph', () => {
    const kanjiHits = filterPieces('王将').map((piece) => piece.abbrev);
    expect(kanjiHits).toContain('K');
  });

  it('returns no pieces for an unknown query', () => {
    expect(filterPieces('definitely-not-a-piece')).toEqual([]);
  });

  it('looks up promoted pieces by their full code', () => {
    expect(pieceByAbbrev('+FB')?.name).toBe('Free Boar');
    expect(pieceByAbbrev('+NOPE')).toBeUndefined();
  });

  it('labels a piece with its kanji glyph', () => {
    const king = pieceByAbbrev('K');
    expect(king && pieceLabel(king)).toBe('King (王将)');
  });

  it('renders promoted pieces with their kanji, not the raw +code', () => {
    const boar = pieceByAbbrev('+FB');
    expect(boar && pieceLabel(boar)).toBe('Free Boar (奔猪)');
    // Promotion links in the detail view use the same glyph lookup.
    expect(pieceGlyph('+HTK')).toBe('四天王');
  });

  it('finds promoted pieces by kanji as well as by full code', () => {
    expect(filterPieces('奔猪').map((piece) => piece.abbrev)).toContain('+FB');
    expect(filterPieces('+FB').map((piece) => piece.abbrev)).toContain('+FB');
  });
});
