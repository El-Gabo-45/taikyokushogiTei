/**
 * HTTP client for the Taikyoku Shogi engine API.
 *
 * Every method returns fresh data from the Rust backend. Responses are
 * validated at runtime against the schemas in ./schemas before they reach
 * the UI. Errors carry the HTTP status and the server's JSON `error`
 * message when available, so the UI can show *why* something failed
 * (illegal move, unknown piece, 409, malformed payload…).
 */

import type { ZodType } from "zod";
import type {
	BoardState,
	EngineInfo,
	EvalInfo,
	HealthInfo,
	HistoryInfo,
	LegalMovesResponse,
	MoveData,
	MoveResponse,
	NavigateResponse,
	PerftInfo,
	PieceInfo,
	PieceListResponse,
	PositionInfo,
	RepetitionInfo,
	SaveInfo,
	SearchResponse,
	SearchStats,
	StatusInfo,
	UndoResponse,
} from "../types/board";
import type { GpuResponse, LogsResponse, ServerConfig } from "./schemas";
import {
	boardStateSchema,
	configSchema,
	engineInfoSchema,
	evalInfoSchema,
	gpuResponseSchema,
	healthInfoSchema,
	historyInfoSchema,
	legalMovesSchema,
	logsResponseSchema,
	moveListSchema,
	moveResponseSchema,
	navigateSchema,
	newGameSchema,
	perftInfoSchema,
	pieceInfoSchema,
	pieceListSchema,
	positionInfoSchema,
	repetitionInfoSchema,
	saveInfoSchema,
	searchResponseSchema,
	statusInfoSchema,
	undoResponseSchema,
} from "./schemas";

const BASE = "";

/**
 * Hard timeout for every API request. The server clamps search time to
 * `MAX_TIME_MS`, but a hung process or a proxy that drops the response would
 * otherwise leave `fetch` pending forever. `AbortController` gives the UI a
 * deterministic failure instead. Exported so tests can assert the behaviour.
 */
export const REQUEST_TIMEOUT_MS = 60_000;

export class ApiError extends Error {
	readonly status: number;

	constructor(message: string, status: number) {
		super(message);
		this.name = "ApiError";
		this.status = status;
	}
}

/**
 * Per-tab session id sent as `X-Session-Id`. Shared-mode servers ignore it;
 * a server started with `--sessions`/`TAIKYOKU_SESSIONS=1` uses it to give
 * every visitor (browser tab) an isolated game. See docs/WEB.md.
 *
 * `sessionStorage` is deliberately used (not localStorage): two tabs of the
 * same browser are two separate games. Ids are restricted to
 * [A-Za-z0-9_-], the charset the server accepts.
 */
