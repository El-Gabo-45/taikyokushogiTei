/**
 * Updates the sidebar DOM panels from the game state.
 *
 * Everything is written with `textContent` (never HTML injection) and the
 * move log/score chart are only rebuilt when their contents change.
 */

import type { GameState } from '../game/state';
import { pieceKanji } from '../data/kanji';
import type { Theme } from '../game/themes';
import { drawToken } from './renderer';
import { paintMovementDiagram } from './movementDiagram';
import { pieceGlyph } from './pieces';
import {
  chartPoints,
  describeResult,
  evalBarShare,
  formatNodes,
  formatScore,
  sideName,
} from '../game/view';

const $ = <T extends HTMLElement = HTMLElement>(id: string): T | null =>
  document.getElementById(id) as T | null;

function setText(id: string, text: string): void {
  const el = $(id);
  if (el && el.textContent !== text) el.textContent = text;
}

function setDisabled(id: string, disabled: boolean): void {
  const el = $<HTMLButtonElement>(id);
  if (el) el.setAttribute('aria-disabled', String(disabled));
}

let lastLogSignature = '';

export function updatePanels(state: GameState): void {
  const board = state.board;
  if (!board) return;

  // ── Info section ──────────────────────────────────────────
  setText('info-turn', sideName(board.side_to_move));
  setText('info-move', String(board.move_number));
  setText('info-black', String(board.black_pieces));
  setText('info-white', String(board.white_pieces));
  setText('info-score', formatScore(board.material_score));
  setText('info-eval', formatScore(board.eval_score));
  setText('info-progress', `${board.no_progress_plies} / 1000`);

  const statusMsg = $('status-msg');
  if (statusMsg) {
    const fallback = board.game_result
      ? describeResult(board.game_result)
      : board.game_over
        ? 'Game over'
        : '—';
    const message = state.message?.text ?? fallback;
    const kind = state.message?.kind ?? (board.game_over ? 'success' : 'info');
    statusMsg.textContent = message;
    statusMsg.className = `status-msg ${kind}`;
  }

  setText(
    'status',
    `${sideName(board.side_to_move)} to move · ${board.black_pieces} vs ${board.white_pieces} pieces · move ${board.move_number}`,
  );
  setText('busy', state.busy ? '● thinking…' : '');

  // ── Optional evaluation bar ────────────────────────────────
  const evalBar = $('eval-bar');
  if (evalBar) {
    evalBar.hidden = !state.settings.showEvalBar;
    if (state.settings.showEvalBar) {
      const blackPct = evalBarShare(board.material_score);
      const black = $('eval-bar-black');
      const white = $('eval-bar-white');
      if (black) black.style.height = `${blackPct}%`;
      if (white) white.style.height = `${100 - blackPct}%`;
      evalBar.classList.toggle('flipped', state.settings.flip);
      evalBar.classList.toggle('side-left', state.settings.evalSide === 'left');
      evalBar.setAttribute('aria-label', `Material balance: Black ${formatScore(board.material_score)}`);
      setText('eval-bar-label', formatScore(board.material_score));
    }
  }

  // ── Engine panel ──────────────────────────────────────────
  const search = state.lastSearch;
  setText('search-depth', search ? `d${search.depth}` : '—');
  setText('search-score', search ? formatScore(search.score) : '—');
  setText('search-nodes', search ? formatNodes(search.nodes) : '—');
  setText('search-time', search ? `${search.time_ms} ms` : '—');

  const engine = state.engineInfo;
  setText('engine-version', engine ? engine.version : '—');
  setText('engine-backend', engine ? engine.eval_backend : '—');
  setText('engine-hash', engine ? `${engine.hash_mb} MB` : '—');
  setText('engine-pieces', engine ? `${engine.piece_types} types` : '—');
  setText(
    'engine-techniques',
    engine ? `${engine.search_techniques.length} enabled` : '—',
  );

  // ── Piece inspector ───────────────────────────────────────
  updateInspector(state);

  // ── Move log ──────────────────────────────────────────────
  const signature = `${board.move_log.length}:${board.move_log.at(-1) ?? ''}`;
  if (signature !== lastLogSignature) {
    lastLogSignature = signature;
    const log = $('move-log');
    if (log) {
      const fragment = document.createDocumentFragment();
      for (const entry of board.move_log) {
        const row = document.createElement('div');
        row.className = 'entry';
        row.textContent = entry;
        fragment.appendChild(row);
      }
      if (board.move_log.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'entry empty';
        empty.textContent = 'No moves yet';
        fragment.appendChild(empty);
      }
      log.replaceChildren(fragment);
      log.scrollTop = log.scrollHeight;
    }
  }

  // ── Score chart ───────────────────────────────────────────
  drawScoreChart(board.score_history);
  updateGamesPanel(state);
  updateSearchTree(state);
  updateAnalysisPanel(state);
  updateReviewPanel(state);

  // ── Toolbar state ─────────────────────────────────────────
  const autoBtn = $('btn-auto');
  if (autoBtn) {
    autoBtn.setAttribute('aria-pressed', String(state.settings.autoPlay));
    autoBtn.textContent = state.settings.autoPlay ? 'Stop' : 'Auto';
    autoBtn.classList.toggle('active', state.settings.autoPlay);
  }
  const kanjiBtn = $('btn-kanji');
  if (kanjiBtn) {
    kanjiBtn.setAttribute('aria-pressed', String(state.settings.useKanji));
    kanjiBtn.textContent = state.settings.useKanji ? 'Kanji' : 'English';
  }
  const flipBtn = $('btn-flip');
  if (flipBtn) {
    flipBtn.setAttribute('aria-pressed', String(state.settings.flip));
    flipBtn.textContent = state.settings.flip ? 'Flip ↺' : 'Flip';
  }

  const startBtn = $('btn-start');
  if (startBtn) {
    startBtn.hidden = !state.computerControlled();
    startBtn.textContent = state.settings.autoPlay ? '⏹ Stop game' : '▶ Start game';
    startBtn.setAttribute('aria-pressed', String(state.settings.autoPlay));
    startBtn.classList.toggle('active', state.settings.autoPlay);
  }
  const dragBtn = $('btn-drag');
  if (dragBtn) {
    dragBtn.setAttribute('aria-pressed', String(state.settings.dragMove));
    dragBtn.textContent = state.settings.dragMove ? 'Drag: on' : 'Drag: off';
  }

  setDisabled('btn-undo', board.move_log.length === 0);
  const analyzeBtn = $('btn-analyze');
  if (analyzeBtn) {
    analyzeBtn.setAttribute('aria-pressed', String(state.analysisActive));
    analyzeBtn.classList.toggle('active', state.analysisActive);
    analyzeBtn.textContent = state.analysisActive ? 'Stop analysis' : 'Analyze';
  }
  setDisabled('btn-ai-move', state.busy || board.game_over);
  setDisabled('btn-load', state.busy);

  // ── Position textarea ─────────────────────────────────────
  const tsfen = $<HTMLTextAreaElement>('tsfen-box');
  if (tsfen && document.activeElement !== tsfen) {
    tsfen.value = board.tsfen;
  }
}

