import { n as ApiError, t as pieces_default } from "./index-C8ITTMZn.js";
// src/api/wasm.ts
/**
* In-browser backend for the web UI.
*
* Implements the same surface as the HTTP client but drives `WasmEngine`
* directly, so `index.html` works unchanged on GitHub Pages with no server.
* Select it with `?engine=wasm`, or automatically when /api/health is absent.
*/
/** Same 301-type database as GET /api/pieces, generated from the Rust core. */
var PIECES = pieces_default;
/** Mirrors the server's engine-info list so the Engine panel matches. */
var TECHNIQUES = [
	"razoring",
	"reverse_futility",
	"futility",
	"null_move_pruning",
	"static_eval_prune",
	"transposition_table",
	"killer_moves",
	"history_heuristic",
	"counter_moves",
	"internal_iterative_deepening",
	"late_move_reductions",
	"late_move_pruning",
	"capture_beam",
	"hash_move_extension",
	"quiescence"
];
function parse(text) {
	return JSON.parse(text);
}
async function createWasmBackend() {
	const module = await import(
		/* @vite-ignore */
		new URL("wasm/taikyokushogi.js", document.baseURI).href
);
	await module.default();
	const engine = new module.WasmEngine();
	let nnueBytes = null;
	const state = () => parse(engine.state_json());
	const legal = () => parse(engine.legal_moves_json()).moves;
	function pieceInfo(abbrev) {
		return PIECES.pieces.find((p) => p.abbrev === abbrev);
	}
	function applyMove(from, to, promotion, mid_sq) {
		let applied;
		try {
			applied = parse(engine.apply_coord(from[0], from[1], to[0], to[1], promotion, mid_sq ?? null));
		} catch {
			return {
				ok: false,
				error: "Illegal move",
				board: state(),
				last_move: null,
				search: null
			};
		}
		return {
			ok: applied.ok,
			error: applied.error ?? null,
			board: applied.board,
			last_move: applied.ok ? {
				from,
				to
			} : null,
			search: null
		};
	}
	globalThis.__taikyokuWasmNet = (b) => {
		nnueBytes = b;
		engine.load_network(b);
	};
	return {
		fetchState: async () => state(),
		fetchStatus: async () => {
			const s = state();
			return {
				game_over: s.game_over,
				result: s.game_result,
				half_move: s.half_move,
				move_number: s.move_number,
				black_pieces: s.black_pieces,
				white_pieces: s.white_pieces,
				move_log: s.move_log,
				tsfen: s.tsfen,
				version: s.version,
				repetition_count: s.repetition_count,
				repetition_limit: s.repetition_limit,
				repetition_reached: s.repetition_reached
			};
		},
		fetchRepetition: async () => {
			const r = parse(engine.repetition_json());
			return {
				repetition_count: r.repetition_count,
				repetition_limit: r.repetition_limit,
				repetition_reached: r.repetition_reached,
				tsfen: r.tsfen,
				side_to_move: r.side_to_move
			};
		},
		fetchHistory: async () => {
			const s = state();
			return {
				move_log: s.move_log,
				half_move: s.half_move,
				game_over: s.game_over,
				score_history: s.score_history
			};
		},
		fetchMoves: async (r, c) => ({
			moves: legal().filter((m) => m.from?.[0] === r && m.from?.[1] === c),
			from: [r, c]
		}),
		fetchLegalMoves: async () => {
			const s = state();
			const moves = legal();
			return {
				moves,
				count: moves.length,
				side_to_move: s.side_to_move,
				game_over: s.game_over
			};
		},
		newGame: async () => {
			engine.reset();
			if (nnueBytes) engine.load_network(nnueBytes);
			return {
				ok: true,
				version: state().version
			};
		},
		sendMove: async (from, to, promotion = false, mid_sq = null) => applyMove(from, to, promotion, mid_sq),
		sendAiMove: async (depth = 3, timeLimit = 3e4) => {
			const result = parse(engine.search(depth, timeLimit));
			if (!result.best_move) return {
				ok: false,
				error: "No legal moves",
				board: state(),
				search: null
			};
			const m = result.best_move;
			const applied = applyMove(m.from ?? [0, 0], m.to, m.promotion, m.mid_sq ?? null);
			return {
				...applied,
				search: applied.ok ? {
					depth: result.depth,
					score: result.score,
					nodes: result.nodes,
					time_ms: result.time_ms,
					hashfull: result.hashfull
				} : null
			};
		},
		analyze: async (depth = 2, timeLimit = 1e4) => {
			const r = parse(engine.search(depth, timeLimit));
			return {
				ok: r.ok,
				best_move: r.best_move,
				score: r.score,
				nodes: r.nodes,
				time_ms: r.time_ms,
				hashfull: r.hashfull,
				depth: r.depth,
				pv: r.pv ?? [],
				root_moves: r.root_moves ?? [],
				tsfen: r.tsfen
			};
		},
		undo: async (plies = 1) => {
			const before = state().move_log.length;
			const r = parse(engine.undo_json(plies));
			return {
				ok: r.ok,
				error: r.error ?? null,
				board: r.board,
				undone_plies: r.ok ? Math.max(0, before - r.board.move_log.length) : 0
			};
		},
		forward: async (plies = 1) => {
			const before = state().move_log.length;
			const r = parse(engine.forward_json(plies));
			const moved = r.board.move_log.length > before;
			return {
				...r,
				ok: r.ok && (moved || r.timeline_len <= r.board.move_log.length),
				error: moved ? r.error : r.error ?? "Nothing to redo"
			};
		},
		gotoPly: async (ply) => parse(engine.goto_json(ply)),
		fetchPosition: async () => {
			const s = state();
			return {
				tsfen: s.tsfen,
				side_to_move: s.side_to_move,
				move_number: s.move_number
			};
		},
		setPosition: async (tsfen) => {
			engine.set_position(tsfen);
			if (nnueBytes) engine.load_network(nnueBytes);
			return state();
		},
		saveGame: async () => {
			const s = state();
			return {
				ok: true,
				tsfen: s.tsfen,
				move_log: s.move_log,
				version: s.version
			};
		},
		loadGame: async (tsfen) => {
			engine.set_position(tsfen);
			if (nnueBytes) engine.load_network(nnueBytes);
			return state();
		},
		pieceInfo: async (abbrev) => {
			const info = pieceInfo(abbrev);
			if (!info) throw new ApiError(`Unknown piece: ${abbrev}`, 404);
			return info;
		},
		fetchPieces: async () => PIECES,
		fetchEngineInfo: async () => {
			const s = state();
			return {
				name: "taikyokushogi",
				version: engine.engineVersion(),
				board_size: 36,
				num_squares: 1296,
				piece_types: PIECES.count,
				royal_piece_types: PIECES.pieces.filter((p) => p.is_royal).length,
				black_pieces: s.black_pieces,
				white_pieces: s.white_pieces,
				side_to_move: s.side_to_move,
				move_number: s.move_number,
				eval_backend: engine.has_network() ? "nnue" : "hand-crafted",
				using_nnue: engine.has_network(),
				hash_mb: engine.hashMb(),
				default_threads: 1,
				max_threads: 1,
				search_techniques: [...TECHNIQUES]
			};
		},
		fetchEval: async () => {
			const s = state();
			return {
				eval_score: s.eval_score,
				material_score: s.material_score,
				black_pieces: s.black_pieces,
				white_pieces: s.white_pieces,
				side_to_move: s.side_to_move
			};
		},
		fetchPerft: async (depth = 2) => {
			if (depth === 0) throw new ApiError("depth must be at least 1", 400);
			const clamped = Math.min(4, depth);
			const started = performance.now();
			const nodes = engine.perft(clamped);
			return {
				ok: true,
				depth: clamped,
				nodes: Number(nodes),
				time_ms: Math.round(performance.now() - started),
				tsfen: engine.tsfen()
			};
		},
		health: async () => ({
			ok: true,
			name: "taikyokushogi",
			version: engine.engineVersion(),
			board_size: 36,
			piece_types: PIECES.count
		}),
		fetchConfig: async () => ({
			version: engine.engineVersion(),
			board_size: 36,
			max_body_bytes: 0,
			max_concurrent_searches: 1,
			max_sessions: 0,
			sessions: false,
			anon_policy: "shared",
			log_capacity: 0,
			log_file_enabled: false
		}),
		fetchGpu: async () => ({
			detect_enabled: false,
			adapters: [],
			report: "GPU detection is native-only; WASM uses the CPU search core."
		}),
		fetchLogs: async (limit = 50) => {
			return {
				total: 0,
				returned: 0,
				entries: []
			};
		}
	};
}
/** Load a raw TKN1 network image into the WASM engine (optional). */
async function wasmLoadNetwork(bytes) {
	const loader = globalThis.__taikyokuWasmNet;
	loader?.(bytes);
}
export { createWasmBackend, wasmLoadNetwork };
