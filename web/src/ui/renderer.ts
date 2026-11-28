/**
 * Canvas-based board renderer.
 *
 * Draws the 36×36 board, pieces, highlights and overlay indicators. Supports
 * zooming (cell size scale) and flipping the board 180°.
 */

import type { BoardState, CellData, MoveData, Square } from '../types/board';
import { pieceKanji } from '../data/kanji';
import { BOARD_SIZE, toViewSquare } from '../game/view';

// ── Layout ────────────────────────────────────────────────────────
const BASE_CELL = 28; // px per square at zoom 1
const BASE_COORD = 18; // px for coordinate margins at zoom 1

export interface Layout {
  cell: number;
  coord: number;
  boardPx: number;
  width: number;
}

/** Compute the canvas geometry for a zoom factor. */
export function layoutFor(zoom: number): Layout {
  const cell = Math.max(10, Math.round(BASE_CELL * zoom));
  const coord = Math.max(14, Math.round(BASE_COORD * zoom));
  const boardPx = cell * BOARD_SIZE;
  return { cell, coord, boardPx, width: coord * 2 + boardPx };
}

// ── Colours (tuned for dark theme) ────────────────────────────────
// Wooden board like the ATSA play frontend: two very close warm tones (not a
// chessboard contrast) plus a thin black grid drawn afterwards.
const LIGHT = '#d8b87a';
const DARK = '#d1ae6d';
const GRID = 'rgba(0, 0, 0, 0.65)';

const BG = '#0a0a1a';
const SEL = '#ffd700';
const LEGAL_EMPTY = 'rgba(92,184,92,0.55)';
const LEGAL_CAPT = 'rgba(217,83,79,0.55)';
const LAST_MOVE = 'rgba(74,144,217,0.45)';
const HOVER = 'rgba(255,215,0,0.20)';
const INSPECT = '#4ad9d9';

// Visual style mirrors the ATSA `play` frontend used with Tomatene:
// - one wooden pentagon per piece, identical for both players;
// - the second player's piece (and its kanji) is rotated 180°, NOT recoloured;
// - kanji are stacked vertically, sized by character count;
// - promoted pieces use red ink. There is no black/white piece colour split
//   in Taikyoku Shogi.
const PIECE_GRADIENT_LIGHT = '#DDD190';
const PIECE_GRADIENT_DARK = '#D3AE5F';
const PIECE_INK = '#000000';
const PROMOTED_INK = '#b40100';
const PIECE_BORDER = '#000000';
const COORD_COLOR = '#888';

/** Font size for vertical kanji, matching the reference (1/2/3+ chars). */
export function tokenFontSize(symbol: string, cell: number): number {
  const len = [...symbol].length;
  const ratio = len <= 1 ? 0.52 : len === 2 ? 0.38 : len === 3 ? 0.26 : 0.2;
  return Math.max(6, Math.min(cell * ratio, cell * 0.6));
}