function moveLabel(m: { from?: [number, number] | null; to: [number, number] }): string {
  const from = m.from ?? [0, 0];
  return `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}`;
}

function updateGamesPanel(state: GameState): void {
  setText('games-count', String(state.games.length));
  const list = $<HTMLSelectElement>('games-list');
  if (!list) return;
  const filter = $<HTMLInputElement>('games-filter')?.value.trim().toLowerCase() ?? '';
  const shown = state.games.filter((g) => g.name.toLowerCase().includes(filter));
  const signature = shown.map((g) => g.name).join('|') + '/' + list.value;
  if (list.dataset['signature'] !== signature) {
    list.dataset['signature'] = signature;
    list.replaceChildren(
      ...shown.map((g) => {
        const option = document.createElement('option');
        option.value = g.name;
        option.textContent = g.name;
        return option;
      }),
    );
    if (shown.length && !shown.some((g) => g.name === list.value)) {
      list.value = shown[0]?.name ?? '';
    }
  }
  setDisabled('btn-games-load', !list.value || state.busy);
  setDisabled('btn-games-delete', !list.value);
}

function updateSearchTree(state: GameState): void {
  const root = $('search-tree');
  if (!root) return;
  const scored = state.analysisRootMoves;
  const signature = scored.map((c) => `${moveLabel(c.mv)}:${c.score}`).join('|');
  if (root.dataset['signature'] === signature) return;
  root.dataset['signature'] = signature;
  if (!scored.length) {
    const hint = document.createElement('p');
    hint.className = 'hint';
    hint.textContent = 'No search yet.';
    root.replaceChildren(hint);
    return;
  }
  const list = document.createElement('ul');
  scored.forEach((candidate, index) => {
    const li = document.createElement('li');
    const details = document.createElement('details');
    if (index === 0) details.open = true;
    const summary = document.createElement('summary');
    summary.textContent = `${moveLabel(candidate.mv)} · `;
    const score = document.createElement('span');
    score.className = 'score';
    score.textContent = String(candidate.score);
    summary.append(score);
    if (index === 0) {
      const tag = document.createElement('span');
      tag.className = 'tag';
      tag.textContent = ' best';
      summary.append(tag);
    }
    details.append(summary);
    const child = document.createElement('div');
    child.textContent = `depth ${state.analysisSettings.depth} · ${candidate.mv.promotion ? 'promotion' : 'normal'}`;
    details.append(child);
    li.append(details);
    list.append(li);
  });
  root.replaceChildren(list);
}

