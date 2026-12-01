/**
 * Application entry point.
 *
 * Wires the game state, canvas renderer, input controller and DOM panels
 * together, then boots the first game. All UI actions are also available as
 * keyboard shortcuts:
 *
 *   N = new game · U = undo · A = auto-play · K = kanji/English
 *   F = flip board · +/- = zoom · Space = ask the AI for a move
 *   D = toggle developer tools panel
 */

import './styles/index.css';

import { GameState, type ControllerKind, type Mode } from './game/state';
import {
  analyze as runAnalysis,
  fetchConfig,
  fetchEval,
  fetchGpu,
  fetchLogs,
  fetchPerft,
  setApiBackend,
} from './api/client';
import {
  buildGameFile,
  buildPgn,
  gameFileName,
  serializeGameFile,
  type GameFormat,
} from './game/export';
import { Controller } from './ui/controller';
import { bindScoreChartScrub, updatePanels } from './ui/panel';
import { pieceByAbbrev, renderPieceDetail, renderPieceIndex } from './ui/pieces';
import { fitZoom, MAX_AI_DEPTH, MAX_ZOOM, MIN_ZOOM } from './game/view';
import { themeTemplate, type Theme } from './game/themes';
import { describeSearch, telemetrySeries } from './ui/telemetry';

// ── Bootstrap ──────────────────────────────────────────────────────

const canvas = document.getElementById('board-canvas') as HTMLCanvasElement;
const ctx = canvas.getContext('2d');
if (!ctx) throw new Error('2D canvas context is not available in this browser');

const state = new GameState();
const overlay = document.getElementById('board-overlay') as HTMLCanvasElement | null;
// Constructed for side effects: binds events & subscribes to state.
new Controller(canvas, ctx, state, overlay);
bindScoreChartScrub(state);

// Update DOM panels whenever the game state changes.
state.subscribe(() => updatePanels(state));

/** Apply the active theme's page scheme without overriding root font size.
 *  The board/piece colours are applied by the renderer via RenderOptions.theme. */
function applyTheme(): void {
  const scheme = state.activeTheme.scheme;
  if (scheme === 'auto') document.documentElement.removeAttribute('data-theme');
  else document.documentElement.setAttribute('data-theme', scheme);
  // Keep the mobile browser chrome in sync with the page (pure metadata).
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (meta) {
    const bg = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim();
    if (bg) meta.content = bg;
  }
}
state.subscribe(applyTheme);
applyTheme();

/** One polite live region announces board changes to assistive technology. */
let lastAnnouncement = '';
state.subscribe(() => {
  const parts: string[] = [];
  if (state.message) parts.push(state.message.text);
  if (state.board) {
    parts.push(
      `Move ${state.board.move_number}, ${state.board.side_to_move === 0 ? 'Black' : 'White'} to move.`,
    );
    if (state.selectedSq) {
      parts.push(`Selected row ${state.selectedSq[0] + 1}, column ${state.selectedSq[1] + 1}.`);
    }
  }
  parts.push(`Cursor row ${state.cursor[0] + 1}, column ${state.cursor[1] + 1}.`);
  const text = parts.join(' ');
  if (text !== lastAnnouncement) {
    lastAnnouncement = text;
    $('a11y-status').textContent = text;
  }
});

const $ = <T extends HTMLElement = HTMLElement>(id: string): T =>
  document.getElementById(id) as T;
const select = (id: string): HTMLSelectElement => $<HTMLSelectElement>(id);

/** Start a browser download for generated text (TSFEN, JSON, PGN…). */
function downloadText(contents: string, filename: string, type: string): void {
  const blob = new Blob([contents], { type });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();
  URL.revokeObjectURL(url);
}

// ── Toolbar ────────────────────────────────────────────────────────

function readSettingsFromControls(): void {
  state.settings.mode = select('mode-select').value as Mode;
  state.settings.humanColor = Number(select('color-select').value) as 0 | 1;
  state.settings.aiDepth = Number(select('ai-depth').value);
}