/** Draw one wooden shogi pentagon with vertically stacked kanji. */
export function drawToken(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  cell: number,
  color: number,
  promoted: boolean,
  symbol: string,
): void {
  const pad = Math.max(1, Math.round(cell * 0.04));
  const size = cell - pad * 2;
  const left = x + pad;
  const top = y + pad;
  const cx = left + size / 2;
  const cy = top + size / 2;
  const faceDown = color === 1;

  // Same path as the ATSA piece SVG; gote is the same path rotated 180°.
  ctx.beginPath();
  if (faceDown) {
    ctx.moveTo(left + size * 0.14, top);
    ctx.lineTo(left + size * 0.86, top);
    ctx.lineTo(left + size, top + size * 0.785);
    ctx.lineTo(cx, top + size);
    ctx.lineTo(left, top + size * 0.785);
  } else {
    ctx.moveTo(cx, top);
    ctx.lineTo(left + size, top + size * 0.215);
    ctx.lineTo(left + size * 0.86, top + size);
    ctx.lineTo(left + size * 0.14, top + size);
    ctx.lineTo(left, top + size * 0.215);
  }
  ctx.closePath();
  const gradient = ctx.createLinearGradient(left, top, left + size, top + size);
  gradient.addColorStop(0, faceDown ? PIECE_GRADIENT_DARK : PIECE_GRADIENT_LIGHT);
  gradient.addColorStop(1, faceDown ? PIECE_GRADIENT_LIGHT : PIECE_GRADIENT_DARK);
  ctx.fillStyle = gradient;
  ctx.fill();
  ctx.strokeStyle = PIECE_BORDER;
  ctx.lineWidth = Math.max(0.7, cell * 0.025);
  ctx.stroke();

  // Vertical text. Gote text is rotated with the piece, as in the reference.
  const chars = [...symbol];
  const font = tokenFontSize(symbol, cell);
  const line = font * 0.92;
  ctx.font = `${font}px "Noto Sans CJK JP", "Yu Gothic", sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = promoted ? PROMOTED_INK : PIECE_INK;
  ctx.save();
  ctx.translate(cx, cy);
  if (faceDown) ctx.rotate(Math.PI);
  const startY = -((chars.length - 1) * line) / 2 + size * 0.04;
  chars.forEach((ch, i) => ctx.fillText(ch, 0, startY + i * line, size * 0.8));
  ctx.restore();
}

// ── Drawing primitives ────────────────────────────────────────────

export interface RenderOptions {
  state: BoardState;
  selectedSq: Square | null;
  inspectSq: Square | null;
  legalMoves: MoveData[];
  hoverSq: Square | null;
  lastFrom: Square | null;
  lastTo: Square | null;
  useKanji: boolean;
  flip: boolean;
  zoom: number;
  /** Show legal-move markers (user preference). */
  showLegal?: boolean;
  /** Show coordinates around the board (user preference). */
  showCoords?: boolean;
  /** Keyboard cursor square, highlighted with a ring. */
  cursor?: Square | null;
}

export function render(ctx: CanvasRenderingContext2D, opts: RenderOptions): void {
  const {
    state,
    selectedSq,
    inspectSq,
    legalMoves,
    hoverSq,
    lastFrom,
    lastTo,
    useKanji,
    flip,
    showLegal = true,
    showCoords = true,
    cursor = null,
  } = opts;

  const layout = layoutFor(opts.zoom);
  const { cell, coord, boardPx, width } = layout;
  const W = width;
  const H = width;

  const cellX = (viewCol: number) => coord + viewCol * cell;
  const cellY = (viewRow: number) => coord + viewRow * cell;
  const view = (sq: Square | null): Square | null => (sq ? toViewSquare(sq, flip) : null);

  // ── Background ──────────────────────────────────────────────
  ctx.fillStyle = BG;
  ctx.fillRect(0, 0, W, H);

  // ── Guard: no board state ──────────────────────────────────
  if (!state.board) {
    ctx.fillStyle = '#999';
    ctx.font = '16px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('Loading...', W / 2, H / 2);
    return;
  }

  const lastFromView = view(lastFrom);
  const lastToView = view(lastTo);
  const selectedView = view(selectedSq);
  const inspectView = view(inspectSq);
  const hoverView = view(hoverSq);

  // ── Board cells ────────────────────────────────────────────
  for (let vr = 0; vr < BOARD_SIZE; vr++) {
    for (let vc = 0; vc < BOARD_SIZE; vc++) {
      const x = cellX(vc);
      const y = cellY(vr);
      ctx.fillStyle = (vr + vc) % 2 === 0 ? LIGHT : DARK;
      ctx.fillRect(x, y, cell, cell);

      if (
        (lastFromView && lastFromView[0] === vr && lastFromView[1] === vc) ||
        (lastToView && lastToView[0] === vr && lastToView[1] === vc)
      ) {
        ctx.fillStyle = LAST_MOVE;
        ctx.fillRect(x, y, cell, cell);
      }
    }
  }

  // ── Legal-move indicators (accept both board- and view-space moves) ──
  if (showLegal) for (const m of legalMoves) {
    const [tr, tc] = m.to;
    // Internal callers pass board coordinates; render via toViewSquare.
    const [vr, vc] = toViewSquare([tr, tc], flip);
    const x = cellX(vc);
    const y = cellY(vr);
    const isCapture = state.board[tr]?.[tc] != null;

    if (isCapture) {
      ctx.fillStyle = LEGAL_CAPT;
      ctx.fillRect(x, y, cell, cell);
    } else {
      ctx.fillStyle = LEGAL_EMPTY;
      ctx.beginPath();
      ctx.arc(x + cell / 2, y + cell / 2, Math.max(3, cell * 0.18), 0, Math.PI * 2);
      ctx.fill();
    }
  }

  // ── Pieces ─────────────────────────────────────────────────
  for (let br = 0; br < BOARD_SIZE; br++) {
    for (let bc = 0; bc < BOARD_SIZE; bc++) {
      const piece: CellData | null = state.board[br]?.[bc] ?? null;
      if (!piece) continue;

      const [vr, vc] = toViewSquare([br, bc], flip);
      const x = cellX(vc);
      const y = cellY(vr);

      // Selection highlight
      if (selectedView && selectedView[0] === vr && selectedView[1] === vc) {
        ctx.fillStyle = SEL;
        ctx.fillRect(x + 2, y + 2, cell - 4, cell - 4);
      }

      // Inspector outline
      if (inspectView && inspectView[0] === vr && inspectView[1] === vc) {
        ctx.strokeStyle = INSPECT;
        ctx.lineWidth = 2;
        ctx.strokeRect(x + 1, y + 1, cell - 2, cell - 2);
      }

      // Hover
      if (hoverView && hoverView[0] === vr && hoverView[1] === vc && selectedSq === null) {
        ctx.fillStyle = HOVER;
        ctx.fillRect(x, y, cell, cell);
      }

      // Piece: wooden pentagon + vertical kanji. Promoted forms carry a '+'
      // prefix in the API abbreviation; they use red ink like the reference.
      const abbrev = piece.piece;
      const promoted = abbrev.startsWith('+');
      const symbol = useKanji ? pieceKanji(promoted ? abbrev.slice(1) : abbrev) : abbrev;
      drawToken(ctx, x, y, cell, piece.color, promoted, symbol);
    }
  }

  // ── Thin grid lines over the board (after pieces, like the reference) ──
  ctx.strokeStyle = GRID;
  ctx.lineWidth = Math.max(0.6, cell * 0.022);
  ctx.beginPath();
  for (let i = 0; i <= BOARD_SIZE; i++) {
    const p = coord + i * cell;
    ctx.moveTo(p, coord);
    ctx.lineTo(p, coord + boardPx);
    ctx.moveTo(coord, p);
    ctx.lineTo(coord + boardPx, p);
  }
  ctx.stroke();

  // ── Keyboard cursor ───────────────────────────────────────
  if (cursor) {
    const [vr, vc] = toViewSquare(cursor, flip);
    const cx = cellX(vc);
    const cy = cellY(vr);
    ctx.strokeStyle = '#4ad9d9';
    ctx.lineWidth = Math.max(2, cell * 0.12);
    ctx.strokeRect(cx + 1, cy + 1, cell - 2, cell - 2);
  }

  // ── Coordinates ────────────────────────────────────────────
  if (showCoords) {
  ctx.fillStyle = COORD_COLOR;
  ctx.font = `${Math.max(8, Math.round(9 * (cell / BASE_CELL)))}px monospace`;
  ctx.textBaseline = 'middle';

  for (let i = 0; i < BOARD_SIZE; i++) {
    const label = String(flip ? i + 1 : BOARD_SIZE - i);
    const x = cellX(i) + cell / 2;
    const y = cellY(i) + cell / 2;

    ctx.textAlign = 'right';
    ctx.fillText(label, coord - 4, y);
    ctx.textAlign = 'left';
    ctx.fillText(label, coord + boardPx + 4, y);

    ctx.textAlign = 'center';
    ctx.textBaseline = 'bottom';
    ctx.fillText(label, x, coord - 4);
    ctx.textBaseline = 'top';
    ctx.fillText(label, x, coord + boardPx + 4);
    ctx.textBaseline = 'middle';
  }
  }

  // ── Game-over overlay ──────────────────────────────────────
  if (state.game_over) {
    ctx.fillStyle = 'rgba(10,10,26,0.55)';
    ctx.fillRect(coord, coord + boardPx / 2 - 30, boardPx, 60);
    ctx.fillStyle = '#ffd700';
    ctx.font = `bold ${Math.round(cell * 0.7)}px sans-serif`;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    const label = state.game_result
      ? state.game_result.replace('_', ' ').toUpperCase()
      : 'GAME OVER';
    ctx.fillText(label, W / 2, coord + boardPx / 2);
  }
}
