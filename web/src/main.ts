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

import "./styles/index.css";

import { setApiBackend } from "./api/client";
import {
	buildGameFile,
	buildPgn,
	type GameFormat,
	gameFileName,
	serializeGameFile,
} from "./game/export";
import { type ControllerKind, GameState, type Mode } from "./game/state";
import { type Theme, themeTemplate } from "./game/themes";
import { fitZoom, MAX_ZOOM, MIN_ZOOM } from "./game/view";
import { Controller } from "./ui/controller";
import { setupDiagnostics } from "./ui/diagnostics";
import { bindScoreChartScrub, updatePanels } from "./ui/panel";
import {
	pieceByAbbrev,
	renderPieceDetail,
	renderPieceIndex,
} from "./ui/pieces";
import { initializeUpdateNotice } from "./ui/updateNotice";

// ── Bootstrap ──────────────────────────────────────────────────────

const canvas = document.getElementById("board-canvas") as HTMLCanvasElement;
const ctx = canvas.getContext("2d");
if (!ctx) throw new Error("2D canvas context is not available in this browser");

const state = new GameState();
const overlay = document.getElementById(
	"board-overlay",
) as HTMLCanvasElement | null;
// Constructed for side effects: binds events & subscribes to state.
new Controller(canvas, ctx, state, overlay);
bindScoreChartScrub(state);

// Update DOM panels whenever the game state changes.
state.subscribe(() => updatePanels(state));

/** Apply the active theme's page scheme without overriding root font size.
 *  The board/piece colours are applied by the renderer via RenderOptions.theme. */
function applyTheme(): void {
	const scheme = state.activeTheme.scheme;
	if (scheme === "auto") document.documentElement.removeAttribute("data-theme");
	else document.documentElement.setAttribute("data-theme", scheme);
	// Keep the mobile browser chrome in sync with the page (pure metadata).
	const meta = document.querySelector<HTMLMetaElement>(
		'meta[name="theme-color"]',
	);
	if (meta) {
		const bg = getComputedStyle(document.documentElement)
			.getPropertyValue("--bg")
			.trim();
		if (bg) meta.content = bg;
	}
}
state.subscribe(applyTheme);
applyTheme();

/** One polite live region announces board changes to assistive technology. */
let lastAnnouncement = "";
state.subscribe(() => {
	const parts: string[] = [];
	if (state.message) parts.push(state.message.text);
	if (state.board) {
		parts.push(
			`Move ${state.board.move_number}, ${state.board.side_to_move === 0 ? "Black" : "White"} to move.`,
		);
		if (state.selectedSq) {
			parts.push(
				`Selected row ${state.selectedSq[0] + 1}, column ${state.selectedSq[1] + 1}.`,
			);
		}
	}
	parts.push(
		`Cursor row ${state.cursor[0] + 1}, column ${state.cursor[1] + 1}.`,
	);
	const text = parts.join(" ");
	if (text !== lastAnnouncement) {
		lastAnnouncement = text;
		$("a11y-status").textContent = text;
	}
});

const $ = <T extends HTMLElement = HTMLElement>(id: string): T =>
	document.getElementById(id) as T;
const select = (id: string): HTMLSelectElement => $<HTMLSelectElement>(id);

/** Start a browser download for generated text (TSFEN, JSON, PGN…). */
function downloadText(contents: string, filename: string, type: string): void {
	const blob = new Blob([contents], { type });
	const url = URL.createObjectURL(blob);
	const link = document.createElement("a");
	link.href = url;
	link.download = filename;
	link.click();
	URL.revokeObjectURL(url);
}

// ── Toolbar ────────────────────────────────────────────────────────

function readSettingsFromControls(): void {
	state.settings.mode = select("mode-select").value as Mode;
	state.settings.humanColor = Number(select("color-select").value) as 0 | 1;
	state.settings.aiDepth = Number(select("ai-depth").value);
}