function syncControlsFromSettings(): void {
  select('mode-select').value = state.settings.mode;
  select('color-select').value = String(state.settings.humanColor);
  select('ai-depth').value = String(state.settings.aiDepth);
  const zoom = $<HTMLInputElement>('zoom-range');
  zoom.value = String(Math.round(state.settings.zoom * 100));
  $('zoom-label').textContent = `${Math.round(state.settings.zoom * 100)}%`;
  $('btn-eval-bar').setAttribute('aria-pressed', String(state.settings.showEvalBar));
  $('btn-legal').setAttribute('aria-pressed', String(state.settings.showLegal));
  $('btn-coords').setAttribute('aria-pressed', String(state.settings.showCoords));
  $('btn-eval-side').textContent = `Eval: ${state.settings.evalSide}`;
  select('black-controller').value = state.settings.controllers[0];
  select('white-controller').value = state.settings.controllers[1];
  $<HTMLInputElement>('black-depth').value = String(state.settings.controllerDepth[0]);
  $<HTMLInputElement>('white-depth').value = String(state.settings.controllerDepth[1]);
  syncModeControls();
}

/** Hide controls that make no sense for computer-vs-computer modes. */
function syncModeControls(): void {
  const computer = state.computerControlled();
  $('color-group').hidden = computer;
  $('depth-group').hidden =
    state.settings.mode === 'random_vs_random' && !state.settings.useControllers;
  $('btn-start').hidden = !computer;
}

/** Fit the whole 36×36 board inside the available space (mobile-friendly). */
function fitBoard(persist = false): void {
  const wrap = document.querySelector<HTMLElement>('.board-wrap');
  const sidebar = document.querySelector<HTMLElement>('.sidebar');
  const narrow = window.matchMedia('(max-width: 900px)').matches;
  // On phones the virtual keyboard and browser chrome eat vertical space,
  // so constrain by both width and height so the whole board fits on screen.
  const availW = narrow
    ? Math.min(window.innerWidth - 24, wrap?.clientWidth ?? Infinity)
    : Math.min(
        window.innerWidth - (sidebar?.offsetWidth ?? 310) - 40,
        wrap?.clientWidth ?? Infinity,
      );
  const availH = narrow
    ? window.innerHeight - 120
    : window.innerHeight - 40;
  const available = Math.min(availW, availH);
  state.setZoom(fitZoom(Math.max(280, available)), persist);
  const zoom = $<HTMLInputElement>('zoom-range');
  zoom.value = String(Math.round(state.settings.zoom * 100));
  $('zoom-label').textContent = `${Math.round(state.settings.zoom * 100)}%`;
}

// ── Appearance panel ───────────────────────────────────────────────

const COLOR_FIELDS = [
  'boardLight',
  'boardDark',
  'bg',
  'pieceLight',
  'pieceDark',
  'pieceInk',
  'promotedInk',
  'pieceBorder',
  'coord',
  'select',
] as const;

const colorInputId = (key: (typeof COLOR_FIELDS)[number]): string =>
  `color-${key.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`)}`;

/** `<input type="color">` only accepts #rrggbb; normalise saved values. */
function asColorInput(value: string): string {
  if (/^#[0-9a-f]{6}$/i.test(value)) return value;
  const short = /^#([0-9a-f]{3})$/i.exec(value);
  if (short) return `#${[...short[1]!].map((c) => c + c).join('')}`;
  return '#000000';
}

/** Clone the active theme into a custom one before applying an edit. */
function editTheme(mutate: (theme: Theme) => Theme): void {
  const current = state.activeTheme;
  const isCustom = current.id.startsWith('custom-');
  state.addCustomTheme(
    mutate({
      ...current,
      id: isCustom ? current.id : `custom-${current.id}`,
      name: isCustom ? current.name : `${current.name} (custom)`,
      colors: { ...current.colors },
    }),
  );
  syncAppearance();
}

function syncAppearance(): void {
  const theme = state.activeTheme;
  const picker = select('theme-select');
  const themes = state.allThemes;
  const signature = themes.map((t) => `${t.id}:${t.name}`).join('|');
  if (picker.dataset['signature'] !== signature) {
    picker.dataset['signature'] = signature;
    picker.replaceChildren(
      ...themes.map((t) => {
        const option = document.createElement('option');
        option.value = t.id;
        option.textContent = t.name;
        return option;
      }),
    );
  }
  picker.value = theme.id;
  $('theme-name').textContent = theme.name;
  select('board-style-select').value = theme.boardStyle;
  select('piece-style-select').value = theme.pieceStyle;
  for (const key of COLOR_FIELDS) {
    $<HTMLInputElement>(colorInputId(key)).value = asColorInput(theme.colors[key]);
  }
  const custom = state.customThemes.some((t) => t.id === theme.id);
  const del = $<HTMLButtonElement>('btn-theme-delete');
  del.setAttribute('aria-disabled', String(!custom));
  del.title = custom ? 'Delete this imported theme' : 'Only custom themes can be deleted';
}

