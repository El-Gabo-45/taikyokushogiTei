/**
 * Game state machine.
 *
 * Owns the authoritative board state and exposes actions that synchronise
 * with the backend and update the UI subscription. All network errors are
 * converted into a `message` shown by the panels instead of throwing into
 * the void.
 */

import type {
  BoardState,
  CellData,
  EngineInfo,
  EvalInfo,
  HistoryInfo,
  MoveData,
  PieceInfo,
  RootMoveInfo,
  SaveInfo,
  SearchResponse,
  SearchStats,
  Square,
} from '../types/board';
import * as api from '../api/client';
import { clampZoom, DEFAULT_ZOOM, MAX_AI_DEPTH, opponent } from './view';
import {
  BUILTIN_THEMES,
  isThemeId,
  parseTheme,
  resolveTheme,
  themeToJson,
  type Theme,
} from './themes';

export type Mode = 'human_vs_random' | 'human_vs_ai' | 'random_vs_random' | 'ai_vs_ai';
/** Per-side driver used when the Players panel overrides the quick modes. */
export type ControllerKind = 'human' | 'ai' | 'random';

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
  evalSide: 'right' | 'left';
  /** Optional per-side drivers (Black, White). */
  controllers: [ControllerKind, ControllerKind];
  /** Search depth used by each side's AI controller. */
  controllerDepth: [number, number];
  /** True once the user has touched the Players panel. */
  useControllers: boolean;
}

/** Preferences persisted between sessions. */
type Prefs = Pick<
  Settings,
  | 'useKanji'
  | 'flip'
  | 'zoom'
  | 'showEvalBar'
  | 'showLegal'
  | 'showCoords'
  | 'theme'
  | 'dragMove'
  | 'evalSide'
  | 'controllers'
  | 'controllerDepth'
  | 'useControllers'
>;

const PREFS_KEY = 'taikyokushogi.prefs.v1';
const GAMES_KEY = 'taikyokushogi.games.v1';
const THEMES_KEY = 'taikyokushogi.themes.v1';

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
  kind: 'info' | 'success' | 'error';
}

const AI_DELAY_MS = 120;

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

export class GameState {
  board: BoardState | null = null;
  selectedSq: Square | null = null;
  legalMoves: MoveData[] = [];
  lastMoveFrom: Square | null = null;
  lastMoveTo: Square | null = null;

  settings: Settings = {
    mode: 'human_vs_ai',
    humanColor: 0,
    aiDepth: 2,
    useKanji: true,
    flip: false,
    zoom: DEFAULT_ZOOM,
    autoPlay: false,
    showEvalBar: true,
    showLegal: true,
    showCoords: true,
    theme: 'auto',
    dragMove: true,
    evalSide: 'right',
    controllers: ['human', 'ai'],
    controllerDepth: [2, 2],
    useControllers: false,
  };

  /** Arrows shown on the annotation overlay (analysis best move / candidates). */
  analysisArrows: import('../ui/renderer').OverlayArrow[] = [];
  /** Pending on-board promotion choice. */
  promotionChoice: PromotionChoice | null = null;

  /** Move list and score history used by the review/scrub UI. */
  history: HistoryInfo | null = null;
  /** Longest game seen in this session (timeline length for the slider). */
  timelineLen = 0;
  /** Continuous analysis job (client-side polling of /api/search). */
  analysisActive = false;
  analysisStatus = 'Ready';
  analysisElapsedMs = 0;
  analysisPv: MoveData[] = [];
  analysisRootMoves: RootMoveInfo[] = [];
  analysisSettings = { depth: 4, timeMs: 3000, cpuPercent: 100, lines: 3 };
  private analysisEpoch = 0;

  /** Keyboard cursor on the board (board coordinates, not view coordinates). */
  cursor: Square = [24, 18];

  constructor() {
    this.loadCustomThemes();
    this.loadPrefs();
    this.loadGames();
  }

  /** Engine metadata, fetched once at startup. */
  engineInfo: EngineInfo | null = null;
  /** Latest static evaluation (embedded in every board snapshot). */
  evalInfo: EvalInfo | null = null;
  /** Telemetry of the most recent search. */
  lastSearch: SearchStats | null = null;
  /** Ring of recent searches for the diagnostics charts (newest last). */
  readonly searchHistory: SearchStats[] = [];
  /** Piece the user clicked, with database details. */
  inspection: Inspection | null = null;
  /** Transient user-facing message. */
  message: GameMessage | null = null;
  /** True while a network request is in flight. */
  busy = false;
  /** Browser-local game library. */
  games: SavedGame[] = [];
  /** Themes imported by the user (validated with Zod). */
  customThemes: Theme[] = [];