function sessionId(): string {
	const store = typeof sessionStorage !== "undefined" ? sessionStorage : null;
	if (!store) return "anonymous";
	let id = store.getItem("taikyoku_session");
	if (!id) {
		id =
			globalThis.crypto?.randomUUID?.() ??
			`t-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
		store.setItem("taikyoku_session", id);
	}
	return id;
}

/**
 * Optional transport override. The legacy Android app routes these calls
 * through its JNI bridge; browsers and Tauri leave it `null` and use `fetch`.
 */
export type FetchTransport = (
	input: string,
	init?: RequestInit,
) => Promise<Response>;

let fetchTransport: FetchTransport | null = null;

/** Replace the HTTP transport for every client call (`null` restores `fetch`). */
export function setFetchTransport(transport: FetchTransport | null): void {
	fetchTransport = transport;
}

async function request<T>(
	path: string,
	schema: ZodType<T>,
	init?: RequestInit,
): Promise<T> {
	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
	const doFetch: FetchTransport =
		fetchTransport ?? ((input, options) => fetch(input, options));

	try {
		const res = await doFetch(`${BASE}${path}`, {
			headers: {
				Accept: "application/json",
				"X-Session-Id": sessionId(),
				...(init?.body ? { "Content-Type": "application/json" } : {}),
			},
			...init,
			signal: controller.signal,
		});

		let payload: unknown = null;
		const text = await res.text();
		if (text) {
			try {
				payload = JSON.parse(text);
			} catch {
				// Non-JSON response (e.g. proxy error page).
				payload = null;
			}
		}

		if (!res.ok) {
			const message =
				(payload as { error?: string } | null)?.error ??
				`HTTP ${res.status} ${res.statusText} (${path})`;
			throw new ApiError(message, res.status);
		}

		const parsed = schema.safeParse(payload);
		if (!parsed.success) {
			const issue = parsed.error.issues[0];
			const where =
				issue && issue.path.length > 0 ? ` at "${issue.path.join(".")}"` : "";
			const more =
				parsed.error.issues.length > 1
					? ` (+${parsed.error.issues.length - 1} more)`
					: "";
			throw new ApiError(
				`Invalid response from ${path}: ${issue?.message ?? "validation failed"}${where}${more}`,
				res.status,
			);
		}
		return parsed.data;
	} catch (err) {
		if (
			controller.signal.aborted &&
			err instanceof DOMException &&
			err.name === "AbortError"
		) {
			throw new ApiError(
				`Request to ${path} timed out after ${REQUEST_TIMEOUT_MS} ms`,
				408, // 408 Request Timeout
			);
		}
		throw err;
	} finally {
		clearTimeout(timer);
	}
}

export interface ApiBackend {
	fetchState: typeof fetchState;
	fetchStatus: typeof fetchStatus;
	fetchRepetition: typeof fetchRepetition;
	fetchHistory: typeof fetchHistory;
	fetchMoves: typeof fetchMoves;
	fetchLegalMoves: typeof fetchLegalMoves;
	newGame: typeof newGame;
	sendMove: typeof sendMove;
	sendAiMove: typeof sendAiMove;
	analyze: typeof analyze;
	undo: typeof undo;
	forward: typeof forward;
	gotoPly: typeof gotoPly;
	fetchPosition: typeof fetchPosition;
	setPosition: typeof setPosition;
	saveGame: typeof saveGame;
	loadGame: typeof loadGame;
	pieceInfo: typeof pieceInfo;
	fetchPieces: typeof fetchPieces;
	fetchEngineInfo: typeof fetchEngineInfo;
	fetchEval: typeof fetchEval;
	fetchPerft: typeof fetchPerft;
	health: typeof health;
	fetchConfig: typeof fetchConfig;
	fetchGpu: typeof fetchGpu;
	fetchLogs: typeof fetchLogs;
}

let activeBackend: ApiBackend | null = null;

/** Switch the whole UI to another backend (e.g. the in-browser WASM engine). */
export function setApiBackend(backend: ApiBackend | null): void {
	activeBackend = backend;
}

export function usesWasmBackend(): boolean {
	return activeBackend !== null;
}

const get = <T>(path: string, schema: ZodType<T>) => request(path, schema);
const post = <T>(path: string, schema: ZodType<T>, body?: unknown) =>
	request(
		path,
		schema,
		body === undefined
			? { method: "POST" }
			: { method: "POST", body: JSON.stringify(body) },
	);

// ── Game state ─────────────────────────────────────────────────────

/** Fetch the full board state. */
export function fetchState(): Promise<BoardState> {
	if (activeBackend) return activeBackend.fetchState();
	return get("/api/state", boardStateSchema);
}

/** Compact status summary. */
export function fetchStatus(): Promise<StatusInfo> {
	if (activeBackend) return activeBackend.fetchStatus();
	return get("/api/status", statusInfoSchema);
}

/** Repetition info for the current position (`GET /api/repetition`). */
export async function fetchRepetition(): Promise<RepetitionInfo> {
	if (activeBackend) return activeBackend.fetchRepetition();
	return get("/api/repetition", repetitionInfoSchema);
}

/** Move log + score history. */
export function fetchHistory(): Promise<HistoryInfo> {
	if (activeBackend) return activeBackend.fetchHistory();
	return get("/api/history", historyInfoSchema);
}

/** Legal moves for the piece on `(r, c)`. */
export function fetchMoves(
	r: number,
	c: number,
): Promise<{ moves: MoveData[]; from: [number, number] }> {
	if (activeBackend) return activeBackend.fetchMoves(r, c);
	return get(`/api/moves?r=${r}&c=${c}`, moveListSchema);
}

/** Every legal move of the side to move. */
export function fetchLegalMoves(): Promise<LegalMovesResponse> {
	if (activeBackend) return activeBackend.fetchLegalMoves();
	return get("/api/legal-moves", legalMovesSchema);
}

/** Start a new game. */
export function newGame(): Promise<{ ok: boolean; version: number }> {
	if (activeBackend) return activeBackend.newGame();
	return post("/api/new-game", newGameSchema);
}

/** Apply a human move. */
export function sendMove(
	from: [number, number],
	to: [number, number],
	promotion = false,
	mid_sq?: number | null,
): Promise<MoveResponse> {
	if (activeBackend) return activeBackend.sendMove(from, to, promotion, mid_sq);
	return post("/api/move", moveResponseSchema, {
		from,
		to,
		promotion,
		mid_sq: mid_sq ?? null,
	});
}

/** Ask the AI to search and apply a move. `depth = 0` means random. */
export function sendAiMove(
	depth = 3,
	timeLimit = 30_000,
): Promise<MoveResponse> {
	if (activeBackend) return activeBackend.sendAiMove(depth, timeLimit);
	return post("/api/ai-move", moveResponseSchema, {
		depth,
		time_limit: timeLimit,
	});
}

/** Analysis search — does not mutate the board. */
export function analyze(
	depth = 2,
	timeLimit = 10_000,
): Promise<SearchResponse> {
	if (activeBackend) return activeBackend.analyze(depth, timeLimit);
	return post("/api/search", searchResponseSchema, {
		depth,
		time_limit: timeLimit,
	});
}

/** Undo the last `plies` moves (default 1). */
export function undo(plies = 1): Promise<UndoResponse> {
	if (activeBackend) return activeBackend.undo(plies);
	return post("/api/undo", undoResponseSchema, { plies });
}

/** Redo previously undone plies during review. */
export function forward(plies = 1): Promise<NavigateResponse> {
	if (activeBackend) return activeBackend.forward(plies);
	return post("/api/forward", navigateSchema, { plies });
}

/** Jump to an absolute ply from the start of the game. */
export function gotoPly(ply: number): Promise<NavigateResponse> {
	if (activeBackend) return activeBackend.gotoPly(ply);
	return post("/api/goto", navigateSchema, { ply });
}

// ── Position / persistence ────────────────────────────────────────

export function fetchPosition(): Promise<PositionInfo> {
	if (activeBackend) return activeBackend.fetchPosition();
	return get("/api/position", positionInfoSchema);
}

/** Install a position from TSFEN. */
export function setPosition(tsfen: string): Promise<BoardState> {
	if (activeBackend) return activeBackend.setPosition(tsfen);
	return post("/api/position", boardStateSchema, { tsfen });
}

export function saveGame(): Promise<SaveInfo> {
	if (activeBackend) return activeBackend.saveGame();
	return get("/api/save", saveInfoSchema);
}

export function loadGame(tsfen: string): Promise<BoardState> {
	if (activeBackend) return activeBackend.loadGame(tsfen);
	return post("/api/load", boardStateSchema, { tsfen });
}

// ── Engine information ────────────────────────────────────────────

/** Piece database entry by abbreviation; throws `ApiError` 404 when unknown. */
export function pieceInfo(abbrev: string): Promise<PieceInfo> {
	if (activeBackend) return activeBackend.pieceInfo(abbrev);
	return get(`/api/piece-info/${encodeURIComponent(abbrev)}`, pieceInfoSchema);
}

/** Full piece database (301 piece types). */
export function fetchPieces(): Promise<PieceListResponse> {
	if (activeBackend) return activeBackend.fetchPieces();
	return get("/api/pieces", pieceListSchema);
}

/** Engine metadata: sizes, backend, hash size, search techniques. */
export function fetchEngineInfo(): Promise<EngineInfo> {
	if (activeBackend) return activeBackend.fetchEngineInfo();
	return get("/api/engine-info", engineInfoSchema);
}

/** Static evaluation and material balance. */
export function fetchEval(): Promise<EvalInfo> {
	if (activeBackend) return activeBackend.fetchEval();
	return get("/api/evaluate", evalInfoSchema);
}

/** Legal-move node count to a bounded depth (perft verification). */
export function fetchPerft(depth = 2): Promise<PerftInfo> {
	if (activeBackend) return activeBackend.fetchPerft(depth);
	return get(`/api/perft?depth=${depth}`, perftInfoSchema);
}

/** Liveness probe / server discovery. */
export function health(): Promise<HealthInfo> {
	if (activeBackend) return activeBackend.health();
	return get("/api/health", healthInfoSchema);
}

/** Public runtime limits, so the UI never hard-codes them. */
export function fetchConfig(): Promise<ServerConfig> {
	if (activeBackend) return activeBackend.fetchConfig();
	return get("/api/config", configSchema);
}

/** GPU/graphics adapters visible to the server (Vulkan/Metal/DX12/GL). */
export function fetchGpu(): Promise<GpuResponse> {
	if (activeBackend) return activeBackend.fetchGpu();
	return get("/api/gpu", gpuResponseSchema);
}

/** Most recent structured log entries (newest last). */
export function fetchLogs(limit = 50): Promise<LogsResponse> {
	if (activeBackend) return activeBackend.fetchLogs(limit);
	return get(`/api/logs?limit=${limit}`, logsResponseSchema);
}

export type { SearchStats };