function setThemeMessage(text: string): void {
  $('theme-message').textContent = text;
}

function downloadTheme(): void {
  const theme = state.activeTheme;
  downloadText(state.exportThemeJson(), `taikyoku-theme-${theme.id}.json`, 'application/json');
  setThemeMessage(`Downloaded “${theme.name}” as JSON.`);
}

async function copyTheme(text: string, label: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    setThemeMessage(`${label} copied to clipboard.`);
  } catch {
    setThemeMessage('Clipboard blocked — select the JSON in the Load / share panel instead.');
  }
}

/** Reset and immediately start an automatic game (fixes "AI vs AI does nothing"). */
async function startComputerGame(): Promise<void> {
  readSettingsFromControls();
  state.setAutoPlay(false);
  await state.reset();
  state.setAutoPlay(true);
  state.announce(state.settings.mode === 'ai_vs_ai' ? 'AI vs AI started' : 'Random vs Random started', 'success');
}

$('btn-new').addEventListener('click', () => {
  readSettingsFromControls();
  state.setAutoPlay(false);
  void state.reset().then(syncModeControls);
});

$('btn-start').addEventListener('click', () => {
  if (state.settings.autoPlay) {
    state.setAutoPlay(false);
    state.announce('Game paused', 'info');
  } else {
    void startComputerGame();
  }
});

$('btn-undo').addEventListener('click', () => void state.undo(1));

$('btn-auto').addEventListener('click', () => {
  readSettingsFromControls();
  state.setAutoPlay(!state.settings.autoPlay);
});

$('btn-kanji').addEventListener('click', () => state.toggleKanji());
$('btn-flip').addEventListener('click', () => state.toggleFlip());
$('btn-drag').addEventListener('click', () => {
  state.setDragMove(!state.settings.dragMove);
  syncControlsFromSettings();
  state.announce(
    state.settings.dragMove ? 'Drag to move enabled' : 'Drag to move disabled — click-click still works',
    'info',
  );
});
$('btn-fit').addEventListener('click', () => {
  fitBoard(true);
  state.announce('Board fitted to screen', 'info');
});
$('btn-eval-bar').addEventListener('click', () => {
  state.toggleEvalBar();
  syncControlsFromSettings();
});
$('btn-legal').addEventListener('click', () => {
  state.toggleLegal();
  syncControlsFromSettings();
});
$('btn-coords').addEventListener('click', () => {
  state.toggleCoords();
  syncControlsFromSettings();
});
$('btn-theme-load').addEventListener('click', () => {
  $<HTMLInputElement>('theme-import-file').click();
});
$('btn-eval-side').addEventListener('click', () => {
  state.toggleEvalSide();
  syncControlsFromSettings();
});

// ── Players panel (per-side controllers) ────────────────────────────
select('black-controller').addEventListener('change', (event) => {
  state.setController(0, (event.target as HTMLSelectElement).value as ControllerKind);
  syncModeControls();
});
select('white-controller').addEventListener('change', (event) => {
  state.setController(1, (event.target as HTMLSelectElement).value as ControllerKind);
  syncModeControls();
});
$<HTMLInputElement>('black-depth').addEventListener('change', (event) => {
  state.setControllerDepth(0, Number((event.target as HTMLInputElement).value));
});
$<HTMLInputElement>('white-depth').addEventListener('change', (event) => {
  state.setControllerDepth(1, Number((event.target as HTMLInputElement).value));
});