  private readonly listeners = new Set<Listener>();
  private readonly pieceCache = new Map<string, PieceInfo>();
  private aiPending = false;
  private autoLoopActive = false;

  // ----------------------------------------------------------------
  // Preferences
  // ----------------------------------------------------------------

  private loadPrefs(): void {
    if (typeof localStorage === 'undefined') return;
    try {
      const raw = localStorage.getItem(PREFS_KEY);
      if (!raw) return;
      const saved = JSON.parse(raw) as Partial<Prefs>;
      if (typeof saved.useKanji === 'boolean') this.settings.useKanji = saved.useKanji;
      if (typeof saved.flip === 'boolean') this.settings.flip = saved.flip;
      // Zoom below the old 0.7 minimum can only come from the automatic
      // mobile "fit" pass. Never let it leak into desktop sessions.
      if (typeof saved.zoom === 'number' && saved.zoom >= 0.7) {
        this.settings.zoom = clampZoom(saved.zoom);
      }
      if (typeof saved.showEvalBar === 'boolean') this.settings.showEvalBar = saved.showEvalBar;
      if (typeof saved.showLegal === 'boolean') this.settings.showLegal = saved.showLegal;
      if (typeof saved.showCoords === 'boolean') this.settings.showCoords = saved.showCoords;
      if (typeof saved.theme === 'string' && isThemeId(saved.theme, this.customThemes)) {
        this.settings.theme = saved.theme;
      }
      if (typeof saved.dragMove === 'boolean') this.settings.dragMove = saved.dragMove;
      if (saved.evalSide === 'left' || saved.evalSide === 'right') {
        this.settings.evalSide = saved.evalSide;
      }
      if (
        Array.isArray(saved.controllers) &&
        saved.controllers.every((c) => c === 'human' || c === 'ai' || c === 'random')
      ) {
        this.settings.controllers = [saved.controllers[0], saved.controllers[1]];
        this.settings.useControllers = true;
      }
      if (Array.isArray(saved.controllerDepth) && saved.controllerDepth.length === 2) {
        this.settings.controllerDepth = [
          Math.max(0, Math.min(MAX_AI_DEPTH, Number(saved.controllerDepth[0]) || 0)),
          Math.max(0, Math.min(MAX_AI_DEPTH, Number(saved.controllerDepth[1]) || 0)),
        ];
      }
    } catch {
      // Corrupted prefs are ignored; defaults keep the app usable.
    }
  }

