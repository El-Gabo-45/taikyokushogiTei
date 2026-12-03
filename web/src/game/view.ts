/** Pure view helpers (board orientation, scaling, formatting).
 *
 * Kept free of DOM/canvas access so they can be unit-tested with vitest.
 */

import type { PieceColor, Square } from "../types/board";

export const BOARD_SIZE = 36;

export const MIN_ZOOM = 0.3;
export const MAX_ZOOM = 1.8;
export const DEFAULT_ZOOM = 1;

/** Maximum search depth offered by the UI and accepted by both backends. */
export const MAX_AI_DEPTH = 12;

/** Canvas size for a zoom factor. Mirrors renderer.layoutFor (kept here so
 *  the view helpers stay free of canvas/DOM imports). */
export function layoutWidth(zoom: number): number {
	const cell = Math.max(8, Math.round(28 * zoom));
	const coord = Math.max(10, Math.round(18 * zoom));
	return coord * 2 + cell * BOARD_SIZE;
}

/** Largest zoom whose board fits `available` CSS pixels (mobile "Fit" button). */
export function fitZoom(available: number): number {
	if (!Number.isFinite(available) || available <= 0) return DEFAULT_ZOOM;
	let zoom = clampZoom((available - 8) / (BOARD_SIZE * 28 + 2 * 18));
	while (zoom > MIN_ZOOM && layoutWidth(zoom) > available)
		zoom = Math.max(MIN_ZOOM, zoom - 0.01);
	// Round *down*: rounding up can push the cell size over the fit threshold.
	return Math.floor(zoom * 100) / 100;
}

/** Map a board square to its on-screen square (flip = 180° rotation). */
export function toViewSquare([r, c]: Square, flip: boolean): Square {
	return flip ? [BOARD_SIZE - 1 - r, BOARD_SIZE - 1 - c] : [r, c];
}

/** Map an on-screen square back to the engine's board coordinates. */
export function fromViewSquare([vr, vc]: Square, flip: boolean): Square {
	return flip ? [BOARD_SIZE - 1 - vr, BOARD_SIZE - 1 - vc] : [vr, vc];
}

export function isOnBoard(r: number, c: number): boolean {
	return (
		Number.isInteger(r) &&
		Number.isInteger(c) &&
		r >= 0 &&
		c >= 0 &&
		r < BOARD_SIZE &&
		c < BOARD_SIZE
	);
}

export function clampZoom(zoom: number): number {
	if (!Number.isFinite(zoom)) return DEFAULT_ZOOM;
	return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

export function sideName(color: PieceColor | number): string {
	return color === 0 ? "Black" : "White";
}

export function opponent(color: PieceColor): PieceColor {
	return color === 0 ? 1 : 0;
}

/** Human-readable text for the `game_result` field. */
export function describeResult(result: string | null): string {
	switch (result) {
		case "black_wins":
			return "Black wins";
		case "white_wins":
			return "White wins";
		case "draw":
			return "Draw";
		default:
			return "";
	}
}

/** Consecutive no-progress plies after which the engine declares a draw. */
export const NO_PROGRESS_DRAW_PLIES = 1000;

/** Board fields needed to explain *why* a game ended. */
export interface ResultContext {
	repetition_reached: boolean;
	no_progress_plies: number;
}

/** Short tag for the draw rule the board reports, if any. */
export function drawReason(
	board: ResultContext,
): "repetition" | "no-progress" | null {
	if (board.repetition_reached) return "repetition";
	if (board.no_progress_plies >= NO_PROGRESS_DRAW_PLIES) return "no-progress";
	return null;
}

/**
 * Human-readable result that also names the draw rule when the engine says so.
 *
 * The plain [`describeResult`] stays for history/export code that only has the
 * wire string; the info panel and the game-over banner use this variant so a
 * draw reports whether it was threefold repetition or the no-progress rule.
 */
export function describeResultDetailed(
	result: string | null,
	board: ResultContext,
): string {
	if (result !== "draw") return describeResult(result);
	const reason = drawReason(board);
	if (reason === "repetition") return "Draw by threefold repetition";
	if (reason === "no-progress") return "Draw by no progress";
	return "Draw";
}

/** "+12" / "-7" / "0". */
export function formatScore(score: number): string {
	return score > 0 ? `+${score}` : String(score);
}

/**
 * Fraction of the evaluation bar occupied by Black, in [0, 100].
 *
 * `score` is the engine's material score from Black's perspective (pawn =
 * 500). `cap` is the score that fills the bar completely; Taikyoku pieces
 * range up to ~20,000, so 10,000 gives a readable bar for normal games while
 * still saturating on huge material swings.
 */
export function evalBarShare(score: number, cap = 10_000): number {
	if (!Number.isFinite(score)) return 50;
	const t = Math.max(-1, Math.min(1, score / cap));
	return 50 + t * 50;
}

/** Compact node counts: 12, 4.3k, 1.2M. */
export function formatNodes(nodes: number): string {
	if (nodes >= 1_000_000) return `${(nodes / 1_000_000).toFixed(1)}M`;
	if (nodes >= 1_000) return `${(nodes / 1_000).toFixed(1)}k`;
	return String(nodes);
}

/** Convert the material score history into chart coordinates. */
export function chartPoints(
	values: number[],
	width: number,
	height: number,
	padding = 3,
): Array<{ x: number; y: number }> {
	if (values.length === 0) return [];
	const maxAbs = Math.max(1, ...values.map((v) => Math.abs(v)));
	const usableW = Math.max(1, width - padding * 2);
	const usableH = Math.max(1, height - padding * 2);
	const step = values.length > 1 ? usableW / (values.length - 1) : 0;
	return values.map((v, i) => ({
		x: padding + i * step,
		y: padding + usableH / 2 - (v / maxAbs) * (usableH / 2),
	}));
}