// ── Appearance: themes, piece/board styles, loader ──────────────────
select('theme-select').addEventListener('change', (event) => {
  state.setTheme((event.target as HTMLSelectElement).value);
  syncAppearance();
});
select('board-style-select').addEventListener('change', (event) => {
  const value = (event.target as HTMLSelectElement).value as Theme['boardStyle'];
  editTheme((t) => ({ ...t, boardStyle: value }));
});
select('piece-style-select').addEventListener('change', (event) => {
  const value = (event.target as HTMLSelectElement).value as Theme['pieceStyle'];
  editTheme((t) => ({ ...t, pieceStyle: value }));
});
for (const key of COLOR_FIELDS) {
  $<HTMLInputElement>(colorInputId(key)).addEventListener('input', (event) => {
    const value = (event.target as HTMLInputElement).value;
    editTheme((t) => ({ ...t, colors: { ...t.colors, [key]: value } }));
  });
}
$('btn-theme-delete').addEventListener('click', () => {
  if (state.customThemes.some((t) => t.id === state.settings.theme)) {
    const name = state.activeTheme.name;
    state.deleteCustomTheme(state.settings.theme);
    setThemeMessage(`Deleted “${name}”.`);
    syncAppearance();
  }
});
$('btn-theme-export').addEventListener('click', downloadTheme);
$('btn-theme-copy').addEventListener('click', () => void copyTheme(state.exportThemeJson(), 'Theme JSON'));
$('btn-theme-template').addEventListener('click', () =>
  void copyTheme(JSON.stringify(themeTemplate(), null, 2), 'Theme template'),
);
$('btn-theme-reset').addEventListener('click', () => {
  state.resetTheme();
  setThemeMessage('Theme reset to Auto.');
  syncAppearance();
});
$('btn-theme-format').addEventListener('click', () => repoDialog.showModal());
$<HTMLInputElement>('theme-import-file').addEventListener('change', async (event) => {
  const file = (event.target as HTMLInputElement).files?.[0];
  if (!file) return;
  const result = state.importThemeJson(await file.text());
  setThemeMessage(result.ok ? `Loaded theme “${result.name}”.` : (result.error ?? 'Import failed.'));
  syncAppearance();
  (event.target as HTMLInputElement).value = '';
});
$('btn-theme-import').addEventListener('click', () => {
  const json = $<HTMLTextAreaElement>('theme-import-json').value;
  if (!json.trim()) {
    setThemeMessage('Paste theme JSON or choose a .json file first.');
    return;
  }
  const result = state.importThemeJson(json);
  setThemeMessage(result.ok ? `Loaded theme “${result.name}”.` : (result.error ?? 'Import failed.'));
  syncAppearance();
});

state.subscribe(() => {
  syncAppearance();
  syncModeControls();
});

// ── Game library ───────────────────────────────────────────────────
$('games-filter').addEventListener('input', () => updatePanels(state));
$('btn-games-save').addEventListener('click', () => {
  state.saveToLibrary($<HTMLInputElement>('games-name').value);
  $<HTMLInputElement>('games-name').value = '';
});
$('btn-games-load').addEventListener('click', () => {
  const name = $<HTMLSelectElement>('games-list').value;
  if (name) void state.loadFromLibrary(name);
});
$('btn-games-delete').addEventListener('click', () => {
  const name = $<HTMLSelectElement>('games-list').value;
  if (name) state.deleteFromLibrary(name);
});

// ── Analysis + review panels ───────────────────────────────────────
$('btn-analysis-start').addEventListener('click', () => state.startAnalysis());
$('btn-analysis-stop').addEventListener('click', () => state.stopAnalysis());
$('btn-analysis-restart').addEventListener('click', () => {
  state.setAnalysisSetting('depth', Number($<HTMLInputElement>('analysis-depth').value) || 4);
  state.setAnalysisSetting('lines', Number($<HTMLInputElement>('analysis-lines').value) || 3);
  state.setAnalysisSetting('cpuPercent', Number($<HTMLInputElement>('analysis-cpu').value) || 100);
  state.restartAnalysis();
});
$<HTMLInputElement>('analysis-cpu').addEventListener('input', (event) => {
  const value = Number((event.target as HTMLInputElement).value);
  $('analysis-cpu-out').textContent = `${value}%`;
  state.setAnalysisSetting('cpuPercent', value);
});

$('btn-review-back').addEventListener('click', () => {
  state.analysisArrows = [];
  void state.undo(1);
});
$('btn-review-forward').addEventListener('click', () => {
  state.analysisArrows = [];
  void state.forward(1);
});
$('btn-review-goto').addEventListener('click', () => {
  state.analysisArrows = [];
  void state.gotoPly(Number($<HTMLInputElement>('review-goto').value) || 0);
});
$<HTMLInputElement>('review-slider').addEventListener('change', (event) => {
  state.analysisArrows = [];
  void state.gotoPly(Number((event.target as HTMLInputElement).value));
});

