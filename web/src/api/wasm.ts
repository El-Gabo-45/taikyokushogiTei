/**
 * In-browser backend for the web UI.
 *
 * Implements the same surface as the HTTP client but drives `WasmEngine`
 * directly, so `index.html` works unchanged on GitHub Pages with no server.
 * Select it with `?engine=wasm`, or automatically when /api/health is absent.
 */

import { ApiError, type ApiBackend } from './client';
import piecesDb from '../data/pieces.json';
import type {
  BoardState,
  EngineInfo,
  EvalInfo,
  HistoryInfo,
  LegalMovesResponse,
  MoveData,
  MoveResponse,
  NavigateResponse,
  PieceInfo,
  PieceListResponse,
  PerftInfo,
  PositionInfo,
  SaveInfo,
  SearchResponse,
  StatusInfo,
  UndoResponse,
} from '../types/board';
import type { GpuResponse, LogsResponse, ServerConfig } from './schemas';

interface WasmEngineApi {
  state_json(): string;
  tsfen(): string;
  set_position(tsfen: string): void;
  reset(): void;
  legal_moves_json(): string;
  apply_coord(
    fr: number,
    fc: number,
    tr: number,
    tc: number,
    promotion: boolean,
    mid_sq?: number | null,
  ): string;
  undo_json(plies: number): string;
  forward_json(plies: number): string;
  goto_json(ply: number): string;
  evaluate(): number;
  perft(depth: number): bigint;
  search(depth: number, timeMs: number): string;
  has_network(): boolean;
  load_network(bytes: Uint8Array): void;
  clear_network(): void;
  engineVersion(): string;
  hashMb(): number;
}

/** Same 301-type database as GET /api/pieces, generated from the Rust core. */
const PIECES = piecesDb as unknown as PieceListResponse;

/** Mirrors the server's engine-info list so the Engine panel matches. */
const TECHNIQUES = [
  'razoring',
  'reverse_futility',
  'futility',
  'null_move_pruning',
  'static_eval_prune',
  'transposition_table',
  'killer_moves',
  'history_heuristic',
  'counter_moves',
  'internal_iterative_deepening',
  'late_move_reductions',
  'late_move_pruning',
  'capture_beam',
  'hash_move_extension',
  'quiescence',
];

interface WasmModule {
  default: () => Promise<void>;
  WasmEngine: new () => WasmEngineApi;
}

interface SearchJson {
  ok: boolean;
  best_move: MoveData | null;
  score: number;
  nodes: number;
  time_ms: number;
  depth: number;
  hashfull: number;
  pv: MoveData[];
  root_moves: { mv: MoveData; score: number }[];
  tsfen: string;
}

interface ApplyJson {
  ok: boolean;
  error: string | null;
  board: BoardState;
}

interface NavigateJson {
  ok: boolean;
  error: string | null;
  board: BoardState;
  ply: number;
  timeline_len: number;
}

function parse<T>(text: string): T {
  return JSON.parse(text) as T;
}

