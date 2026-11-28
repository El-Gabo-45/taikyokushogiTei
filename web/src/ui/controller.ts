/**
 * Input controller.
 *
 * Translates mouse events on the canvas into game actions, triggers
 * re-renders when the game state changes, and offers a modal dialog when
 * one destination square has several legal moves (promotion / igui).
 */

import type { GameState } from '../game/state';
import type { BoardState, MoveData, Square } from '../types/board';
import { fromViewSquare } from '../game/view';
import { layoutFor, render, renderOverlay } from './renderer';
import { openChoiceModal } from './modal';

export class Controller {
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly overlay: HTMLCanvasElement | null;
  private readonly overlayCtx: CanvasRenderingContext2D | null;
  private readonly state: GameState;
  private hoverSq: Square | null = null;
  private rafId = 0;

  constructor(
    canvas: HTMLCanvasElement,
    ctx: CanvasRenderingContext2D,
    state: GameState,
    overlay: HTMLCanvasElement | null = null,
  ) {
    this.canvas = canvas;
    this.ctx = ctx;
    this.overlay = overlay;
    this.overlayCtx = overlay?.getContext('2d') ?? null;
    this.state = state;

    this.bindEvents();
    state.subscribe(() => this.scheduleDraw());
  }

  // ---------------------------------------------------------------
  // Mouse helpers
  // ---------------------------------------------------------------

  /** Convert a canvas-relative pixel coordinate to a board (row, col). */
  private pixelToSquare(px: number, py: number): Square | null {
    const { cell, coord } = layoutFor(this.state.settings.zoom);
    const vc = Math.floor((px - coord) / cell);
    const vr = Math.floor((py - coord) / cell);
    if (vr < 0 || vr >= 36 || vc < 0 || vc >= 36) return null;
    return fromViewSquare([vr, vc], this.state.settings.flip);
  }

  /** Get mouse position in logical board pixels, independent of DPR/CSS scale. */
  private mousePos(e: MouseEvent): { px: number; py: number } {
    const rect = this.canvas.getBoundingClientRect();
    const { width } = layoutFor(this.state.settings.zoom);
    const sx = rect.width > 0 ? width / rect.width : 1;
    const sy = rect.height > 0 ? width / rect.height : 1;
    return {
      px: (e.clientX - rect.left) * sx,
      py: (e.clientY - rect.top) * sy,
    };
  }

  // ---------------------------------------------------------------
  // Event binding
  // ---------------------------------------------------------------

  private bindEvents(): void {
    this.canvas.addEventListener('mousemove', (e) => this.onMouseMove(e));
    this.canvas.addEventListener('mouseleave', () => this.onMouseLeave());
    this.canvas.addEventListener('click', (e) => void this.onClick(e));
    this.canvas.addEventListener('keydown', (e) => this.onKeyDown(e));
    // DPR can change when the window moves to another monitor; redraw sharply.
    window.addEventListener('resize', () => this.scheduleDraw());
  }

  /** Arrow keys move a visible board cursor; Enter/Space activates it. */
  private onKeyDown(e: KeyboardEvent): void {
    if (e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
    const deltas: Record<string, [number, number]> = {
      ArrowUp: [-1, 0],
      ArrowDown: [1, 0],
      ArrowLeft: [0, -1],
      ArrowRight: [0, 1],
    };
    const rawDelta = deltas[e.key];
    if (rawDelta) {
      // Cursor is stored in board coordinates; invert deltas when the board
      // is flipped so arrows always follow what the user sees.
      const flip = this.state.settings.flip;
      const delta: [number, number] = flip ? [-rawDelta[0], -rawDelta[1]] : rawDelta;
      const next = this.state.cursor[0] + delta[0];
      const col = this.state.cursor[1] + delta[1];
      // At the board edge let the browser scroll natively (WCAG 1.4.10).
      if (next < 0 || next > 35 || col < 0 || col > 35) return;
      e.preventDefault();
      this.state.moveCursor(delta[0], delta[1]);
      return;
    }
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void this.activateSquare(this.state.cursor);
    }
  }

