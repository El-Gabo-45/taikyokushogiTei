import { C as statusInfoSchema, S as searchResponseSchema, _ as pieceInfoSchema, a as engineInfoSchema, b as repetitionInfoSchema, c as healthInfoSchema, d as logsResponseSchema, f as moveListSchema, g as perftInfoSchema, h as newGameSchema, i as configSchema, l as historyInfoSchema, m as navigateSchema, n as ApiError, o as evalInfoSchema, p as moveResponseSchema, r as boardStateSchema, s as gpuResponseSchema, u as legalMovesSchema, v as pieceListSchema, w as undoResponseSchema, x as saveInfoSchema, y as positionInfoSchema } from "./index-Cwhd5v_9.js";
// src/api/tauri.ts
function nativeInvoke(command, args) {
	const global = window;
	if (global.__TAURI_INTERNALS__?.invoke) return global.__TAURI_INTERNALS__.invoke(command, args);
	if (global.__TAURI__?.core?.invoke) return global.__TAURI__.core.invoke(command, args);
	throw new Error("Tauri runtime bridge is unavailable");
}
async function call(method, path, schema, body) {
	let payload;
	try {
		payload = await nativeInvoke("api_request", {
			method,
			path,
			body: body ?? null
		});
	} catch (error) {
		throw new ApiError(String(error), 500);
	}
	const parsed = schema.safeParse(payload);
	if (!parsed.success) {
		const issue = parsed.error.issues[0];
		throw new ApiError(`Invalid native response from ${path}: ${issue?.message ?? "invalid payload"}`, 500);
	}
	return parsed.data;
}
var get = (path, schema) => call("GET", path, schema);
var post = (path, schema, body) => call("POST", path, schema, body);
function createTauriBackend() {
	return {
		fetchState: () => get("/api/state", boardStateSchema),
		fetchStatus: () => get("/api/status", statusInfoSchema),
		fetchRepetition: () => get("/api/repetition", repetitionInfoSchema),
		fetchHistory: () => get("/api/history", historyInfoSchema),
		fetchMoves: (r, c) => get(`/api/moves?r=${r}&c=${c}`, moveListSchema),
		fetchLegalMoves: () => get("/api/legal-moves", legalMovesSchema),
		newGame: () => post("/api/new-game", newGameSchema, void 0),
		sendMove: (from, to, promotion = false, mid_sq) => post("/api/move", moveResponseSchema, {
			from,
			to,
			promotion,
			mid_sq: mid_sq ?? null
		}),
		sendAiMove: (depth = 3, timeLimit = 3e4) => post("/api/ai-move", moveResponseSchema, {
			depth,
			time_limit: timeLimit
		}),
		analyze: (depth = 2, timeLimit = 1e4) => post("/api/search", searchResponseSchema, {
			depth,
			time_limit: timeLimit
		}),
		undo: (plies = 1) => post("/api/undo", undoResponseSchema, { plies }),
		forward: (plies = 1) => post("/api/forward", navigateSchema, { plies }),
		gotoPly: (ply) => post("/api/goto", navigateSchema, { ply }),
		fetchPosition: () => get("/api/position", positionInfoSchema),
		setPosition: (tsfen) => post("/api/position", boardStateSchema, { tsfen }),
		saveGame: () => get("/api/save", saveInfoSchema),
		loadGame: (tsfen) => post("/api/load", boardStateSchema, { tsfen }),
		pieceInfo: (abbrev) => get(`/api/piece-info/${encodeURIComponent(abbrev)}`, pieceInfoSchema),
		fetchPieces: () => get("/api/pieces", pieceListSchema),
		fetchEngineInfo: () => get("/api/engine-info", engineInfoSchema),
		fetchEval: () => get("/api/evaluate", evalInfoSchema),
		fetchPerft: (depth = 2) => get(`/api/perft?depth=${depth}`, perftInfoSchema),
		health: () => get("/api/health", healthInfoSchema),
		fetchConfig: () => get("/api/config", configSchema),
		fetchGpu: () => get("/api/gpu", gpuResponseSchema),
		fetchLogs: (limit = 50) => get(`/api/logs?limit=${limit}`, logsResponseSchema)
	};
}
export { createTauriBackend };