function updateAnalysisPanel(state: GameState): void {
  setText('analysis-status', state.analysisStatus);
  setText(
    'analysis-pv',
    state.analysisPv.length
      ? `PV: ${state.analysisPv
          .map((m) => {
            const from = m.from ?? [0, 0];
            return `${from[0]},${from[1]}→${m.to[0]},${m.to[1]}`;
          })
          .join('  ')}`
      : 'No principal variation yet.',
  );
  const list = $('analysis-candidates');
  if (list) {
    const candidates = state.analysisRootMoves;
    const wanted = candidates
      .map((c) => `${moveLabel(c.mv)}:${c.score}`)
      .join('|');
    if (list.dataset['signature'] !== wanted) {
      list.dataset['signature'] = wanted;
      list.replaceChildren(
        ...candidates.map((c, i) => {
          const li = document.createElement('li');
          if (i === 0) li.classList.add('best');
          li.textContent = `${moveLabel(c.mv)} · ${c.score}`;
          return li;
        }),
      );
    }
  }
  setDisabled('btn-analysis-start', state.analysisActive || state.busy);
  setDisabled('btn-analysis-stop', !state.analysisActive);
}

function updateReviewPanel(state: GameState): void {
  const ply = state.board?.move_log.length ?? 0;
  const total = Math.max(state.timelineLen, ply);
  setText('review-ply', `ply ${ply}/${total}`);
  const slider = $<HTMLInputElement>('review-slider');
  if (slider && document.activeElement !== slider) {
    slider.max = String(total);
    slider.value = String(ply);
  }
  const goto = $<HTMLInputElement>('review-goto');
  if (goto && document.activeElement !== goto) goto.value = String(ply);
  setDisabled('btn-review-back', ply === 0 || state.busy);
  setDisabled('btn-review-forward', state.busy);
}

function updateInspector(state: GameState): void {
  const inspection = state.inspection;
  const hint = $('inspect-hint');
  if (!inspection) {
    setText('inspect-title', '—');
    setText('inspect-name', 'Click a piece');
    setText('inspect-abbrev', '');
    setText('inspect-value', '');
    setText('inspect-promotes', '');
    setText('inspect-betza', '');
    setText('inspect-tags', '');
    setInspectorMovement(null, null);
    if (hint) hint.textContent = 'Hover/click any piece to inspect its movement data.';
    drawPiecePreview(null, state.activeTheme);
    return;
  }

  const { piece, info, square } = inspection;
  drawPiecePreview(piece, state.activeTheme);
  setInspectorMovement($('inspect-movement'), info);
  setText('inspect-title', `(${square[0]}, ${square[1]}) · ${sideName(piece.color)}`);
  setText('inspect-name', info?.name ?? piece.name);
  setText('inspect-abbrev', `[${piece.piece}]`);
  setText('inspect-value', `value ${info?.value ?? piece.value}`);
  setText(
    'inspect-promotes',
    info?.promotes_to ? `promotes to ${info.promotes_to}` : 'no promotion',
  );
  setText('inspect-betza', info?.betza ? `Betza: ${info.betza}` : '');

  const tags: string[] = [];
  if (piece.is_royal || info?.is_royal) tags.push('royal');
  if (info) {
    if (info.slide_directions > 0) tags.push(`${info.slide_directions} slides`);
    if (info.jump_destinations > 0) tags.push(`${info.jump_destinations} jumps`);
    if (info.area_steps > 0) tags.push(`area ×${info.area_steps}`);
    if (info.has_hook) tags.push('hook');
    if (info.has_range_capture) tags.push('range capture');
    if (info.has_igui) tags.push('igui');
  }
  setText('inspect-tags', tags.join(' · '));
  if (hint) hint.textContent = info ? '' : 'Loading movement data…';
}