// Native dialog: the browser makes the rest of the page inert and traps focus.
const helpDialog = $<HTMLDialogElement>('help-dialog');
const repoDialog = $<HTMLDialogElement>('repo-dialog');
$('btn-help').addEventListener('click', () => helpDialog.showModal());
$('help-close').addEventListener('click', () => helpDialog.close());
$('btn-repo-info').addEventListener('click', () => repoDialog.showModal());
$('repo-close').addEventListener('click', () => repoDialog.close());
$('btn-analyze').addEventListener('click', () => state.toggleAnalysis());
$('btn-ai-move').addEventListener('click', () => void state.aiMove());

$<HTMLInputElement>('zoom-range').addEventListener('input', (event) => {
  const value = Number((event.target as HTMLInputElement).value) / 100;
  state.setZoom(value);
  $('zoom-label').textContent = `${Math.round(state.settings.zoom * 100)}%`;
});

select('mode-select').addEventListener('change', () => {
  state.setUseControllers(false);
  readSettingsFromControls();
  syncModeControls();
  if (state.computerControlled()) {
    state.announce('Two computer players: press ▶ Start game to begin.', 'info');
  }
});
select('color-select').addEventListener('change', readSettingsFromControls);
select('ai-depth').addEventListener('change', readSettingsFromControls);

// ── Position (TSFEN) panel ────────────────────────────────────────

const tsfenBox = $<HTMLTextAreaElement>('tsfen-box');

$('btn-save').addEventListener('click', async () => {
  const saved = await state.save();
  if (saved && document.activeElement !== tsfenBox) tsfenBox.value = saved.tsfen;
});

$('btn-load').addEventListener('click', async () => {
  readSettingsFromControls();
  const tsfen = tsfenBox.value.trim();
  if (!tsfen) {
    state.announce('Paste a TSFEN string first', 'error');
    return;
  }
  state.setAutoPlay(false);
  await state.load(tsfen);
});

$('btn-copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(tsfenBox.value);
    state.announce('TSFEN copied to clipboard', 'success');
  } catch {
    tsfenBox.select();
    state.announce('Clipboard blocked — text selected, press Ctrl+C', 'error');
  }
});

$('btn-download').addEventListener('click', () => {
  const filename = `taikyoku-move-${state.board?.move_number ?? 1}.tsfen`;
  downloadText(tsfenBox.value, filename, 'text/plain');
  state.announce('TSFEN downloaded', 'success');
});

// ── Game export ───────────────────────────────────────────────────

function exportGame(format: GameFormat): void {
  const board = state.board;
  if (!board) {
    state.announce('No game to export yet', 'error');
    return;
  }

  const now = new Date();
  const options = { exportedAt: now, engine: state.engineInfo };
  const contents =
    format === 'json'
      ? serializeGameFile(buildGameFile(board, options))
      : buildPgn(board, options);
  const type = format === 'json' ? 'application/json' : 'application/x-chess-pgn';
  downloadText(contents, gameFileName(now, board.move_number, format), type);

  const plies = board.move_log.length;
  state.announce(
    `Game exported as ${format.toUpperCase()} (${plies} ${plies === 1 ? 'ply' : 'plies'})`,
    'success',
  );
}

$('btn-export-game').addEventListener('click', () => exportGame('json'));
$('btn-export-game-pgn').addEventListener('click', () => exportGame('pgn'));

// ── Piece index (browsable lexicon from the generated piece database) ──

const piecesFilter = $<HTMLInputElement>('pieces-filter');
const piecesList = $('pieces-list');
let piecesQuery = '';

function renderPieces(): void {
  renderPieceIndex(piecesList, piecesQuery, (piece) => {
    renderPieceDetail(piecesList, piece, () => {
      piecesQuery = piecesFilter.value;
      renderPieces();
    });
  });
}

piecesFilter.addEventListener('input', () => {
  piecesQuery = piecesFilter.value;
  renderPieces();
});

// Render the full lexicon on boot (empty query = all piece types).
renderPieces();

piecesList.addEventListener('click', (event: MouseEvent) => {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  const button = target.closest('button');
  const abbrev = button?.dataset['piece'];
  if (!abbrev) return;
  const piece = pieceByAbbrev(abbrev);
  if (piece) renderPieceDetail(piecesList, piece, () => renderPieces());
});

// ── Developer tools ───────────────────────────────────────────────

/** Toggle the developer-tools panel (keyboard: D). */
const devPanel = document.querySelector('.dev-tools') as HTMLElement | null;
let devVisible = false;

function toggleDevTools(): void {
  if (!devPanel) return;
  devVisible = !devVisible;
  devPanel.hidden = !devVisible;
  state.announce(devVisible ? 'Developer tools shown' : 'Developer tools hidden', 'info');
  if (devVisible) void refreshDiagnostics();
}

