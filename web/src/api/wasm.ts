/**
 * In-browser backend for the web UI.
 *
 * Implements the same surface as the HTTP client but drives `WasmEngine`
 * directly, so `index.html` works unchanged on GitHub Pages with no server.
 * Select it with `?engine=wasm`, or automatically when /api/health is absent.
 */

import type { ApiBackend } from './client';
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
}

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

const VERSION = 'wasm';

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

  function pieceInfoFromState(abbrev: string): PieceInfo | null {
    const board = state();
    for (const row of board.board) {
      for (const cell of row) {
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
          betza: null,
        };
      }
    }
    return null;
  }

  function applyMove(
    from: [number, number],
    to: [number, number],
    promotion: boolean,
    mid_sq?: number | null,
  ): MoveResponse {
    const applied = parse<ApplyJson>(engine.apply_coord(from[0], from[1], to[0], to[1], promotion, mid_sq ?? null));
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
        return { ok: false, error: 'No legal move', board: state(), search: null };
      }
      const m = result.best_move;
      const applied = applyMove(m.from ?? [0, 0], m.to, m.promotion, m.mid_sq ?? null);
      return {
        ...applied,
        search: {
          depth: result.depth,
          score: result.score,
          nodes: result.nodes,
          time_ms: result.time_ms,
          hashfull: result.hashfull,
        },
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
      const r = parse<NavigateJson>(engine.undo_json(plies));
      return {
        ok: r.ok,
        error: r.error ?? null,
        board: r.board,
        undone_plies: r.ok ? plies : 0,
      };
    },

    forward: async (plies = 1): Promise<NavigateResponse> =>
      parse<NavigateJson>(engine.forward_json(plies)),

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
      return state();
    },

    pieceInfo: async (abbrev): Promise<PieceInfo> => {
      const info = pieceInfoFromState(abbrev);
      if (!info) throw new Error(`Unknown piece: ${abbrev}`);
      return info;
    },

    fetchPieces: async (): Promise<PieceListResponse> => {
      const s = state();
      const seen = new Map<string, PieceInfo>();
      for (const row of s.board) {
        for (const cell of row) {
          if (cell && !seen.has(cell.piece)) {
            const info = pieceInfoFromState(cell.piece);
            if (info) seen.set(cell.piece, info);
          }
        }
      }
      return { count: seen.size, pieces: [...seen.values()] };
    },

    fetchEngineInfo: async (): Promise<EngineInfo> => {
      const s = state();
      return {
        name: 'TaikyokuShogi WASM',
        version: VERSION,
        board_size: 36,
        num_squares: 1296,
        piece_types: 301,
        royal_piece_types: 2,
        black_pieces: s.black_pieces,
        white_pieces: s.white_pieces,
        side_to_move: s.side_to_move,
        move_number: s.move_number,
        eval_backend: engine.has_network() ? 'nnue' : 'hand-crafted',
        using_nnue: engine.has_network(),
        hash_mb: 0,
        default_threads: 1,
        max_threads: 1,
        search_techniques: ['pvs', 'quiescence', 'transposition_table', 'wasm'],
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
      const started = performance.now();
      const nodes = engine.perft(depth);
      return {
        ok: true,
        depth,
        nodes: Number(nodes),
        time_ms: Math.round(performance.now() - started),
        tsfen: engine.tsfen(),
      };
    },

    health: async () => ({
      ok: true,
      name: 'TaikyokuShogi WASM',
      version: VERSION,
      board_size: 36,
      piece_types: 301,
    }),

    fetchConfig: async (): Promise<ServerConfig> => ({
      version: VERSION,
      board_size: 36,
      max_body_bytes: 0,
      max_concurrent_searches: 1,
      max_sessions: 0,
      sessions: false,
      anon_policy: 'auto',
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