/** Movement diagram shown under the inspector metadata (hidden until loaded). */
function setInspectorMovement(
  container: HTMLElement | null,
  info: import('../types/board').PieceInfo | null,
): void {
  if (!container) return;
  if (!info) {
    container.hidden = true;
    container.replaceChildren();
    delete container.dataset['movement'];
    return;
  }
  paintMovementDiagram(container, info, pieceGlyph(info.abbrev));
}

/** Enlarged token of the inspected piece, using the same renderer as the board. */
function drawPiecePreview(
  piece: import('../types/board').CellData | null,
  theme: Theme,
): void {
  const canvas = $<HTMLCanvasElement>('inspect-piece');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  if (!piece) {
    ctx.fillStyle = '#888';
    ctx.font = '11px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText('—', canvas.width / 2, canvas.height / 2);
    return;
  }
  const abbrev = piece.piece;
  const promoted = abbrev.startsWith('+');
  drawToken(
    ctx,
    4,
    4,
    canvas.width - 8,
    piece.color,
    promoted,
    pieceKanji(promoted ? abbrev.slice(1) : abbrev),
    theme.pieceStyle,
    theme.colors,
  );
}

/** Click/drag the material chart to review the position at that ply. */
export function bindScoreChartScrub(state: GameState): void {
  const canvas = $<HTMLCanvasElement>('score-chart');
  if (!canvas) return;
  let dragging = false;
  const plyAt = (event: PointerEvent): number => {
    const rect = canvas.getBoundingClientRect();
    const ratio = rect.width > 0 ? (event.clientX - rect.left) / rect.width : 0;
    const last = Math.max(0, (state.board?.score_history.length ?? 1) - 1);
    return Math.round(Math.min(1, Math.max(0, ratio)) * last);
  };
  canvas.addEventListener('pointerdown', (event) => {
    dragging = true;
    canvas.setPointerCapture(event.pointerId);
  });
  canvas.addEventListener('pointerup', (event) => {
    if (!dragging) return;
    dragging = false;
    void state.gotoPly(plyAt(event));
  });
  canvas.addEventListener('pointercancel', () => {
    dragging = false;
  });
}

function drawScoreChart(history: number[]): void {
  const canvas = $<HTMLCanvasElement>('score-chart');
  if (!canvas) return;
  const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
  const cssWidth = canvas.clientWidth || 220;
  const cssHeight = canvas.clientHeight || 64;
  if (canvas.width !== Math.round(cssWidth * dpr) || canvas.height !== Math.round(cssHeight * dpr)) {
    canvas.width = Math.round(cssWidth * dpr);
    canvas.height = Math.round(cssHeight * dpr);
  }
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.clearRect(0, 0, cssWidth, cssHeight);

  // Zero line.
  ctx.strokeStyle = 'rgba(255,255,255,0.15)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, cssHeight / 2);
  ctx.lineTo(cssWidth, cssHeight / 2);
  ctx.stroke();

  if (history.length === 0) return;
  const points = chartPoints(history, cssWidth, cssHeight, 4);
  ctx.strokeStyle = '#4a90d9';
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  points.forEach((p, i) => (i === 0 ? ctx.moveTo(p.x, p.y) : ctx.lineTo(p.x, p.y)));
  ctx.stroke();

  const last = points[points.length - 1];
  if (!last) return;
  ctx.fillStyle = (history[history.length - 1] ?? 0) >= 0 ? '#5cb85c' : '#d9534f';
  ctx.beginPath();
  ctx.arc(last.x, last.y, 2.5, 0, Math.PI * 2);
  ctx.fill();
}
