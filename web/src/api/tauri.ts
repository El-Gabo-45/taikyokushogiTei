import type { ZodType } from "zod";
import { type ApiBackend, ApiError } from "./client";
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

type TauriInternals = {
	invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown>;
};

function nativeInvoke(
	command: string,
	args: Record<string, unknown>,
): Promise<unknown> {
	const global = window as unknown as {
		__TAURI_INTERNALS__?: TauriInternals;
		__TAURI__?: { core?: TauriInternals };
	};
	if (global.__TAURI_INTERNALS__?.invoke) {
		return global.__TAURI_INTERNALS__.invoke(command, args);
	}
	if (global.__TAURI__?.core?.invoke) {
		return global.__TAURI__.core.invoke(command, args);
	}
	throw new Error("Tauri runtime bridge is unavailable");
}

async function call<T>(
	method: string,
	path: string,
	schema: ZodType<T>,
	body?: unknown,
): Promise<T> {
	let payload: unknown;
	try {
		payload = await nativeInvoke("api_request", {
			method,
			path,
			body: body ?? null,
		});
	} catch (error) {
		throw new ApiError(String(error), 500);
	}
	const parsed = schema.safeParse(payload);
	if (!parsed.success) {
		const issue = parsed.error.issues[0];
		throw new ApiError(
			`Invalid native response from ${path}: ${issue?.message ?? "invalid payload"}`,
			500,
		);
	}
	return parsed.data;
}

const get = <T>(path: string, schema: ZodType<T>) => call("GET", path, schema);
const post = <T>(path: string, schema: ZodType<T>, body: unknown) =>
	call("POST", path, schema, body);

export function createTauriBackend(): ApiBackend {
	return {
		fetchState: () => get("/api/state", boardStateSchema),
		fetchStatus: () => get("/api/status", statusInfoSchema),
		fetchRepetition: () => get("/api/repetition", repetitionInfoSchema),
		fetchHistory: () => get("/api/history", historyInfoSchema),
		fetchMoves: (r, c) => get(`/api/moves?r=${r}&c=${c}`, moveListSchema),
		fetchLegalMoves: () => get("/api/legal-moves", legalMovesSchema),
		newGame: () => post("/api/new-game", newGameSchema, undefined),
		sendMove: (from, to, promotion = false, mid_sq) =>
			post("/api/move", moveResponseSchema, {
				from,
				to,
				promotion,
				mid_sq: mid_sq ?? null,
			}),
		sendAiMove: (depth = 3, timeLimit = 30_000) =>
			post("/api/ai-move", moveResponseSchema, {
				depth,
				time_limit: timeLimit,
			}),
		analyze: (depth = 2, timeLimit = 10_000) =>
			post("/api/search", searchResponseSchema, {
				depth,
				time_limit: timeLimit,
			}),
		undo: (plies = 1) => post("/api/undo", undoResponseSchema, { plies }),
		forward: (plies = 1) => post("/api/forward", navigateSchema, { plies }),
		gotoPly: (ply) => post("/api/goto", navigateSchema, { ply }),
		fetchPosition: () => get("/api/position", positionInfoSchema),
		setPosition: (tsfen) => post("/api/position", boardStateSchema, { tsfen }),
		saveGame: () => get("/api/save", saveInfoSchema),
		loadGame: (tsfen) => post("/api/load", boardStateSchema, { tsfen }),
		pieceInfo: (abbrev) =>
			get(`/api/piece-info/${encodeURIComponent(abbrev)}`, pieceInfoSchema),
		fetchPieces: () => get("/api/pieces", pieceListSchema),
		fetchEngineInfo: () => get("/api/engine-info", engineInfoSchema),
		fetchEval: () => get("/api/evaluate", evalInfoSchema),
		fetchPerft: (depth = 2) =>
			get(`/api/perft?depth=${depth}`, perftInfoSchema),
		health: () => get("/api/health", healthInfoSchema),
		fetchConfig: () => get("/api/config", configSchema),
		fetchGpu: () => get("/api/gpu", gpuResponseSchema),
		fetchLogs: (limit = 50) =>
			get(`/api/logs?limit=${limit}`, logsResponseSchema),
	};
}