function syncControlsFromSettings(): void {
	select("mode-select").value = state.settings.mode;
	select("color-select").value = String(state.settings.humanColor);
	select("ai-depth").value = String(state.settings.aiDepth);
	const zoom = $<HTMLInputElement>("zoom-range");
	zoom.value = String(Math.round(state.settings.zoom * 100));
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
	$("btn-eval-bar").setAttribute(
		"aria-pressed",
		String(state.settings.showEvalBar),
	);
	$("btn-legal").setAttribute("aria-pressed", String(state.settings.showLegal));
	$("btn-coords").setAttribute(
		"aria-pressed",
		String(state.settings.showCoords),
	);
	$("btn-eval-side").textContent = `Eval: ${state.settings.evalSide}`;
	select("black-controller").value = state.settings.controllers[0];
	select("white-controller").value = state.settings.controllers[1];
	$<HTMLInputElement>("black-depth").value = String(
		state.settings.controllerDepth[0],
	);
	$<HTMLInputElement>("white-depth").value = String(
		state.settings.controllerDepth[1],
	);
	syncModeControls();
}

/** Hide controls that make no sense for computer-vs-computer modes. */
function syncModeControls(): void {
	const computer = state.computerControlled();
	$("color-group").hidden = computer;
	$("depth-group").hidden =
		state.settings.mode === "random_vs_random" &&
		!state.settings.useControllers;
	$("btn-start").hidden = !computer;
}

/** Fit the whole 36×36 board inside the available space (mobile-friendly). */
function fitBoard(persist = false): void {
	const wrap = document.querySelector<HTMLElement>(".board-wrap");
	const sidebar = document.querySelector<HTMLElement>(".sidebar");
	const narrow = window.matchMedia("(max-width: 900px)").matches;
	// On phones the virtual keyboard and browser chrome eat vertical space,
	// so constrain by both width and height so the whole board fits on screen.
	const availW = narrow
		? Math.min(window.innerWidth - 24, wrap?.clientWidth ?? Infinity)
		: Math.min(
				window.innerWidth - (sidebar?.offsetWidth ?? 310) - 40,
				wrap?.clientWidth ?? Infinity,
			);
	const availH = narrow ? window.innerHeight - 120 : window.innerHeight - 40;
	const available = Math.min(availW, availH);
	state.setZoom(fitZoom(Math.max(280, available)), persist);
	const zoom = $<HTMLInputElement>("zoom-range");
	zoom.value = String(Math.round(state.settings.zoom * 100));
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
}

// ── Appearance panel ───────────────────────────────────────────────

const COLOR_FIELDS = [
	"boardLight",
	"boardDark",
	"bg",
	"grid",
	"pieceLight",
	"pieceDark",
	"pieceInk",
	"promotedInk",
	"pieceBorder",
	"coord",
	"select",
	"legalEmpty",
	"legalCapture",
	"lastMove",
	"hover",
	"inspect",
] as const;

type ColorKey = (typeof COLOR_FIELDS)[number];

const cssKey = (key: ColorKey): string =>
	key.replace(/[A-Z]/g, (m) => `-${m.toLowerCase()}`);
const colorInputId = (key: ColorKey): string => `color-${cssKey(key)}`;
const colorPreviewId = (key: ColorKey): string => `preview-${cssKey(key)}`;

