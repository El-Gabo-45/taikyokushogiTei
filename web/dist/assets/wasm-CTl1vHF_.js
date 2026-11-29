// src/api/wasm.ts
var VERSION = "wasm";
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
	function pieceInfoFromState(abbrev) {
		const board = state();
		for (const row of board.board) for (const cell of row) {
			if (cell?.piece !== abbrev) continue;
			return {
				abbrev,
				name: cell.name,
				value: cell.value,
				promotes_to: null,
				slide_directions: 0,
				jump_destinations: 0,
				has_hook: false,
				area_steps: 0,
				has_range_capture: false,
				has_igui: false,
				is_royal: cell.is_royal,
				betza: null
			};
		}
		return null;
	}
	function applyMove(from, to, promotion, mid_sq) {
		const applied = parse(engine.apply_coord(from[0], from[1], to[0], to[1], promotion, mid_sq ?? null));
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
				half_move: s.no_progress_plies,
				move_number: s.move_number,
				black_pieces: s.black_pieces,
				white_pieces: s.white_pieces,
				move_log: s.move_log,
				tsfen: s.tsfen,
				version: s.version
			};
		},
		fetchHistory: async () => {
			const s = state();
			return {
				move_log: s.move_log,
				half_move: s.no_progress_plies,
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
		sendAiMove: async (depth = 2, timeLimit = 3e4) => {
			const result = parse(engine.search(depth, timeLimit));
			if (!result.best_move) return {
				ok: false,
				error: "No legal move",
				board: state(),
				search: null
			};
			const m = result.best_move;
			return {
				...applyMove(m.from ?? [0, 0], m.to, m.promotion, m.mid_sq ?? null),
				search: {
					depth: result.depth,
					score: result.score,
					nodes: result.nodes,
					time_ms: result.time_ms,
					hashfull: result.hashfull
				}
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
			const r = parse(engine.undo_json(plies));
			return {
				ok: r.ok,
				error: r.error ?? null,
				board: r.board,
				undone_plies: r.ok ? plies : 0
			};
		},
		forward: async (plies = 1) => parse(engine.forward_json(plies)),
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
			return state();
		},
		pieceInfo: async (abbrev) => {
			const info = pieceInfoFromState(abbrev);
			if (!info) throw new Error(`Unknown piece: ${abbrev}`);
			return info;
		},
		fetchPieces: async () => {
			const s = state();
			const seen = /* @__PURE__ */ new Map();
			for (const row of s.board) for (const cell of row) if (cell && !seen.has(cell.piece)) {
				const info = pieceInfoFromState(cell.piece);
				if (info) seen.set(cell.piece, info);
			}
			return {
				count: seen.size,
				pieces: [...seen.values()]
			};
		},
		fetchEngineInfo: async () => {
			const s = state();
			return {
				name: "TaikyokuShogi WASM",
				version: VERSION,
				board_size: 36,
				num_squares: 1296,
				piece_types: 301,
				royal_piece_types: 2,
				black_pieces: s.black_pieces,
				white_pieces: s.white_pieces,
				side_to_move: s.side_to_move,
				move_number: s.move_number,
				eval_backend: engine.has_network() ? "nnue" : "hand-crafted",
				using_nnue: engine.has_network(),
				hash_mb: 0,
				default_threads: 1,
				max_threads: 1,
				search_techniques: [
					"pvs",
					"quiescence",
					"transposition_table",
					"wasm"
				]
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
			const started = performance.now();
			const nodes = engine.perft(depth);
			return {
				ok: true,
				depth,
				nodes: Number(nodes),
				time_ms: Math.round(performance.now() - started),
				tsfen: engine.tsfen()
			};
		},
		health: async () => ({
			ok: true,
			name: "TaikyokuShogi WASM",
			version: VERSION,
			board_size: 36,
			piece_types: 301
		}),
		fetchConfig: async () => ({
			version: VERSION,
			board_size: 36,
			max_body_bytes: 0,
			max_concurrent_searches: 1,
			max_sessions: 0,
			sessions: false,
			anon_policy: "auto",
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