let logFilter: 'error' | 'warn' | 'info' = 'info';
let autoRefresh = false;
let autoTimer: number | null = null;
let lastLogs: Awaited<ReturnType<typeof fetchLogs>> | null = null;

/** Draw nps / score / hashfull over the last searches on a canvas. */
function drawSearchChart(): void {
  const canvas = document.getElementById('dev-search-chart') as HTMLCanvasElement | null;
  const out = document.getElementById('dev-search-stats');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const { width: w, height: h } = canvas;
  ctx.clearRect(0, 0, w, h);
  const history = state.searchHistory;
  const last = history.at(-1);
  if (out) out.textContent = last ? `${history.length} searches · last ${describeSearch(last)}` : 'No searches yet';
  if (history.length < 2) return;
  const colors = ['#38bdf8', '#4ade80', '#fbbf24']; // score, nps, TT fill
  const series = telemetrySeries(history);
  ctx.lineWidth = 1.5;
  series.forEach((values, s) => {
    ctx.strokeStyle = colors[s]!;
    ctx.beginPath();
    values.forEach((v, i) => {
      const x = (i / Math.max(1, values.length - 1)) * (w - 4) + 2;
      const y = h - 3 - ((v + 1) / 2) * (h - 6);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();
  });
  ctx.fillStyle = '#64748b';
  ctx.font = '8px sans-serif';
  ctx.fillText('score', 4, 10);
  ctx.fillText('nps', 40, 10);
  ctx.fillText('TT', 68, 10);
}

/** Render the cached logs with the active level filter. */
function renderLogs(): void {
  const el = document.getElementById('dev-logs');
  if (!el || !lastLogs) return;
  const rank = { error: 3, warn: 2, info: 1, debug: 0 };
  const shown = lastLogs.entries.filter((e) => rank[e['level']] >= rank[logFilter]);
  el.textContent = shown.length
    ? shown
        .map(
          (e) =>
            `${new Date(e.ts_ms).toLocaleTimeString()} ${e.level.toUpperCase().padEnd(5)} ` +
            `[${e.request_id}] ${e.target}: ${e.message}`,
        )
        .join('\n')
    : `No ${logFilter}+ entries (${lastLogs.total} buffered)`;
}

// Keep the telemetry chart live while diagnostics are open.
state.subscribe(() => {
  if (devVisible) drawSearchChart();
});

/** Load the server's public config and the most recent structured logs. */
async function refreshDiagnostics(): Promise<void> {
  const configEl = document.getElementById('dev-config');
  try {
    const [config, logs, gpu] = await Promise.all([
      fetchConfig(),
      fetchLogs(50),
      fetchGpu(),
    ]);
    const gpuEl = document.getElementById('dev-gpu');
    if (gpuEl) {
      gpuEl.textContent = gpu.detect_enabled
        ? `GPU: ${gpu.adapters.length} adapter(s) · ${gpu.adapters.map((a) => `${a.name} (${a.backend})`).join(', ') || 'none'}`
        : 'GPU: detection off — rebuild with --features gpu-detect';
      gpuEl.title = gpu.report;
    }
    if (configEl) {
      configEl.textContent =
        `v${config.version} · ${config.sessions ? 'sessions' : 'shared'} (${config.anon_policy}) · ` +
        `body ≤ ${(config.max_body_bytes / 1024).toFixed(0)} KiB · ` +
        `search ≤ ${config.max_concurrent_searches} · ` +
        `log ring ${config.log_capacity}${config.log_file_enabled ? ' + file' : ''}`;
    }
    lastLogs = logs;
    renderLogs();
    drawSearchChart();
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    const el = document.getElementById('dev-logs');
    if (el) el.textContent = `Diagnostics unavailable: ${message}`;
  }
}

// ── Engine tools (native <details> disclosure) ─────────────────────

function toolOutput(text: string): void {
  const el = document.getElementById('engine-tool-output');
  if (el) el.textContent = text;
}

$('btn-perft').addEventListener('click', async () => {
  const depth = Number($<HTMLInputElement>('perft-depth').value) || 2;
  toolOutput('Running perft…');
  try {
    const result = await fetchPerft(depth);
    toolOutput(
      `perft(${result.depth}) = ${result.nodes.toLocaleString()} nodes in ${result.time_ms} ms`,
    );
  } catch (err) {
    toolOutput(`Perft failed: ${err instanceof Error ? err.message : String(err)}`);
  }
});

$('btn-analyze-depth').addEventListener('click', async () => {
  const depth = Math.min(MAX_AI_DEPTH, Number($<HTMLInputElement>('analyze-depth').value) || 2);
  toolOutput('Analyzing…');
  try {
    const result = await runAnalysis(depth);
    toolOutput(
      `d${result.depth}: score ${result.score} · ${result.nodes.toLocaleString()} nodes · ${result.time_ms} ms`,
    );
    void state.init();
  } catch (err) {
    toolOutput(`Analysis failed: ${err instanceof Error ? err.message : String(err)}`);
  }
});

$<HTMLInputElement>('wasm-net').addEventListener('change', async (event) => {
  const file = (event.target as HTMLInputElement).files?.[0];
  if (!file) return;
  try {
    const { wasmLoadNetwork } = await import('./api/wasm');
    await wasmLoadNetwork(new Uint8Array(await file.arrayBuffer()));
    state.announce(`NNUE loaded in WASM: ${file.name}`, 'success');
    void state.init();
  } catch (err) {
    state.announce(`NNUE load failed: ${err instanceof Error ? err.message : String(err)}`, 'error');
  }
});

$('btn-refresh-eval').addEventListener('click', async () => {
  try {
    const info = await fetchEval();
    toolOutput(`Eval ${info.eval_score} · material ${info.material_score} · ${info.black_pieces}/${info.white_pieces} pieces`);
  } catch (err) {
    toolOutput(`Eval failed: ${err instanceof Error ? err.message : String(err)}`);
  }
});

$('btn-refresh-diag').addEventListener('click', () => {
  toolOutput('Refreshing config, GPU and logs…');
  void refreshDiagnostics().then(() => toolOutput('Diagnostics refreshed.'));
});

/** Map each dev button to the make/Cargo target it runs. */
const devTargets: Record<string, string> = {
  'dev-nnue-pack': 'make nnue-pack   (zstd-compress nets/tk.tkn + sha256)',
  'dev-nnue-parity': 'make nnue-parity   (dump positions + parity_gate.py)',
  'dev-version-race': 'make version-race   (play current vs older commit)',
  'dev-strength': 'make strength   (Elo ladder vs depth d-1)',
  'dev-coverage': 'make coverage   (dataset coverage analyzer)',
  'dev-calibration': 'make calibration   (bucket calibration analyzer)',
};

document
  .getElementById('dev-refresh-logs')
  ?.addEventListener('click', () => void refreshDiagnostics());
document.getElementById('dev-export-logs')?.addEventListener('click', () => {
  const blob = new Blob([JSON.stringify(lastLogs, null, 2)], { type: 'application/json' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = `taikyoku-logs-${Date.now()}.json`;
  a.click();
  URL.revokeObjectURL(a.href);
  state.announce('Logs exported', 'success');
});
document.getElementById('dev-toggle-auto')?.addEventListener('click', (event) => {
  autoRefresh = !autoRefresh;
  const btn = event.currentTarget as HTMLButtonElement;
  btn.textContent = `Auto: ${autoRefresh ? 'on' : 'off'}`;
  btn.setAttribute('aria-pressed', String(autoRefresh));
  if (autoRefresh) {
    autoTimer = window.setInterval(() => void refreshDiagnostics(), 5000);
  } else if (autoTimer !== null) {
    window.clearInterval(autoTimer);
    autoTimer = null;
  }
});
document.querySelectorAll<HTMLButtonElement>('.dev-filter button').forEach((btn) => {
  btn.addEventListener('click', () => {
    logFilter = btn.dataset['level'] as typeof logFilter;
    document.querySelectorAll('.dev-filter button').forEach((b) => b.setAttribute('aria-pressed', 'false'));
    btn.setAttribute('aria-pressed', 'true');
    renderLogs();
  });
});
document.getElementById('dev-copy-config')?.addEventListener('click', () => {
  void fetchConfig().then((cfg) => {
    void navigator.clipboard.writeText(JSON.stringify(cfg, null, 2)).then(() => {
      state.announce('Server config copied', 'success');
    });
  });
});

Object.entries(devTargets).forEach(([id, cmd]) => {
  const btn = document.getElementById(id) as HTMLButtonElement | null;
  if (!btn) return;
  btn.addEventListener('click', () => {
    navigator.clipboard.writeText(cmd).then(() => {
      state.announce(`Copied: ${cmd}`, 'success');
    });
  });
});

// ── Keyboard shortcuts ────────────────────────────────────────────

document.addEventListener('keydown', (event) => {
  const target = event.target as HTMLElement | null;
  if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')) {
    return;
  }
  if (event.ctrlKey || event.metaKey || event.altKey) return;

  switch (event.key.toLowerCase()) {
    case 'n':
      readSettingsFromControls();
      state.setAutoPlay(false);
      void state.reset();
      break;
    case 'u':
      void state.undo(1);
      break;
    case 'a':
      readSettingsFromControls();
      state.setAutoPlay(!state.settings.autoPlay);
      break;
    case 'k':
      state.toggleKanji();
      break;
    case 'f':
      state.toggleFlip();
      break;
    case ' ':
      event.preventDefault();
      void state.aiMove();
      break;
    case '+':
    case '=':
      state.setZoom(Math.min(MAX_ZOOM, state.settings.zoom + 0.1));
      syncControlsFromSettings();
      break;
    case '-':
      state.setZoom(Math.max(MIN_ZOOM, state.settings.zoom - 0.1));
      syncControlsFromSettings();
      break;
    case 'd':
      toggleDevTools();
      break;
    case '?':
      helpDialog.showModal();
      break;
    default:
      break;
  }
});

// ── Go ────────────────────────────────────────────────────────────

/** Pick the backend before the first state fetch, then boot the UI as usual. */
async function bootstrap(): Promise<void> {
  const requested = new URLSearchParams(location.search).get('engine');
  const isTauri =
    '__TAURI_INTERNALS__' in window || location.protocol === 'tauri:';
  let useWasm = requested === 'wasm';

  if (isTauri && requested !== 'wasm') {
    // Tauri uses the native Rust engine through invoke. It must never fall
    // back to the browser WASM backend unless explicitly requested for a
    // diagnostic comparison.
    const { createTauriBackend } = await import('./api/tauri');
    setApiBackend(createTauriBackend());
    const badge = document.getElementById('engine-mode');
    if (badge) {
      badge.hidden = false;
      badge.textContent = 'NATIVE';
    }
  } else if (requested !== 'wasm' && requested !== 'server') {
    // Auto mode: prefer the server, fall back to WASM when it is unreachable
    // (e.g. GitHub Pages where /api/* does not exist).
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 1500);
    try {
      const response = await fetch('/api/health', { signal: controller.signal });
      const health = (await response.json()) as { ok?: boolean };
      useWasm = !response.ok || health.ok !== true;
    } catch {
      useWasm = true;
    } finally {
      window.clearTimeout(timer);
    }
  }

  if (useWasm) {
    const { createWasmBackend } = await import('./api/wasm');
    setApiBackend(await createWasmBackend());
    const badge = document.getElementById('engine-mode');
    if (badge) {
      badge.hidden = false;
      badge.textContent = 'WASM';
    }
    const netRow = document.getElementById('wasm-net-row');
    if (netRow) netRow.hidden = false;
  } else if (!isTauri || requested === 'wasm') {
    setApiBackend(null);
  }

  syncControlsFromSettings();
  // Give phones the whole board without horizontal panning by default; the
  // zoom slider and Fit button are still available afterwards.
  if (window.matchMedia('(max-width: 900px)').matches) fitBoard();

  // Re-fit when the viewport changes (phone rotation, keyboard show/hide,
  // desktop resize) so the board always fills the available space.
  let fitThrottle = 0;
  const refit = () => {
    if (!window.matchMedia('(max-width: 900px)').matches) return;
    const now = Date.now();
    if (now - fitThrottle < 150) return;
    fitThrottle = now;
    fitBoard();
  };
  window.addEventListener('resize', refit, { passive: true });
  window.addEventListener('orientationchange', refit);

  syncAppearance();
  await state.init();
  if (isTauri && requested !== 'wasm') {
    state.announce('Native Tauri engine', 'success');
  } else if (useWasm) {
    state.announce('WebAssembly mode — no server required', 'success');
  }
}

void bootstrap().catch((err: unknown) => {
  const status = document.getElementById('status');
  if (status) {
    status.textContent = `⚠️ Error: ${err instanceof Error ? err.message : String(err)} — neither the Rust server nor the WASM engine could start.`;
  }
  console.error('Failed to initialize game:', err);
});