  private onMouseMove(e: MouseEvent): void {
    const { px, py } = this.mousePos(e);
    const sq = this.pixelToSquare(px, py);

    if (sq) {
      if (!this.hoverSq || this.hoverSq[0] !== sq[0] || this.hoverSq[1] !== sq[1]) {
        this.hoverSq = sq;
        this.canvas.style.cursor = this.cursorFor(sq);
        this.scheduleDraw();
      }
    } else if (this.hoverSq) {
      this.hoverSq = null;
      this.canvas.style.cursor = 'default';
      this.scheduleDraw();
    }
  }

  private cursorFor([r, c]: Square): string {
    const board = this.state.board;
    if (!board) return 'default';
    if (this.state.selectedSq) {
      if (this.state.legalMoves.some((m) => m.to[0] === r && m.to[1] === c)) return 'pointer';
    }
    const cell = board.board[r]?.[c];
    return cell ? 'pointer' : 'default';
  }

  private onMouseLeave(): void {
    if (this.hoverSq) {
      this.hoverSq = null;
      this.scheduleDraw();
    }
  }

  private async onClick(e: MouseEvent): Promise<void> {
    const { px, py } = this.mousePos(e);
    const sq = this.pixelToSquare(px, py);
    if (!sq) return;
    this.state.cursor = sq;
    await this.activateSquare(sq);
  }

  /** Select / move / inspect at `sq` — shared by pointer and keyboard. */
  private async activateSquare(sq: Square): Promise<void> {
    const [r, c] = sq;
    const board = this.state.board;
    if (!board) return;

    // On-board promotion choice takes precedence over normal selection.
    const choice = this.state.promotionChoice;
    if (choice) {
      if (r === choice.target[0] && c === choice.target[1]) {
        const promoted = choice.promoted[0];
        this.state.setPromotionChoice(null);
        if (promoted) await this.playChoice(promoted);
        return;
      }
      if (
        choice.decline &&
        r === choice.decline[0] &&
        c === choice.decline[1]
      ) {
        const plain = choice.plain[0];
        this.state.setPromotionChoice(null);
        if (plain) await this.playChoice(plain);
        return;
      }
      this.state.setPromotionChoice(null);
    }

    // If a piece is selected and we click a legal target → play.
    if (this.state.selectedSq) {
      const matches = this.state.legalMoves.filter((m) => m.to[0] === r && m.to[1] === c);
      if (matches.length > 0) {
        await this.handleTarget(matches);
        return;
      }
      // Clicked a different own piece: switch selection.
      const clicked = board.board[r]?.[c] ?? null;
      if (clicked && clicked.color === board.side_to_move && !board.game_over) {
        this.state.clearSelection();
        await this.state.select(r, c);
        void this.state.inspect(r, c);
        return;
      }
      // Clicked elsewhere: drop selection but inspect the piece if any.
      this.state.clearSelection();
      if (clicked) void this.state.inspect(r, c);
      else this.state.clearInspection();
      return;
    }

    // No selection: select own piece, inspect any piece.
    const cell = board.board[r]?.[c] ?? null;
    if (!cell) {
      this.state.clearInspection();
      return;
    }
    if (cell.color === board.side_to_move && !board.game_over) {
      await this.state.select(r, c);
    }
    void this.state.inspect(r, c);
  }

  /** Find a nearby empty square for the "stay unpromoted" token. */
  private findDeclineSquare(target: Square, board: BoardState): Square | null {
    for (let distance = 1; distance <= 6; distance++) {
      for (let dr = -distance; dr <= distance; dr++) {
        for (const dc of [-distance, distance]) {
          const candidates: [number, number][] = [
            [target[0] + dr, target[1] + dc],
            [target[0] + dc, target[1] + dr],
          ];
          for (const candidate of candidates) {
            const r = candidate[0];
            const c = candidate[1];
            if (r === undefined || c === undefined) continue;
            if (r < 0 || r >= 36 || c < 0 || c >= 36) continue;
            if (board.board[r]?.[c]) continue;
            if (r === target[0] && c === target[1]) continue;
            if (this.state.selectedSq?.[0] === r && this.state.selectedSq?.[1] === c) continue;
            return [r, c];
          }
        }
      }
    }
    return null;
  }

  /** Apply one of the on-board promotion choices. */
  private async playChoice(m: MoveData): Promise<void> {
    const selected = this.state.selectedSq;
    if (!selected) return;
    await this.state.play(
      selected[0],
      selected[1],
      m.to[0],
      m.to[1],
      m.promotion,
      m.mid_sq ?? null,
    );
    this.state.clearSelection();
  }

