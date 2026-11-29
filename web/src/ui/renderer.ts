/**
 * Canvas-based board renderer.
 *
 * Draws the 36×36 board, pieces, highlights and overlay indicators. Supports
 * zooming (cell size scale) and flipping the board 180°.
 */

import type { BoardState, CellData, MoveData, Square } from '../types/board';
import { pieceKanji } from '../data/kanji';
import { BOARD_SIZE, toViewSquare } from '../game/view';
import {
  BUILTIN_THEMES,
  mixHex,
  type PieceStyle,
  type Theme,
  type ThemeColors,
} from '../game/themes';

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
  const cell = Math.max(8, Math.round(BASE_CELL * zoom));
  const coord = Math.max(10, Math.round(BASE_COORD * zoom));
  const boardPx = cell * BOARD_SIZE;
  return { cell, coord, boardPx, width: coord * 2 + boardPx };
}

// ── Colours ────────────────────────────────────────────────────────
// All board/piece colours come from the active Theme (see game/themes.ts).
// The visual style mirrors the ATSA `play` frontend used with Tomatene:
// - one wooden pentagon per piece, identical for both players;
// - the second player's piece (and its kanji) is rotated 180°, NOT recoloured;
// - kanji are stacked vertically, sized by character count;
// - promoted pieces use red ink. There is no black/white piece colour split
//   in Taikyoku Shogi.
const DEFAULT_THEME: Theme = BUILTIN_THEMES[0]!;

/** Font size for vertical kanji, fitted inside the pentagon.
 *
 * The glyphs are stacked vertically, so the available height must be shared
 * between all characters. Width is capped by the pentagon's narrow bottom,
 * and height by its usable body. This keeps kanji proportional to the piece
 * at every zoom level (including the small cells used on phones). */