export async function createWasmBackend(): Promise<ApiBackend> {
  const url = new URL('wasm/taikyokushogi.js', document.baseURI).href;
  const module = (await import(/* @vite-ignore */ url)) as unknown as WasmModule;
  await module.default();
  const engine = new module.WasmEngine();
  let nnueBytes: Uint8Array | null = null;

  const state = (): BoardState => parse<BoardState>(engine.state_json());
  const legal = (): MoveData[] =>
    parse<LegalMovesResponse>(engine.legal_moves_json()).moves;

  function pieceInfo(abbrev: string): PieceInfo | undefined {
    return PIECES.pieces.find((p) => p.abbrev === abbrev);
  }

  function applyMove(
    from: [number, number],
    to: [number, number],
    promotion: boolean,
    mid_sq?: number | null,
  ): MoveResponse {
    let applied: ApplyJson;
    try {
      applied = parse<ApplyJson>(
        engine.apply_coord(from[0], from[1], to[0], to[1], promotion, mid_sq ?? null),
      );
    } catch {
      // wasm-bindgen throws debug strings ("Illegal", "Ambiguous"…). The HTTP
      // API returns a plain "Illegal move" for the same failed click.
      return { ok: false, error: 'Illegal move', board: state(), last_move: null, search: null };
    }
    return {
      ok: applied.ok,
      error: applied.error ?? null,
      board: applied.board,
      last_move: applied.ok ? { from, to } : null,
      search: null,
    };
  }

  (globalThis as { __taikyokuWasmNet?: (b: Uint8Array) => void }).__taikyokuWasmNet = (b) => {
    nnueBytes = b;
    engine.load_network(b);
  };

  const backend: ApiBackend = {
    fetchState: async () => state(),

    fetchStatus: async (): Promise<StatusInfo> => {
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
        version: s.version,
      };
    },

    fetchHistory: async (): Promise<HistoryInfo> => {
      const s = state();
      return {
        move_log: s.move_log,
        half_move: s.no_progress_plies,
        game_over: s.game_over,
        score_history: s.score_history,
      };
    },

    fetchMoves: async (r, c) => ({
      moves: legal().filter((m) => m.from?.[0] === r && m.from?.[1] === c),
      from: [r, c],
    }),

    fetchLegalMoves: async (): Promise<LegalMovesResponse> => {
      const s = state();
      const moves = legal();
      return {
        moves,
        count: moves.length,
        side_to_move: s.side_to_move,
        game_over: s.game_over,
      };
    },

    newGame: async () => {
      engine.reset();
      if (nnueBytes) engine.load_network(nnueBytes);
      return { ok: true, version: state().version };
    },

    sendMove: async (from, to, promotion = false, mid_sq = null) =>
      applyMove(from, to, promotion, mid_sq),

    sendAiMove: async (depth = 2, timeLimit = 30_000) => {
      const result = parse<SearchJson>(engine.search(depth, timeLimit));
      if (!result.best_move) {
        return { ok: false, error: 'No legal moves', board: state(), search: null };
      }
      const m = result.best_move;
      const applied = applyMove(m.from ?? [0, 0], m.to, m.promotion, m.mid_sq ?? null);
      return {
        ...applied,
        // Server failures carry `search: null`; only successful moves report
        // telemetry, so the Engine panel behaves the same in both modes.
        search: applied.ok
          ? {
              depth: result.depth,
              score: result.score,
              nodes: result.nodes,
              time_ms: result.time_ms,
              hashfull: result.hashfull,
            }
          : null,
      };
    },

    analyze: async (depth = 2, timeLimit = 10_000): Promise<SearchResponse> => {
      const r = parse<SearchJson>(engine.search(depth, timeLimit));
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
        tsfen: r.tsfen,
      };
    },

    undo: async (plies = 1): Promise<UndoResponse> => {
      const before = state().move_log.length;
      const r = parse<NavigateJson>(engine.undo_json(plies));
      return {
        ok: r.ok,
        error: r.error ?? null,
        board: r.board,
        // Report how many plies were really undone, like the server does.
        undone_plies: r.ok ? Math.max(0, before - r.board.move_log.length) : 0,
      };
    },

    forward: async (plies = 1): Promise<NavigateResponse> => {
      const before = state().move_log.length;
      const r = parse<NavigateJson>(engine.forward_json(plies));
      const moved = r.board.move_log.length > before;
      return {
        ...r,
        // The server reports `ok` when the timeline is exhausted, but still
        // sets the "Nothing to redo" message; mirror both fields.
        ok: r.ok && (moved || r.timeline_len <= r.board.move_log.length),
        error: moved ? r.error : (r.error ?? 'Nothing to redo'),
      };
    },

    gotoPly: async (ply): Promise<NavigateResponse> =>
      parse<NavigateJson>(engine.goto_json(ply)),

    fetchPosition: async (): Promise<PositionInfo> => {
      const s = state();
      return {
        tsfen: s.tsfen,
        side_to_move: s.side_to_move,
        move_number: s.move_number,
      };
    },

    setPosition: async (tsfen): Promise<BoardState> => {
      engine.set_position(tsfen);
      if (nnueBytes) engine.load_network(nnueBytes);
      return state();
    },

    saveGame: async (): Promise<SaveInfo> => {
      const s = state();
      return {
        ok: true,
        tsfen: s.tsfen,
        move_log: s.move_log,
        version: s.version,
      };
    },

    loadGame: async (tsfen): Promise<BoardState> => {
      engine.set_position(tsfen);
      if (nnueBytes) engine.load_network(nnueBytes);
      return state();
    },

    pieceInfo: async (abbrev): Promise<PieceInfo> => {
      const info = pieceInfo(abbrev);
      if (!info) throw new ApiError(`Unknown piece: ${abbrev}`, 404);
      return info;
    },

    fetchPieces: async (): Promise<PieceListResponse> => PIECES,

    fetchEngineInfo: async (): Promise<EngineInfo> => {
      const s = state();
      return {
        name: 'taikyokushogi',
        version: engine.engineVersion(),
        board_size: 36,
        num_squares: 1296,
        piece_types: PIECES.count,
        royal_piece_types: PIECES.pieces.filter((p) => p.is_royal).length,
        black_pieces: s.black_pieces,
        white_pieces: s.white_pieces,
        side_to_move: s.side_to_move,
        move_number: s.move_number,
        eval_backend: engine.has_network() ? 'nnue' : 'hand-crafted',
        using_nnue: engine.has_network(),
        hash_mb: engine.hashMb(),
        default_threads: 1,
        max_threads: 1,
        search_techniques: [...TECHNIQUES],
      };
    },

    fetchEval: async (): Promise<EvalInfo> => {
      const s = state();
      return {
        eval_score: s.eval_score,
        material_score: s.material_score,
        black_pieces: s.black_pieces,
        white_pieces: s.white_pieces,
        side_to_move: s.side_to_move,
      };
    },

    fetchPerft: async (depth = 2): Promise<PerftInfo> => {
      if (depth === 0) throw new ApiError('depth must be at least 1', 400);
      const clamped = Math.min(4, depth);
      const started = performance.now();
      const nodes = engine.perft(clamped);
      return {
        ok: true,
        depth: clamped,
        nodes: Number(nodes),
        time_ms: Math.round(performance.now() - started),
        tsfen: engine.tsfen(),
      };
    },

    health: async () => ({
      ok: true,
      name: 'taikyokushogi',
      version: engine.engineVersion(),
      board_size: 36,
      piece_types: PIECES.count,
    }),

    fetchConfig: async (): Promise<ServerConfig> => ({
      version: engine.engineVersion(),
      board_size: 36,
      max_body_bytes: 0,
      max_concurrent_searches: 1,
      max_sessions: 0,
      sessions: false,
      anon_policy: 'shared',
      log_capacity: 0,
      log_file_enabled: false,
    }),

    fetchGpu: async (): Promise<GpuResponse> => ({
      detect_enabled: false,
      adapters: [],
      report: 'GPU detection is native-only; WASM uses the CPU search core.',
    }),

    fetchLogs: async (limit = 50): Promise<LogsResponse> => {
      void limit; // no server logs in WASM mode
      return { total: 0, returned: 0, entries: [] };
    },
  };

  return backend;
}

/** Load a raw TKN1 network image into the WASM engine (optional). */
export async function wasmLoadNetwork(bytes: Uint8Array): Promise<void> {
  // The backend owns the engine; expose loading through a small module global
  // so the UI can attach a network without changing the ApiBackend interface.
  const loader = (globalThis as { __taikyokuWasmNet?: (b: Uint8Array) => void })
    .__taikyokuWasmNet;
  loader?.(bytes);
}