  /** Apply a move—asking the user only when several moves are possible. */
  private async handleTarget(matches: MoveData[]): Promise<void> {
    const board = this.state.board;
    if (!board || !this.state.selectedSq) return;
    const [fr, fc] = this.state.selectedSq;

    let target: MoveData | null = matches[0] ?? null;
    if (matches.length > 1) {
      const promoted = matches.filter((m) => m.promotion);
      const plain = matches.filter((m) => !m.promotion);
      const first = matches[0];
      if (first && promoted.length === 1 && plain.length === 1) {
        const firstTo = first.to;
        const targetSq: Square = [firstTo[0], firstTo[1]];
        this.state.setPromotionChoice({
          target: targetSq,
          promoted,
          plain,
          decline: this.findDeclineSquare(targetSq, board),
        });
        return;
      }
      // Other ambiguities (multiple igui victims, etc.) keep the native dialog.
      const choices = matches.map((m, i) => ({
        label: describeMove(m, i),
        detail: [
          m.promotion ? 'promotes' : null,
          m.is_igui ? 'igui (capture in place)' : null,
          m.captured ? `captures ${m.captured}` : null,
          m.mid_sq != null ? `mid_sq=${m.mid_sq}` : null,
        ]
          .filter(Boolean)
          .join(' · '),
        value: m,
      }));
      target = await openChoiceModal(
        'Choose a move',
        `${matches.length} legal moves reach this square.`,
        choices,
      );
    }
    if (!target) return;

    await this.state.play(fr, fc, target.to[0], target.to[1], target.promotion, target.mid_sq ?? null);
  }

  // ---------------------------------------------------------------
  // Rendering loop
  // ---------------------------------------------------------------

  private scheduleDraw(): void {
    if (this.rafId) return;
    this.rafId = requestAnimationFrame(() => {
      this.rafId = 0;
      this.draw();
    });
  }

  private draw(): void {
    const board = this.state.board;
    if (!board) return;

    const { width } = layoutFor(this.state.settings.zoom);
    // Backing store follows the device pixel ratio so zoomed text and kanji
    // stay crisp instead of being upscaled by the browser.
    const dpr = Math.max(1, Math.min(3, window.devicePixelRatio || 1));
    const backing = Math.round(width * dpr);
    if (this.canvas.width !== backing || this.canvas.height !== backing) {
      this.canvas.width = backing;
      this.canvas.height = backing;
    }
    if (this.canvas.style.width !== `${width}px`) this.canvas.style.width = `${width}px`;
    if (this.canvas.style.height !== `${width}px`) this.canvas.style.height = `${width}px`;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    render(this.ctx, {
      state: board,
      selectedSq: this.state.selectedSq,
      inspectSq: this.state.inspection?.square ?? null,
      legalMoves: this.state.legalMoves,
      hoverSq: this.hoverSq,
      lastFrom: this.state.lastMoveFrom,
      lastTo: this.state.lastMoveTo,
      useKanji: this.state.settings.useKanji,
      flip: this.state.settings.flip,
      zoom: this.state.settings.zoom,
      showLegal: this.state.settings.showLegal,
      showCoords: this.state.settings.showCoords,
      cursor: this.state.cursor,
      theme: this.state.settings.theme,
    });

    if (!this.overlay || !this.overlayCtx) return;
    if (this.overlay.width !== backing || this.overlay.height !== backing) {
      this.overlay.width = backing;
      this.overlay.height = backing;
    }
    if (this.overlay.style.width !== `${width}px`) this.overlay.style.width = `${width}px`;
    if (this.overlay.style.height !== `${width}px`) this.overlay.style.height = `${width}px`;
    this.overlayCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
    renderOverlay(this.overlayCtx, {
      arrows: this.state.analysisArrows,
      flip: this.state.settings.flip,
      zoom: this.state.settings.zoom,
      choice: this.state.promotionChoice,
    });
  }
}

function describeMove(m: MoveData, index: number): string {
  const dest = `(${m.to[0]}, ${m.to[1]})`;
  const suffix = m.promotion ? ' +' : '';
  return `${index + 1}. Move to ${dest}${suffix}`;
}
