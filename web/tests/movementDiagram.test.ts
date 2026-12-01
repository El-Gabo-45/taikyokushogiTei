import { describe, expect, it } from 'vitest';
import piecesDb from '../src/data/pieces.json';
import type { PieceInfo, PieceListResponse } from '../src/types/board';
import {
  describeMovement,
  diagramRadius,
  movementPatternFrom,
} from '../src/ui/movementDiagram';

const PIECES = piecesDb as unknown as PieceListResponse;

function piece(abbrev: string): PieceInfo {
  const found = PIECES.pieces.find((p) => p.abbrev === abbrev);
  if (!found) throw new Error(`missing piece ${abbrev}`);
  return found;
}

describe('piece movement patterns', () => {
  it('normalises repeated slide directions, preferring the longest ray', () => {
    // Running Bear has a one-step ray and an unlimited ray in NE/SW.
    const pattern = movementPatternFrom(piece('BA'));
    const ne = pattern.slides.find(([dir]) => dir === 1);
    expect(ne).toEqual([1, 0]);
    expect(pattern.slides.filter(([dir]) => dir === 1)).toHaveLength(1);
  });

  it('keeps range-capture directions separate from ordinary slides', () => {
    const greatGeneral = movementPatternFrom(piece('GG'));
    expect(greatGeneral.slides).toEqual([]);
    expect(greatGeneral.rangeCapture).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);

    const viceGeneral = movementPatternFrom(piece('VG'));
    expect(viceGeneral.rangeCapture).toEqual([1, 3, 5, 7]);
    expect(viceGeneral.jumps).toHaveLength(4);
  });

  it('exposes hook movers and lion area moves', () => {
    const hookMover = movementPatternFrom(piece('HM'));
    expect(hookMover.hook).toBe('orthogonal');

    const lion = movementPatternFrom(piece('LN'));
    expect(lion.area).toBe(2);
    expect(lion.igui).toBe(true);
    expect(lion.jumps.length).toBeGreaterThan(0);
  });

  it('caps the diagram radius so long-range pieces stay compact', () => {
    const queen = movementPatternFrom(piece('Q'));
    expect(diagramRadius(queen)).toBe(5);
    expect(diagramRadius(queen, 3)).toBe(3);
    expect(diagramRadius(movementPatternFrom(piece('P')))).toBe(1);
  });

  it('describes the movement for the accessible label', () => {
    expect(describeMovement(movementPatternFrom(piece('B')))).toContain('4 slide directions');
    expect(describeMovement(movementPatternFrom(piece('GG')))).toContain('range capture');
    expect(describeMovement(movementPatternFrom(piece('LN')))).toContain('area ×2');
    expect(describeMovement(movementPatternFrom(piece('LN')))).toContain('igui');
  });
});