/** CSS colours accepted by the theme schema, including alpha highlights. */
const CSS_COLOR = /^(#[0-9a-f]{3,8}|rgba?\([^)]*\)|[a-zA-Z]+)$/i;

function isCssColor(value: string): boolean {
	const trimmed = value.trim();
	return trimmed.length > 0 && trimmed.length <= 64 && CSS_COLOR.test(trimmed);
}

/** Paint a compact two-tone preview of a theme. */
function paintThemeSwatch(element: HTMLElement, theme: Theme): void {
	element.style.background = `linear-gradient(135deg, ${theme.colors.boardLight} 0 50%, ${theme.colors.boardDark} 50% 100%)`;
	element.style.borderColor = theme.colors.select;
}

/** `<input type="color">` only accepts #rrggbb; normalise saved values. */
function asColorInput(value: string): string {
	if (/^#[0-9a-f]{6}$/i.test(value)) return value;
	const short = /^#([0-9a-f]{3})$/i.exec(value);
	if (short?.[1]) {
		return `#${[...short[1]].map((c) => c + c).join("")}`;
	}
	return "#000000";
}

/** Clone the active theme into a custom one before applying an edit. */
function editTheme(mutate: (theme: Theme) => Theme): void {
	const current = state.activeTheme;
	const isCustom = current.id.startsWith("custom-");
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

/** Colours that make a theme recognisable in the gallery preview. */
const PREVIEW_COLORS = [
	"boardLight",
	"boardDark",
	"bg",
	"pieceLight",
	"pieceDark",
	"select",
] as const satisfies ReadonlyArray<ColorKey>;

/** A compact gallery of swatch cards; the active theme is marked by colour. */
function renderThemeGallery(themes: readonly Theme[], activeId: string): void {
	const gallery = $("theme-gallery");
	const signature = themes
		.map(
			(t) =>
				`${t.id}|${t.name}|${t.boardStyle}|${t.pieceStyle}|${PREVIEW_COLORS.map((k) => t.colors[k]).join(",")}`,
		)
		.join("~");
	if (gallery.dataset["signature"] !== signature) {
		gallery.dataset["signature"] = signature;
		gallery.replaceChildren(
			...themes.map((theme) => {
				const card = document.createElement("button");
				card.type = "button";
				card.className = "theme-card";
				card.dataset["themeId"] = theme.id;
				card.title = `Use ${theme.name}`;
				const preview = document.createElement("span");
				preview.className = "theme-preview";
				preview.setAttribute("aria-hidden", "true");
				for (const key of PREVIEW_COLORS) {
					const cell = document.createElement("span");
					cell.style.background = theme.colors[key];
					preview.append(cell);
				}
				const label = document.createElement("span");
				label.className = "theme-card-name";
				label.textContent = theme.name;
				card.append(preview, label);
				return card;
			}),
		);
	}
	for (const card of gallery.querySelectorAll<HTMLButtonElement>(
		"button[data-theme-id]",
	)) {
		const active = card.dataset["themeId"] === activeId;
		card.setAttribute("aria-pressed", String(active));
		card.classList.toggle("is-active", active);
	}
}

function syncAppearance(): void {
	const theme = state.activeTheme;
	const picker = select("theme-select");
	const themes = state.allThemes;
	const signature = themes.map((t) => `${t.id}:${t.name}`).join("|");
	if (picker.dataset["signature"] !== signature) {
		picker.dataset["signature"] = signature;
		picker.replaceChildren(
			...themes.map((t) => {
				const option = document.createElement("option");
				option.value = t.id;
				option.textContent = t.name;
				return option;
			}),
		);
	}
	picker.value = theme.id;
	$("theme-name").textContent = theme.name;
	paintThemeSwatch($("theme-swatch"), theme);
	renderThemeGallery(themes, theme.id);
	select("board-style-select").value = theme.boardStyle;
	select("piece-style-select").value = theme.pieceStyle;
	for (const key of COLOR_FIELDS) {
		const input = $<HTMLInputElement>(colorInputId(key));
		if (input.type === "color") {
			input.value = asColorInput(theme.colors[key]);
		} else {
			input.value = theme.colors[key];
		}
		const preview = document.getElementById(colorPreviewId(key));
		if (preview) preview.style.background = theme.colors[key];
	}
	const custom = state.customThemes.some((t) => t.id === theme.id);
	const del = $<HTMLButtonElement>("btn-theme-delete");
	del.disabled = !custom;
	del.setAttribute("aria-disabled", String(!custom));
	del.title = custom
		? "Delete this imported theme"
		: "Only custom themes can be deleted";
}

function setThemeMessage(text: string): void {
	$("theme-message").textContent = text;
}

function downloadTheme(): void {
	const theme = state.activeTheme;
	downloadText(
		state.exportThemeJson(),
		`taikyoku-theme-${theme.id}.json`,
		"application/json",
	);
	setThemeMessage(`Downloaded “${theme.name}” as JSON.`);
}

async function copyTheme(text: string, label: string): Promise<void> {
	try {
		await navigator.clipboard.writeText(text);
		setThemeMessage(`${label} copied to clipboard.`);
	} catch {
		setThemeMessage(
			"Clipboard blocked — select the JSON in the Load / share panel instead.",
		);
	}
}

/** Reset and immediately start an automatic game (fixes "AI vs AI does nothing"). */
async function startComputerGame(): Promise<void> {
	readSettingsFromControls();
	state.setAutoPlay(false);
	await state.reset();
	state.setAutoPlay(true);
	state.announce(
		state.settings.mode === "ai_vs_ai"
			? "AI vs AI started"
			: "Random vs Random started",
		"success",
	);
}

$("btn-new").addEventListener("click", () => {
	readSettingsFromControls();
	state.setAutoPlay(false);
	void state.reset().then(syncModeControls);
});

$("btn-start").addEventListener("click", () => {
	if (state.settings.autoPlay) {
		state.setAutoPlay(false);
		state.announce("Game paused", "info");
	} else {
		void startComputerGame();
	}
});

$("btn-undo").addEventListener("click", () => void state.undo(1));

$("btn-auto").addEventListener("click", () => {
	readSettingsFromControls();
	state.setAutoPlay(!state.settings.autoPlay);
});

$("btn-kanji").addEventListener("click", () => state.toggleKanji());
$("btn-flip").addEventListener("click", () => state.toggleFlip());
$("btn-drag").addEventListener("click", () => {
	state.setDragMove(!state.settings.dragMove);
	syncControlsFromSettings();
	state.announce(
		state.settings.dragMove
			? "Drag to move enabled"
			: "Drag to move disabled — click-click still works",
		"info",
	);
});
$("btn-fit").addEventListener("click", () => {
	fitBoard(true);
	state.announce("Board fitted to screen", "info");
});
$("btn-eval-bar").addEventListener("click", () => {
	state.toggleEvalBar();
	syncControlsFromSettings();
});
$("btn-legal").addEventListener("click", () => {
	state.toggleLegal();
	syncControlsFromSettings();
});
$("btn-coords").addEventListener("click", () => {
	state.toggleCoords();
	syncControlsFromSettings();
});
$("btn-theme-load").addEventListener("click", () => {
	$<HTMLInputElement>("theme-import-file").click();
});
$("btn-eval-side").addEventListener("click", () => {
	state.toggleEvalSide();
	syncControlsFromSettings();
});

// ── Players panel (per-side controllers) ────────────────────────────
select("black-controller").addEventListener("change", (event) => {
	state.setController(
		0,
		(event.target as HTMLSelectElement).value as ControllerKind,
	);
	syncModeControls();
});
select("white-controller").addEventListener("change", (event) => {
	state.setController(
		1,
		(event.target as HTMLSelectElement).value as ControllerKind,
	);
	syncModeControls();
});
$<HTMLInputElement>("black-depth").addEventListener("change", (event) => {
	state.setControllerDepth(0, Number((event.target as HTMLInputElement).value));
});
$<HTMLInputElement>("white-depth").addEventListener("change", (event) => {
	state.setControllerDepth(1, Number((event.target as HTMLInputElement).value));
});

// ── Appearance: themes, piece/board styles, loader ──────────────────
select("theme-select").addEventListener("change", (event) => {
	state.setTheme((event.target as HTMLSelectElement).value);
	syncAppearance();
});
select("board-style-select").addEventListener("change", (event) => {
	const value = (event.target as HTMLSelectElement)
		.value as Theme["boardStyle"];
	editTheme((t) => ({ ...t, boardStyle: value }));
});
select("piece-style-select").addEventListener("change", (event) => {
	const value = (event.target as HTMLSelectElement)
		.value as Theme["pieceStyle"];
	editTheme((t) => ({ ...t, pieceStyle: value }));
});
$("theme-gallery").addEventListener("click", (event) => {
	const card = (event.target as HTMLElement).closest<HTMLButtonElement>(
		"button[data-theme-id]",
	);
	const id = card?.dataset["themeId"];
	if (id) state.setTheme(id);
	syncAppearance();
});
for (const key of COLOR_FIELDS) {
	const input = $<HTMLInputElement>(colorInputId(key));
	if (input.type === "color") {
		input.addEventListener("input", (event) => {
			const value = (event.target as HTMLInputElement).value;
			editTheme((t) => ({ ...t, colors: { ...t.colors, [key]: value } }));
		});
	} else {
		// Alpha highlights (grid, legal-move markers, last move, hover) are
		// rgba() values, which <input type="color"> cannot represent. Keep a
		// text field for them, but preview the colour live as the user types.
		input.addEventListener("input", (event) => {
			const value = (event.target as HTMLInputElement).value.trim();
			const preview = document.getElementById(colorPreviewId(key));
			if (preview && isCssColor(value)) preview.style.background = value;
		});
		input.addEventListener("change", (event) => {
			const value = (event.target as HTMLInputElement).value.trim();
			if (!isCssColor(value)) {
				setThemeMessage(
					"Use #rrggbb, rgb()/rgba(), or a CSS colour name.",
				);
				return;
			}
			editTheme((t) => ({ ...t, colors: { ...t.colors, [key]: value } }));
		});
	}
}
$("btn-theme-load-panel").addEventListener("click", () => {
	$<HTMLInputElement>("theme-import-file").click();
});
$("btn-theme-delete").addEventListener("click", () => {
	if (state.customThemes.some((t) => t.id === state.settings.theme)) {
		const name = state.activeTheme.name;
		state.deleteCustomTheme(state.settings.theme);
		setThemeMessage(`Deleted “${name}”.`);
		syncAppearance();
	}
});
$("btn-theme-export").addEventListener("click", downloadTheme);
$("btn-theme-copy").addEventListener(
	"click",
	() => void copyTheme(state.exportThemeJson(), "Theme JSON"),
);
$("btn-theme-template").addEventListener(
	"click",
	() =>
		void copyTheme(JSON.stringify(themeTemplate(), null, 2), "Theme template"),
);
$("btn-theme-reset").addEventListener("click", () => {
	state.resetTheme();
	setThemeMessage("Theme reset to Auto.");
	syncAppearance();
});
$("btn-theme-format").addEventListener("click", () => repoDialog.showModal());
$<HTMLInputElement>("theme-import-file").addEventListener(
	"change",
	async (event) => {
		const file = (event.target as HTMLInputElement).files?.[0];
		if (!file) return;
		const result = state.importThemeJson(await file.text());
		setThemeMessage(
			result.ok
				? `Loaded theme “${result.name}”.`
				: (result.error ?? "Import failed."),
		);
		syncAppearance();
		(event.target as HTMLInputElement).value = "";
	},
);
$("btn-theme-import").addEventListener("click", () => {
	const json = $<HTMLTextAreaElement>("theme-import-json").value;
	if (!json.trim()) {
		setThemeMessage("Paste theme JSON or choose a .json file first.");
		return;
	}
	const result = state.importThemeJson(json);
	setThemeMessage(
		result.ok
			? `Loaded theme “${result.name}”.`
			: (result.error ?? "Import failed."),
	);
	syncAppearance();
});

state.subscribe(() => {
	syncAppearance();
	syncModeControls();
});

// ── Game library ───────────────────────────────────────────────────
$("games-filter").addEventListener("input", () => updatePanels(state));
$("btn-games-save").addEventListener("click", () => {
	state.saveToLibrary($<HTMLInputElement>("games-name").value);
	$<HTMLInputElement>("games-name").value = "";
});
$("btn-games-load").addEventListener("click", () => {
	const name = $<HTMLSelectElement>("games-list").value;
	if (name) void state.loadFromLibrary(name);
});
$("btn-games-delete").addEventListener("click", () => {
	const name = $<HTMLSelectElement>("games-list").value;
	if (name) state.deleteFromLibrary(name);
});

// ── Analysis + review panels ───────────────────────────────────────
$("btn-analysis-start").addEventListener("click", () => state.startAnalysis());
$("btn-analysis-stop").addEventListener("click", () => state.stopAnalysis());
$("btn-analysis-restart").addEventListener("click", () => {
	state.setAnalysisSetting(
		"depth",
		Number($<HTMLInputElement>("analysis-depth").value) || 4,
	);
	state.setAnalysisSetting(
		"lines",
		Number($<HTMLInputElement>("analysis-lines").value) || 3,
	);
	state.setAnalysisSetting(
		"cpuPercent",
		Number($<HTMLInputElement>("analysis-cpu").value) || 100,
	);
	state.restartAnalysis();
});
$<HTMLInputElement>("analysis-cpu").addEventListener("input", (event) => {
	const value = Number((event.target as HTMLInputElement).value);
	$("analysis-cpu-out").textContent = `${value}%`;
	state.setAnalysisSetting("cpuPercent", value);
});

$("btn-review-back").addEventListener("click", () => {
	state.analysisArrows = [];
	void state.undo(1);
});
$("btn-review-forward").addEventListener("click", () => {
	state.analysisArrows = [];
	void state.forward(1);
});
$("btn-review-goto").addEventListener("click", () => {
	state.analysisArrows = [];
	void state.gotoPly(Number($<HTMLInputElement>("review-goto").value) || 0);
});
$<HTMLInputElement>("review-slider").addEventListener("change", (event) => {
	state.analysisArrows = [];
	void state.gotoPly(Number((event.target as HTMLInputElement).value));
});

// Native dialog: the browser makes the rest of the page inert and traps focus.
const helpDialog = $<HTMLDialogElement>("help-dialog");
const repoDialog = $<HTMLDialogElement>("repo-dialog");
$("btn-help").addEventListener("click", () => helpDialog.showModal());
$("help-close").addEventListener("click", () => helpDialog.close());
$("btn-repo-info").addEventListener("click", () => repoDialog.showModal());
$("repo-close").addEventListener("click", () => repoDialog.close());
$("btn-analyze").addEventListener("click", () => state.toggleAnalysis());
$("btn-ai-move").addEventListener("click", () => void state.aiMove());

$<HTMLInputElement>("zoom-range").addEventListener("input", (event) => {
	const value = Number((event.target as HTMLInputElement).value) / 100;
	state.setZoom(value);
	$("zoom-label").textContent = `${Math.round(state.settings.zoom * 100)}%`;
});

select("mode-select").addEventListener("change", () => {
	state.setUseControllers(false);
	readSettingsFromControls();
	syncModeControls();
	if (state.computerControlled()) {
		state.announce(
			"Two computer players: press ▶ Start game to begin.",
			"info",
		);
	}
});
select("color-select").addEventListener("change", readSettingsFromControls);
select("ai-depth").addEventListener("change", readSettingsFromControls);

// ── Position (TSFEN) panel ────────────────────────────────────────

const tsfenBox = $<HTMLTextAreaElement>("tsfen-box");

$("btn-save").addEventListener("click", async () => {
	const saved = await state.save();
	if (saved && document.activeElement !== tsfenBox)
		tsfenBox.value = saved.tsfen;
});

$("btn-load").addEventListener("click", async () => {
	readSettingsFromControls();
	const tsfen = tsfenBox.value.trim();
	if (!tsfen) {
		state.announce("Paste a TSFEN string first", "error");
		return;
	}
	state.setAutoPlay(false);
	await state.load(tsfen);
});

$("btn-copy").addEventListener("click", async () => {
	try {
		await navigator.clipboard.writeText(tsfenBox.value);
		state.announce("TSFEN copied to clipboard", "success");
	} catch {
		tsfenBox.select();
		state.announce("Clipboard blocked — text selected, press Ctrl+C", "error");
	}
});

$("btn-download").addEventListener("click", () => {
	const filename = `taikyoku-move-${state.board?.move_number ?? 1}.tsfen`;
	downloadText(tsfenBox.value, filename, "text/plain");
	state.announce("TSFEN downloaded", "success");
});

// ── Game export ───────────────────────────────────────────────────

function exportGame(format: GameFormat): void {
	const board = state.board;
	if (!board) {
		state.announce("No game to export yet", "error");
		return;
	}

	const now = new Date();
	const options = { exportedAt: now, engine: state.engineInfo };
	const contents =
		format === "json"
			? serializeGameFile(buildGameFile(board, options))
			: buildPgn(board, options);
	const type =
		format === "json" ? "application/json" : "application/x-chess-pgn";
	downloadText(contents, gameFileName(now, board.move_number, format), type);

	const plies = board.move_log.length;
	state.announce(
		`Game exported as ${format.toUpperCase()} (${plies} ${plies === 1 ? "ply" : "plies"})`,
		"success",
	);
}

$("btn-export-game").addEventListener("click", () => exportGame("json"));
$("btn-export-game-pgn").addEventListener("click", () => exportGame("pgn"));

// ── Piece index (browsable lexicon from the generated piece database) ──

const piecesFilter = $<HTMLInputElement>("pieces-filter");
const piecesList = $("pieces-list");
let piecesQuery = "";

function renderPieces(): void {
	renderPieceIndex(piecesList, piecesQuery, (piece) => {
		renderPieceDetail(piecesList, piece, () => {
			piecesQuery = piecesFilter.value;
			renderPieces();
		});
	});
}

piecesFilter.addEventListener("input", () => {
	piecesQuery = piecesFilter.value;
	renderPieces();
});

// Render the full lexicon on boot (empty query = all piece types).
renderPieces();

piecesList.addEventListener("click", (event: MouseEvent) => {
	const target = event.target;
	if (!(target instanceof HTMLElement)) return;
	const button = target.closest("button");
	const abbrev = button?.dataset["piece"];
	if (!abbrev) return;
	const piece = pieceByAbbrev(abbrev);
	if (piece) renderPieceDetail(piecesList, piece, () => renderPieces());
});

// ── Developer tools ───────────────────────────────────────────────

/** Toggle the developer-tools panel (keyboard: D). */
const { toggleDevTools } = setupDiagnostics(state, $);

// ── Keyboard shortcuts ────────────────────────────────────────────

document.addEventListener("keydown", (event) => {
	const target = event.target as HTMLElement | null;
	if (
		target &&
		(target.tagName === "INPUT" ||
			target.tagName === "TEXTAREA" ||
			target.tagName === "SELECT")
	) {
		return;
	}
	if (event.ctrlKey || event.metaKey || event.altKey) return;

	switch (event.key.toLowerCase()) {
		case "n":
			readSettingsFromControls();
			state.setAutoPlay(false);
			void state.reset();
			break;
		case "u":
			void state.undo(1);
			break;
		case "a":
			readSettingsFromControls();
			state.setAutoPlay(!state.settings.autoPlay);
			break;
		case "k":
			state.toggleKanji();
			break;
		case "f":
			state.toggleFlip();
			break;
		case " ":
			event.preventDefault();
			void state.aiMove();
			break;
		case "+":
		case "=":
			state.setZoom(Math.min(MAX_ZOOM, state.settings.zoom + 0.1));
			syncControlsFromSettings();
			break;
		case "-":
			state.setZoom(Math.max(MIN_ZOOM, state.settings.zoom - 0.1));
			syncControlsFromSettings();
			break;
		case "d":
			toggleDevTools();
			break;
		case "?":
			helpDialog.showModal();
			break;
		default:
			break;
	}
});

// ── Go ────────────────────────────────────────────────────────────

/** Pick the backend before the first state fetch, then boot the UI as usual. */
async function bootstrap(): Promise<void> {
	const requested = new URLSearchParams(location.search).get("engine");
	const isTauri =
		"__TAURI_INTERNALS__" in window || location.protocol === "tauri:";
	let useWasm = requested === "wasm";

	if (isTauri && requested !== "wasm") {
		// Tauri uses the native Rust engine through invoke. It must never fall
		// back to the browser WASM backend unless explicitly requested for a
		// diagnostic comparison.
		const { createTauriBackend } = await import("./api/tauri");
		setApiBackend(createTauriBackend());
		const badge = document.getElementById("engine-mode");
		if (badge) {
			badge.hidden = false;
			badge.textContent = "NATIVE";
		}
	} else if (requested !== "wasm" && requested !== "server") {
		// Auto mode: prefer the server, fall back to WASM when it is unreachable
		// (e.g. GitHub Pages where /api/* does not exist).
		const controller = new AbortController();
		const timer = window.setTimeout(() => controller.abort(), 1500);
		try {
			const response = await fetch("/api/health", {
				signal: controller.signal,
			});
			const health = (await response.json()) as { ok?: boolean };
			useWasm = !response.ok || health.ok !== true;
		} catch {
			useWasm = true;
		} finally {
			window.clearTimeout(timer);
		}
	}

	if (useWasm) {
		const { createWasmBackend } = await import("./api/wasm");
		setApiBackend(await createWasmBackend());
		const badge = document.getElementById("engine-mode");
		if (badge) {
			badge.hidden = false;
			badge.textContent = "WASM";
		}
		const netRow = document.getElementById("wasm-net-row");
		if (netRow) netRow.hidden = false;
	} else if (!isTauri || requested === "wasm") {
		setApiBackend(null);
	}

	syncControlsFromSettings();
	// Give phones the whole board without horizontal panning by default; the
	// zoom slider and Fit button are still available afterwards.
	if (window.matchMedia("(max-width: 900px)").matches) fitBoard();

	// Re-fit when the viewport changes (phone rotation, keyboard show/hide,
	// desktop resize) so the board always fills the available space.
	let fitThrottle = 0;
	const refit = () => {
		if (!window.matchMedia("(max-width: 900px)").matches) return;
		const now = Date.now();
		if (now - fitThrottle < 150) return;
		fitThrottle = now;
		fitBoard();
	};
	window.addEventListener("resize", refit, { passive: true });
	window.addEventListener("orientationchange", refit);

	syncAppearance();
	await state.init();
	if (isTauri && requested !== "wasm") {
		state.announce("Native Tauri engine", "success");
	} else if (useWasm) {
		state.announce("WebAssembly mode — no server required", "success");
	}
}

void initializeUpdateNotice();

void bootstrap().catch((err: unknown) => {
	const status = document.getElementById("status");
	if (status) {
		status.textContent = `⚠️ Error: ${err instanceof Error ? err.message : String(err)} — neither the Rust server nor the WASM engine could start.`;
	}
	console.error("Failed to initialize game:", err);
});
