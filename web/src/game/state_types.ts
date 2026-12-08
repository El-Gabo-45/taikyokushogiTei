import type { CellData, MoveData, PieceInfo, Square } from "../types/board";

export type Mode =
	| "human_vs_random"
	| "human_vs_ai"
	| "random_vs_random"
	| "ai_vs_ai";
/** Per-side driver used when the Players panel overrides the quick modes. */
export type ControllerKind = "human" | "ai" | "random";

export type Listener = () => void;

/** Runtime settings that affect AI auto-play behaviour and board display. */
export interface Settings {
	mode: Mode;
	humanColor: 0 | 1;
	aiDepth: number;
	/** Show kanji (Japanese) piece symbols instead of English abbreviations. */
	useKanji: boolean;
	/** Rotate the board 180° (Black at the top). */
	flip: boolean;
	/** Canvas scale factor (0.7 – 1.8). */
	zoom: number;
	/** Whether the AI loop keeps playing automatically. */
	autoPlay: boolean;
	/** Show the material/evaluation bar under the board (Chess.com style). */
	showEvalBar: boolean;
	/** Show legal-move markers on the board. */
	showLegal: boolean;
	/** Show file/rank coordinates around the board. */
	showCoords: boolean;
	/** Active theme id (built-in or imported). */
	theme: string;
	/** Drag a piece to one of its legal destinations instead of click-click. */
	dragMove: boolean;
	/** Which side of the board the vertical evaluation bar sits on. */
	evalSide: "right" | "left";
	/** Optional per-side drivers (Black, White). */
	controllers: [ControllerKind, ControllerKind];
	/** Search depth used by each side's AI controller. */
	controllerDepth: [number, number];
	/** True once the user has touched the Players panel. */
	useControllers: boolean;
}

/** Preferences persisted between sessions. */
export type Prefs = Pick<
	Settings,
	| "useKanji"
	| "flip"
	| "zoom"
	| "showEvalBar"
	| "showLegal"
	| "showCoords"
	| "theme"
	| "dragMove"
	| "evalSide"
	| "controllers"
	| "controllerDepth"
	| "useControllers"
>;

export const PREFS_KEY = "taikyokushogi.prefs.v1";
export const GAMES_KEY = "taikyokushogi.games.v1";
export const THEMES_KEY = "taikyokushogi.themes.v1";

export interface Inspection {
	square: Square;
	piece: CellData;
	info: PieceInfo | null;
}

/** A TSFEN position saved in the browser's local game library. */
export interface SavedGame {
	name: string;
	tsfen: string;
	savedAt: number;
}

/** On-board promotion choice: destination vs. an adjacent "stay unpromoted" square. */
export interface PromotionChoice {
	target: Square;
	promoted: MoveData[];
	plain: MoveData[];
	decline: Square | null;
}

export interface GameMessage {
	text: string;
	kind: "info" | "success" | "error";
}

export const AI_DELAY_MS = 120;

export const sleep = (ms: number) =>
	new Promise<void>((resolve) => setTimeout(resolve, ms));

/** Remove duplicate moves (same endpoints/promotion/mid-square) from a list. */
export function dedupeMoves(moves: MoveData[]): MoveData[] {
	const seen = new Set<string>();
	return moves.filter((m) => {
		const from = m.from ?? [0, 0];
		const key = `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}:${m.promotion}:${m.mid_sq ?? ""}`;
		if (seen.has(key)) return false;
		seen.add(key);
		return true;
	});
}

export function errorText(err: unknown): string {
	if (err instanceof Error) return err.message;
	return String(err);
}