  private savePrefs(): void {
    if (typeof localStorage === 'undefined') return;
    const prefs: Prefs = {
      useKanji: this.settings.useKanji,
      flip: this.settings.flip,
      zoom: this.settings.zoom,
      showEvalBar: this.settings.showEvalBar,
      showLegal: this.settings.showLegal,
      showCoords: this.settings.showCoords,
      theme: this.settings.theme,
      dragMove: this.settings.dragMove,
      evalSide: this.settings.evalSide,
      controllers: [...this.settings.controllers],
      controllerDepth: [...this.settings.controllerDepth],
      useControllers: this.settings.useControllers,
    };
    try {
      localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {
      // Storage may be unavailable (private browsing); settings still work.
    }
  }

  private loadGames(): void {
    if (typeof localStorage === 'undefined') return;
    try {
      const raw = localStorage.getItem(GAMES_KEY);
      const parsed = raw ? (JSON.parse(raw) as SavedGame[]) : [];
      this.games = Array.isArray(parsed) ? parsed : [];
    } catch {
      this.games = [];
    }
  }

  private persistGames(): void {
    if (typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(GAMES_KEY, JSON.stringify(this.games));
    } catch {
      // Storage may be disabled; the in-memory list still works this session.
    }
  }

  // ----------------------------------------------------------------
  // Themes
  // ----------------------------------------------------------------

  /** The fully resolved active theme (built-in or imported). */
  get activeTheme(): Theme {
    return resolveTheme(this.settings.theme, this.customThemes);
  }

  /** Every theme selectable in the Appearance panel. */
  get allThemes(): Theme[] {
    return [...BUILTIN_THEMES, ...this.customThemes];
  }

  private loadCustomThemes(): void {
    if (typeof localStorage === 'undefined') return;
    try {
      const raw = localStorage.getItem(THEMES_KEY);
      const parsed: unknown = raw ? JSON.parse(raw) : [];
      if (!Array.isArray(parsed)) return;
      this.customThemes = parsed
        .map((t) => parseTheme(t))
        .filter((t): t is Theme => t !== null && !BUILTIN_THEMES.some((b) => b.id === t.id));
    } catch {
      this.customThemes = [];
    }
  }

  private persistCustomThemes(): void {
    if (typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(THEMES_KEY, JSON.stringify(this.customThemes));
    } catch {
      // Storage may be unavailable; imported themes still work this session.
    }
  }

  /** Select a built-in or imported theme by id. */
  setTheme(id: string): void {
    if (!isThemeId(id, this.customThemes)) return;
    this.settings.theme = id;
    this.savePrefs();
    this.notify();
  }

  /** Toolbar Theme button: walk every available theme, then wrap around. */
  cycleTheme(): void {
    const ids = this.allThemes.map((t) => t.id);
    const index = ids.indexOf(this.settings.theme);
    this.setTheme(ids[(index < 0 ? 0 : index + 1) % ids.length] ?? 'auto');
  }

  /** Add or replace an imported theme and make it active. */
  addCustomTheme(theme: Theme): boolean {
    const valid = parseTheme(theme);
    if (!valid || BUILTIN_THEMES.some((t) => t.id === valid.id)) return false;
    this.customThemes = [
      ...this.customThemes.filter((t) => t.id !== valid.id),
      valid,
    ];
    this.persistCustomThemes();
    this.setTheme(valid.id);
    return true;
  }

  deleteCustomTheme(id: string): void {
    const next = this.customThemes.filter((t) => t.id !== id);
    if (next.length === this.customThemes.length) return;
    this.customThemes = next;
    this.persistCustomThemes();
    if (this.settings.theme === id) this.setTheme('auto');
    this.notify();
  }

  /** Import a theme from pasted/file JSON. Returns a human-readable error. */
  importThemeJson(json: string): { ok: boolean; error?: string; name?: string } {
    let value: unknown;
    try {
      value = JSON.parse(json);
    } catch {
      return { ok: false, error: 'Invalid JSON — check for a missing comma or quote.' };
    }
    const theme = parseTheme(value);
    if (!theme) {
      return { ok: false, error: 'Theme format invalid. See “Theme format” in Help.' };
    }
    if (!this.addCustomTheme(theme)) {
      return { ok: false, error: 'That id belongs to a built-in theme; choose another.' };
    }
    return { ok: true, name: theme.name };
  }

  /** JSON of the active theme, ready to download or copy. */
  exportThemeJson(): string {
    return themeToJson(this.activeTheme);
  }

  /** Restore the default theme (keeps imported themes in the library). */
  resetTheme(): void {
    this.setTheme('auto');
  }

  /** Enable/disable drag-to-move. Click-click and keyboard always keep working. */
  setDragMove(on: boolean): void {
    this.settings.dragMove = on;
    this.savePrefs();
    this.notify();
  }

  /** Save the current appearance as a new custom theme under `id`/`name`. */
  saveCurrentAsTheme(id: string, name: string): boolean {
    const current = this.activeTheme;
    return this.addCustomTheme({
      ...current,
      id,
      name,
      colors: { ...current.colors },
    });
  }

  /** Save the current TSFEN under a name in the browser game library. */
  saveToLibrary(name: string): void {
    const tsfen = this.board?.tsfen;
    if (!tsfen) return;
    const clean = name.trim() || `Game ${this.games.length + 1}`;
    this.games = [
      { name: clean, tsfen, savedAt: Date.now() },
      ...this.games.filter((g) => g.name !== clean),
    ];
    this.persistGames();
    this.setMessage(`Saved “${clean}” to the game library`, 'success');
    this.notify();
  }

  /** Load a library entry onto the server board. */
  async loadFromLibrary(name: string): Promise<void> {
    const game = this.games.find((g) => g.name === name);
    if (!game) return;
    await this.load(game.tsfen);
  }

  deleteFromLibrary(name: string): void {
    this.games = this.games.filter((g) => g.name !== name);
    this.persistGames();
    this.notify();
  }

  // ----------------------------------------------------------------
  // Subscriptions
  // ----------------------------------------------------------------

  subscribe(fn: Listener): () => void {
    this.listeners.add(fn);
    return () => {
      this.listeners.delete(fn);
    };
  }

  private notify(): void {
    for (const fn of this.listeners) fn();
  }

  /** Keep the last 60 searches for the diagnostics charts. */
  private recordSearch(s: SearchStats): void {
    this.searchHistory.push({ ...s });
    if (this.searchHistory.length > 60) this.searchHistory.shift();
  }

  private setMessage(text: string, kind: GameMessage['kind'] = 'info'): void {
    this.message = { text, kind };
  }

  /** Public helper so UI actions (copy, download…) can surface feedback. */
  announce(text: string, kind: GameMessage['kind'] = 'info'): void {
    this.setMessage(text, kind);
    this.notify();
  }

  /** Enable/disable the auto-play loop and kick it when enabling. */
  setAutoPlay(on: boolean): void {
    this.settings.autoPlay = on;
    this.notify();
    if (on) this.kickAutoLoop();
  }

  /** Refresh the move log / score history used by review and the chart. */
  async refreshHistory(): Promise<void> {
    try {
      this.history = await api.fetchHistory();
      this.notify();
    } catch {
      this.history = null;
    }
  }

  /** Update derived eval info from a fresh board snapshot. */
  private syncEval(): void {
    if (!this.board) return;
    this.evalInfo = {
      eval_score: this.board.eval_score,
      material_score: this.board.material_score,
      black_pieces: this.board.black_pieces,
      white_pieces: this.board.white_pieces,
      side_to_move: this.board.side_to_move,
    };
  }

  private applyBoard(board: BoardState): void {
    this.board = board;
    this.inspection = null;
    // Annotations belong to the position they were searched on. Only the
    // explicit continuous analysis job refreshes them; everything else clears
    // stale arrows so nothing is shown without the user starting analysis.
    this.analysisArrows = [];
    this.analysisRootMoves = [];
    this.analysisPv = [];
    this.promotionChoice = null;
    this.syncEval();
    this.timelineLen = Math.max(this.timelineLen, board.move_log.length);
    void this.refreshHistory();

    // Annotations are position-specific. If the user has used analysis,
    // recompute them for the new position instead of leaving an empty board.
    if (this.analysisActive) {
      this.analysisEpoch += 1;
      void this.runAnalysisLoop(this.analysisEpoch);
    }
    if (board.game_over) {
      this.settings.autoPlay = false;
      const result = board.game_result ? board.game_result.replace('_', ' ') : 'game over';
      this.setMessage(`Game over — ${result}`, 'success');
    }
    this.notify();
  }

  // ----------------------------------------------------------------
  // API-driven actions
  // ----------------------------------------------------------------

  /** Initialise or reload the board from the backend. */
  async init(): Promise<void> {
    this.busy = true;
    this.notify();
    try {
      const [board, engine] = await Promise.all([
        api.fetchState(),
        api.fetchEngineInfo().catch(() => null),
      ]);
      if (engine) this.engineInfo = engine;
      this.selectedSq = null;
      this.legalMoves = [];
      this.lastMoveFrom = null;
      this.lastMoveTo = null;
      this.lastSearch = null;
      this.applyBoard(board);
      this.setMessage('Ready', 'info');
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      this.notify();
      throw err;
    } finally {
      this.busy = false;
      this.notify();
    }
    this.kickAutoLoop();
  }

  /** Start a new game. */
  async reset(): Promise<void> {
    this.busy = true;
    this.notify();
    try {
      await api.newGame();
      this.timelineLen = 0;
      this.selectedSq = null;
      this.legalMoves = [];
      this.lastMoveFrom = null;
      this.lastMoveTo = null;
      this.lastSearch = null;
      const board = await api.fetchState();
      this.applyBoard(board);
      this.setMessage('New game', 'success');
    } catch (err) {
      this.setMessage(errorText(err), 'error');
    } finally {
      this.busy = false;
      this.notify();
    }
    this.kickAutoLoop();
  }

  /** Toggle piece symbol mode between kanji and English abbreviations. */
  toggleKanji(): void {
    this.settings.useKanji = !this.settings.useKanji;
    this.savePrefs();
    this.notify();
  }

  /** Rotate the board 180°. */
  toggleFlip(): void {
    this.settings.flip = !this.settings.flip;
    this.savePrefs();
    this.notify();
  }

  /** Show/hide the evaluation bar under the board. */
  toggleEvalBar(): void {
    this.settings.showEvalBar = !this.settings.showEvalBar;
    this.savePrefs();
    this.notify();
  }

  /** Show/hide legal-move markers. */
  toggleLegal(): void {
    this.settings.showLegal = !this.settings.showLegal;
    this.savePrefs();
    this.notify();
  }

  /** Show/hide board coordinates. */
  toggleCoords(): void {
    this.settings.showCoords = !this.settings.showCoords;
    this.savePrefs();
    this.notify();
  }

  /** Switch between the quick Mode dropdown and the Players panel. */
  setUseControllers(on: boolean): void {
    this.settings.useControllers = on;
    this.settings.autoPlay = false;
    this.savePrefs();
    this.notify();
  }

  /** True when neither side is human (AI vs AI / Random vs Random). */
  computerControlled(): boolean {
    if (this.settings.useControllers) {
      return this.settings.controllers.every((c) => c !== 'human');
    }
    return this.settings.mode === 'ai_vs_ai' || this.settings.mode === 'random_vs_random';
  }

  /** Set one side's driver from the Players panel. */
  setController(color: 0 | 1, kind: ControllerKind): void {
    this.settings.controllers[color] = kind;
    this.settings.useControllers = true;
    this.savePrefs();
    this.notify();
    this.kickAutoLoop();
  }

  /** Set one side's AI search depth from the Players panel. */
  setControllerDepth(color: 0 | 1, depth: number): void {
    this.settings.controllerDepth[color] = Math.max(0, Math.min(MAX_AI_DEPTH, depth || 0));
    this.savePrefs();
    this.notify();
  }

  /** Move the vertical evaluation bar between the right and left edges. */
  toggleEvalSide(): void {
    this.settings.evalSide = this.settings.evalSide === 'right' ? 'left' : 'right';
    this.savePrefs();
    this.notify();
  }

  /** `persist=false` is used by the automatic mobile fit so a small-screen
   *  zoom never gets restored on a desktop with a completely different size. */
  setZoom(zoom: number, persist = true): void {
    this.settings.zoom = clampZoom(zoom);
    if (persist) this.savePrefs();
    this.notify();
  }

  /** Move the keyboard cursor by a board-space delta; clamped at the edges. */
  moveCursor(dRow: number, dCol: number): Square {
    this.cursor = [
      Math.max(0, Math.min(35, this.cursor[0] + dRow)),
      Math.max(0, Math.min(35, this.cursor[1] + dCol)),
    ];
    this.notify();
    return this.cursor;
  }

  /** Undo the last `plies` moves. */
  async undo(plies = 1): Promise<void> {
    if (!this.board) return;
    this.busy = true;
    this.notify();
    try {
      const res = await api.undo(plies);
      if (res.ok && res.board) {
        this.lastMoveFrom = null;
        this.lastMoveTo = null;
        this.lastSearch = null;
        this.applyBoard(res.board);
        this.setMessage(`Undid ${res.undone_plies} move(s)`, 'success');
        this.settings.autoPlay = false;
      } else {
        this.setMessage(res.error ?? 'Nothing to undo', 'error');
      }
    } catch (err) {
      this.setMessage(errorText(err), 'error');
    } finally {
      this.busy = false;
      this.notify();
    }
  }

  /** Redo plies that were undone. */
  async forward(plies = 1): Promise<void> {
    if (!this.board) return;
    this.busy = true;
    this.notify();
    try {
      const res = await api.forward(plies);
      if (res.board) this.applyBoard(res.board);
      this.setMessage(res.error ?? `Forward ${plies} ply/plies`, res.ok ? 'success' : 'error');
    } catch (err) {
      this.setMessage(errorText(err), 'error');
    } finally {
      this.busy = false;
      this.notify();
    }
  }

  /** Jump to an absolute ply (0 = starting position). */
  async gotoPly(ply: number): Promise<void> {
    if (!this.board) return;
    this.busy = true;
    this.notify();
    try {
      const res = await api.gotoPly(Math.max(0, Math.round(ply)));
      if (res.board) this.applyBoard(res.board);
      this.setMessage(res.error ?? `Jumped to ply ${res.ply}`, res.ok ? 'success' : 'error');
    } catch (err) {
      this.setMessage(errorText(err), 'error');
    } finally {
      this.busy = false;
      this.notify();
    }
  }

  /** Select a square and fetch its legal moves. */
  async select(r: number, c: number): Promise<void> {
    if (!this.board) return;
    this.selectedSq = [r, c];
    this.notify();
    try {
      const resp = await api.fetchMoves(r, c);
      // Ignore a response that arrived after the selection changed.
      if (this.selectedSq?.[0] !== r || this.selectedSq?.[1] !== c) return;
      this.legalMoves = resp.moves;
    } catch (err) {
      this.legalMoves = [];
      this.setMessage(errorText(err), 'error');
    }
    this.notify();
  }

  clearSelection(): void {
    this.selectedSq = null;
    this.legalMoves = [];
    this.notify();
  }

  /**
   * Inspect the piece on a square: shows name/value/movement data in the
   * sidebar regardless of which side is to move.
   */
  async inspect(r: number, c: number): Promise<void> {
    const piece = this.board?.board[r]?.[c] ?? null;
    if (!piece) {
      this.clearInspection();
      return;
    }
    const cached = this.pieceCache.get(piece.piece) ?? null;
    this.inspection = { square: [r, c], piece, info: cached };
    this.notify();

    if (cached) return;
    try {
      const info = await api.pieceInfo(piece.piece);
      this.pieceCache.set(piece.piece, info);
      // Only update if the user is still inspecting the same piece.
      if (this.inspection?.piece.piece === piece.piece) {
        this.inspection = { ...this.inspection, info };
      }
    } catch (err) {
      if (err instanceof api.ApiError && err.status === 404) {
        // Unknown piece abbrev in the database — keep the board data only.
      } else {
        this.setMessage(errorText(err), 'error');
      }
    }
    this.notify();
  }

  setPromotionChoice(choice: PromotionChoice | null): void {
    this.promotionChoice = choice;
    this.notify();
  }

  clearInspection(): void {
    if (!this.inspection) return;
    this.inspection = null;
    this.notify();
  }

  /** Execute a human move. */
  async play(
    fr: number,
    fc: number,
    tr: number,
    tc: number,
    promotion: boolean,
    mid_sq?: number | null,
  ): Promise<void> {
    if (!this.board || this.board.game_over || this.busy) return;
    this.selectedSq = null;
    this.legalMoves = [];
    try {
      const resp = await api.sendMove([fr, fc], [tr, tc], promotion, mid_sq);
      if (resp.ok && resp.board) {
        this.lastMoveFrom = resp.last_move?.from ?? null;
        this.lastMoveTo = resp.last_move?.to ?? null;
        this.applyBoard(resp.board);
      } else {
        this.setMessage(resp.error ?? 'Illegal move', 'error');
        this.notify();
      }
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      this.notify();
    }
    this.kickAutoLoop();
  }

  /** Ask the AI to move once (public API used by the UI buttons). */
  async aiMove(depth?: number, timeLimit?: number): Promise<void> {
    await this.aiMoveOnce(depth, timeLimit);
    this.kickAutoLoop();
  }

  /** Run an analysis search without touching the board. */
  async analyze(depth?: number, timeLimit = 10_000): Promise<void> {
    if (!this.board || this.busy) return;
    this.busy = true;
    this.notify();
    try {
      const d = depth ?? Math.max(1, this.settings.aiDepth);
      const resp = await api.analyze(d, timeLimit);
      if (resp.best_move) {
        this.lastSearch = {
          depth: resp.depth,
          score: resp.score,
          nodes: resp.nodes,
          time_ms: resp.time_ms,
          hashfull: resp.hashfull,
        };
        this.recordSearch(this.lastSearch);
        this.applyAnalysisResult(resp);
        this.analysisStatus = `Ready · d${resp.depth} · ${resp.nodes.toLocaleString()} nodes`;
        const [fr, fc] = resp.best_move.from ?? [0, 0];
        const [tr, tc] = resp.best_move.to;
        this.setMessage(
          `Analysis d${resp.depth}: best ${fr},${fc}→${tr},${tc} (${resp.score})`,
          'info',
        );
      } else {
        this.setMessage('Analysis returned no move (time limit?)', 'error');
      }
    } catch (err) {
      this.setMessage(errorText(err), 'error');
    } finally {
      this.busy = false;
      this.notify();
    }
  }

  /** Turn a search response into overlay arrows and a lightweight PV. */
  private applyAnalysisResult(resp: SearchResponse): void {
    const lines = Math.max(1, this.analysisSettings.lines);
    // The PV is the best move per depth; it is often identical across depths.
    // Deduplicate it so the text panel never repeats the same move.
    this.analysisPv = dedupeMoves(resp.pv).slice(0, lines);
    this.analysisRootMoves = resp.root_moves ?? [];

    // Arrows use distinct root candidates (with scores), not the PV. The
    // highest-scoring candidate is the best move and gets the green arrow.
    const moves = this.analysisRootMoves.length
      ? this.analysisRootMoves.slice(0, lines).map((c) => c.mv)
      : this.analysisPv.length
        ? this.analysisPv
        : resp.best_move
          ? [resp.best_move]
          : [];
    this.analysisArrows = moves.map((m, index) => {
      const from = m.from ?? [0, 0];
      const mid = m.mid_sq;
      return {
        from: [from[0], from[1]] as [number, number],
        to: [m.to[0], m.to[1]] as [number, number],
        via: mid == null ? null : ([Math.floor(mid / 36), mid % 36] as [number, number]),
        best: index === 0,
      };
    });
    if (resp.best_move) {
      this.lastSearch = {
        depth: resp.depth,
        score: resp.score,
        nodes: resp.nodes,
        time_ms: resp.time_ms,
        hashfull: resp.hashfull,
      };
      this.recordSearch(this.lastSearch);
    }
  }

  /** Start a continuous analysis loop (client-side job over /api/search). */
  startAnalysis(): void {
    if (this.analysisActive) return;
    this.setAutoPlay(false);
    this.analysisActive = true;
    this.analysisEpoch += 1;
    this.analysisStatus = 'Starting engine…';
    this.analysisElapsedMs = 0;
    this.notify();
    void this.runAnalysisLoop(this.analysisEpoch);
  }

  /** Toolbar button: start continuous analysis, or stop it if already on. */
  toggleAnalysis(): void {
    if (this.analysisActive) this.stopAnalysis();
    else this.startAnalysis();
  }

  stopAnalysis(): void {
    if (!this.analysisActive) return;
    this.analysisEpoch += 1;
    this.analysisActive = false;
    this.analysisStatus = 'Analysis paused';
    this.notify();
  }

  restartAnalysis(): void {
    if (!this.analysisActive) {
      this.startAnalysis();
      return;
    }
    this.analysisEpoch += 1;
    this.analysisStatus = 'Applying settings…';
    this.notify();
    void this.runAnalysisLoop(this.analysisEpoch);
  }

  setAnalysisSetting<K extends keyof GameState['analysisSettings']>(
    key: K,
    value: GameState['analysisSettings'][K],
  ): void {
    if (key === 'depth') {
      this.analysisSettings.depth = Math.max(1, Math.min(MAX_AI_DEPTH, Number(value) || 1));
    } else {
      this.analysisSettings[key] = value;
    }
    this.notify();
  }

  private async runAnalysisLoop(epoch: number): Promise<void> {
    const started = Date.now();
    while (this.analysisActive && epoch === this.analysisEpoch && this.board) {
      const { depth, timeMs, cpuPercent } = this.analysisSettings;
      const budget = Math.max(200, Math.round((timeMs * cpuPercent) / 100));
      this.analysisStatus = `Analyzing d${depth} · ${budget} ms`;
      this.notify();
      try {
        const resp = await api.analyze(depth, budget);
        if (!this.analysisActive || epoch !== this.analysisEpoch) return;
        this.applyAnalysisResult(resp);
        this.analysisElapsedMs = Date.now() - started;
        this.analysisStatus = `Ready · d${resp.depth} · ${resp.nodes.toLocaleString()} nodes`;
      } catch (err) {
        if (epoch !== this.analysisEpoch) return;
        this.analysisStatus = `Analysis failed: ${errorText(err)}`;
        this.analysisActive = false;
      }
      this.notify();
      // Yield to the event loop: the WASM search is synchronous and a tight
      // async loop would otherwise starve input and rendering.
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
    }
  }

  /** Save the current position and return the TSFEN payload. */
  async save(): Promise<SaveInfo | null> {
    try {
      const saved = await api.saveGame();
      this.setMessage(`Saved position (${saved.tsfen.length} chars)`, 'success');
      return saved;
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      return null;
    } finally {
      this.notify();
    }
  }

  /** Load a position from TSFEN. */
  async load(tsfen: string): Promise<boolean> {
    this.busy = true;
    this.notify();
    try {
      const board = await api.loadGame(tsfen.trim());
      this.selectedSq = null;
      this.legalMoves = [];
      this.lastMoveFrom = null;
      this.lastMoveTo = null;
      this.lastSearch = null;
      this.applyBoard(board);
      this.setMessage('Position loaded', 'success');
      this.settings.autoPlay = false;
      return true;
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      return false;
    } finally {
      this.busy = false;
      this.notify();
    }
  }

  // ----------------------------------------------------------------
  // Auto-play
  // ----------------------------------------------------------------

  /** Effective depth: random modes always use depth 0. */
  private depthForMode(): number {
    if (this.settings.useControllers) {
      const side = this.board?.side_to_move ?? 0;
      return this.settings.controllerDepth[side];
    }
    if (this.settings.mode === 'human_vs_random' || this.settings.mode === 'random_vs_random') {
      return 0;
    }
    return this.settings.aiDepth;
  }

  private shouldAutoPlay(): boolean {
    if (!this.board || this.board.game_over || this.aiPending) return false;
    const { mode, humanColor, useControllers, controllers } = this.settings;
    const side = this.board.side_to_move;
    if (useControllers) {
      const [black, white] = controllers;
      const kind = side === 0 ? black : white;
      if (kind === 'human') return false;
      if (black !== 'human' && white !== 'human') return this.settings.autoPlay;
      return true;
    }
    // Computer-vs-computer games only run while the Auto toggle is on.
    if (mode === 'ai_vs_ai' || mode === 'random_vs_random') return this.settings.autoPlay;
    if (mode === 'human_vs_random' || mode === 'human_vs_ai') return side !== humanColor;
    return false;
  }

  /** Pick one legal move at random and apply it (Random controller). */
  private async playRandomOnce(): Promise<boolean> {
    if (!this.board || this.board.game_over || this.aiPending) return false;
    this.aiPending = true;
    this.busy = true;
    this.notify();
    try {
      const legal = await api.fetchLegalMoves();
      if (!legal.moves.length) return false;
      const move = legal.moves[Math.floor(Math.random() * legal.moves.length)];
      if (!move) return false;
      const from = move.from ?? [0, 0];
      await this.play(
        from[0],
        from[1],
        move.to[0],
        move.to[1],
        move.promotion,
        move.mid_sq ?? null,
      );
      this.setMessage(`Random: ${from[0]},${from[1]}→${move.to[0]},${move.to[1]}`, 'info');
      return true;
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      return false;
    } finally {
      this.aiPending = false;
      this.busy = false;
      this.notify();
    }
  }

  private async aiMoveOnce(depth?: number, timeLimit?: number): Promise<boolean> {
    if (!this.board || this.board.game_over || this.aiPending) return false;
    this.aiPending = true;
    this.busy = true;
    this.notify();
    try {
      const d = depth ?? this.depthForMode();
      const limit = timeLimit ?? (d === 0 ? 0 : 30_000);
      const resp = await api.sendAiMove(d, limit);
      if (resp.ok && resp.board) {
        this.lastMoveFrom = resp.last_move?.from ?? null;
        this.lastMoveTo = resp.last_move?.to ?? null;
        this.lastSearch = resp.search ?? null;
        if (this.lastSearch) this.recordSearch(this.lastSearch);
        this.applyBoard(resp.board);
        return true;
      }
      if (resp.error) this.setMessage(resp.error, 'error');
      // Stop the loop on any failed move (stale board, search timeout…).
      this.settings.autoPlay = false;
      return false;
    } catch (err) {
      this.setMessage(errorText(err), 'error');
      this.settings.autoPlay = false;
      return false;
    } finally {
      this.aiPending = false;
      this.busy = false;
      this.notify();
    }
  }

  /** Start the auto-play loop unless one is already running. */
  private kickAutoLoop(): void {
    void this.runAutoLoop();
  }

  private async runAutoLoop(): Promise<void> {
    if (this.autoLoopActive) return;
    this.autoLoopActive = true;
    try {
      while (this.shouldAutoPlay()) {
        await sleep(AI_DELAY_MS);
        const side = this.board?.side_to_move ?? 0;
        const kind = this.settings.useControllers
          ? this.settings.controllers[side]
          : 'ai';
        const applied =
          kind === 'random' ? await this.playRandomOnce() : await this.aiMoveOnce();
        if (!applied) break;
      }
    } finally {
      this.autoLoopActive = false;
    }
  }
}

/** Remove duplicate moves (same endpoints/promotion/mid-square) from a list. */
function dedupeMoves(moves: MoveData[]): MoveData[] {
  const seen = new Set<string>();
  return moves.filter((m) => {
    const from = m.from ?? [0, 0];
    const key = `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}:${m.promotion}:${m.mid_sq ?? ''}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

function errorText(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}

/** The color the local human plays; only meaningful in human_* modes. */
export function humanSide(state: GameState): 0 | 1 {
  return state.settings.humanColor;
}

/** The side the AI controls in the current mode, if any. */
export function aiSide(state: GameState): 0 | 1 | null {
  const { mode, humanColor } = state.settings;
  if (mode === 'ai_vs_ai' || mode === 'random_vs_random') return state.board?.side_to_move ?? null;
  if (mode === 'human_vs_ai' || mode === 'human_vs_random') return opponent(humanColor);
  return null;
}