export function tokenFontSize(symbol: string, cell: number): number {
  const len = [...symbol].length;
  const pad = Math.max(1, Math.round(cell * 0.04));
  const size = cell - pad * 2;
  const usableW = size * 0.72; // pentagon narrows toward the base
  const usableH = size * 0.78; // leave margin around the stacked glyphs
  const byWidth = usableW;
  const byHeight = usableH / (len * 0.92);
  // No fixed minimum: on tiny cells the glyphs must shrink with the piece or
  // they overflow (the exact bug seen on phones).
  return Math.min(byWidth, byHeight);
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
  style: PieceStyle = 'classic',
  palette: ThemeColors = DEFAULT_THEME.colors,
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
  if (style === 'flat') {
    ctx.fillStyle = faceDown ? palette.pieceDark : palette.pieceLight;
    ctx.fill();
  } else if (style === 'outline') {
    ctx.fillStyle = palette.bg;
    ctx.fill();
  } else {
    const gradient = ctx.createLinearGradient(left, top, left + size, top + size);
    gradient.addColorStop(0, faceDown ? palette.pieceDark : palette.pieceLight);
    gradient.addColorStop(1, faceDown ? palette.pieceLight : palette.pieceDark);
    ctx.fillStyle = gradient;
    ctx.fill();
  }
  ctx.strokeStyle = palette.pieceBorder;
  ctx.lineWidth = Math.max(0.7, cell * (style === 'outline' ? 0.07 : 0.025));
  ctx.stroke();

  // Vertical text. Gote text is rotated with the piece, as in the reference.
  const chars = [...symbol];
  const font = tokenFontSize(symbol, cell);
  const line = font * 0.92;
  ctx.font = `${font}px "Noto Sans CJK JP", "Yu Gothic", sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillStyle = promoted ? palette.promotedInk : palette.pieceInk;
  ctx.save();
  ctx.translate(cx, cy);
  if (faceDown) ctx.rotate(Math.PI);
  const startY = -((chars.length - 1) * line) / 2;
  chars.forEach((ch, i) => ctx.fillText(ch, 0, startY + i * line, size * 0.72));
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
  /** Resolved active theme (board/piece colours and styles). */
  theme?: Theme;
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
    theme = DEFAULT_THEME,
  } = opts;

  const colors = theme.colors;
  const layout = layoutFor(opts.zoom);
  const { cell, coord, boardPx, width } = layout;
  const W = width;
  const H = width;

  const cellX = (viewCol: number) => coord + viewCol * cell;
  const cellY = (viewRow: number) => coord + viewRow * cell;
  const view = (sq: Square | null): Square | null => (sq ? toViewSquare(sq, flip) : null);

  // ── Background ──────────────────────────────────────────────
  ctx.fillStyle = colors.bg;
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
      const darkSquare =
        theme.boardStyle === 'contrast' ? mixHex(colors.boardDark, '#000000', 0.22) : colors.boardDark;
      ctx.fillStyle =
        theme.boardStyle === 'plain' || (vr + vc) % 2 === 0 ? colors.boardLight : darkSquare;
      ctx.fillRect(x, y, cell, cell);

      if (
        (lastFromView && lastFromView[0] === vr && lastFromView[1] === vc) ||
        (lastToView && lastToView[0] === vr && lastToView[1] === vc)
      ) {
        ctx.fillStyle = colors.lastMove;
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
      ctx.fillStyle = colors.legalCapture;
      ctx.fillRect(x, y, cell, cell);
    } else {
      ctx.fillStyle = colors.legalEmpty;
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
        ctx.fillStyle = colors.select;
        ctx.fillRect(x + 2, y + 2, cell - 4, cell - 4);
      }

      // Inspector outline
      if (inspectView && inspectView[0] === vr && inspectView[1] === vc) {
        ctx.strokeStyle = colors.inspect;
        ctx.lineWidth = 2;
        ctx.strokeRect(x + 1, y + 1, cell - 2, cell - 2);
      }

      // Hover
      if (hoverView && hoverView[0] === vr && hoverView[1] === vc && selectedSq === null) {
        ctx.fillStyle = colors.hover;
        ctx.fillRect(x, y, cell, cell);
      }

      // Piece: wooden pentagon + vertical kanji. Promoted forms carry a '+'
      // prefix in the API abbreviation; they use red ink like the reference.
      const abbrev = piece.piece;
      const promoted = abbrev.startsWith('+');
      const symbol = useKanji ? pieceKanji(promoted ? abbrev.slice(1) : abbrev) : abbrev;
      drawToken(ctx, x, y, cell, piece.color, promoted, symbol, theme.pieceStyle, colors);
    }
  }

  // ── Thin grid lines over the board (after pieces, like the reference) ──
  ctx.strokeStyle = colors.grid;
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
  ctx.fillStyle = colors.coord;
  ctx.font = `${Math.max(8, Math.round(9 * (cell / BASE_CELL)))}px monospace`;
  ctx.textBaseline = 'middle';

  for (let i = 0; i < BOARD_SIZE; i++) {
    // Label every sixth file/rank (plus the last one) to avoid 36 cramped ticks.
    if ((i + 1) % 6 !== 0 && i !== BOARD_SIZE - 1) continue;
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

// ── Annotation overlay ────────────────────────────────────────────
// Drawn on a second canvas so analysis arrows can change without repainting
// the board and its 804 pieces.

export interface OverlayArrow {
  from: Square;
  to: Square;
  /** Intermediate square for two-step (lion) moves. */
  via?: Square | null;
  best?: boolean;
}

export interface OverlayChoice {
  target: Square;
  decline: Square | null;
}

export interface OverlayOptions {
  arrows: OverlayArrow[];
  flip: boolean;
  zoom: number;
  choice?: OverlayChoice | null;
}

export function renderOverlay(ctx: CanvasRenderingContext2D, opts: OverlayOptions): void {
  const layout = layoutFor(opts.zoom);
  const { cell, coord, width } = layout;
  ctx.clearRect(0, 0, width, width);
  const center = (sq: Square) => {
    const [vr, vc] = toViewSquare(sq, opts.flip);
    return { x: coord + vc * cell + cell / 2, y: coord + vr * cell + cell / 2 };
  };

  const segment = (from: Square, to: Square, arrow: OverlayArrow, index: number) => {
    const a = center(from);
    const b = center(to);
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const length = Math.hypot(dx, dy);
    if (length < 1) return;
    const ux = dx / length;
    const uy = dy / length;
    const head = Math.max(5, cell * (arrow.best ? 0.42 : 0.32));
    const lineWidth = Math.max(2, cell * (arrow.best ? 0.18 : 0.12));

    ctx.save();
    ctx.globalAlpha = arrow.best ? 0.95 : Math.max(0.45, 0.8 - index * 0.12);
    ctx.strokeStyle = arrow.best ? '#18a36b' : '#3578c5';
    ctx.fillStyle = ctx.strokeStyle;
    ctx.lineWidth = lineWidth;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(a.x + ux * 4, a.y + uy * 4);
    ctx.lineTo(b.x - ux * head * 0.7, b.y - uy * head * 0.7);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(b.x, b.y);
    ctx.lineTo(b.x - ux * head + -uy * head * 0.55, b.y - uy * head + ux * head * 0.55);
    ctx.lineTo(b.x - ux * head - -uy * head * 0.55, b.y - uy * head - ux * head * 0.55);
    ctx.closePath();
    ctx.fill();
    ctx.beginPath();
    ctx.arc(a.x, a.y, lineWidth, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  };

  opts.arrows.forEach((arrow, index) => {
    if (arrow.via) {
      segment(arrow.from, arrow.via, arrow, index);
      segment(arrow.via, arrow.to, arrow, index);
    } else {
      segment(arrow.from, arrow.to, arrow, index);
    }
  });

  // Promotion choice: a green "+" chip on the destination and a pale "="
  // chip on a nearby empty square for staying unpromoted.
  if (opts.choice) {
    const token = (sq: Square, label: string, fill: string, ink: string) => {
      const [vr, vc] = toViewSquare(sq, opts.flip);
      const x = coord + vc * cell;
      const y = coord + vr * cell;
      ctx.save();
      ctx.globalAlpha = 1;
      ctx.fillStyle = fill;
      ctx.strokeStyle = '#2f5d50';
      ctx.lineWidth = Math.max(1, cell * 0.08);
      ctx.fillRect(x + 1, y + 1, cell - 2, cell - 2);
      ctx.strokeRect(x + 1, y + 1, cell - 2, cell - 2);
      ctx.fillStyle = ink;
      ctx.font = `bold ${Math.max(9, cell * 0.55)}px sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(label, x + cell / 2, y + cell / 2);
      ctx.restore();
    };
    token(opts.choice.target, '+', '#2f5d50', '#f4f0e6');
    if (opts.choice.decline) token(opts.choice.decline, '=', '#f4f0e6', '#2f5d50');
  }
}
