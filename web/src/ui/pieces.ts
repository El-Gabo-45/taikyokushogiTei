/**
 * Piece database browser: renders the full piece index from the generated
 * pieces database (`web/src/data/pieces.json`, the same source behind the
 * WASM engine and the REST `/api/pieces` endpoint) into the sidebar panel.
 *
 * Ported from the GitHub Pages play page piece index
 * (https://taikyoku-shogi.github.io/play): a browsable lexicon of all 301
 * piece types, searchable by English name or kanji glyph, with a per-piece
 * detail view that carries the movement metadata and a movement diagram.
 */

import { pieceKanji } from "../data/kanji";
import piecesDb from "../data/pieces.json";
import type { PieceInfo, PieceListResponse } from "../types/board";
import { paintMovementDiagram } from "./movementDiagram";

const PIECES = piecesDb as unknown as PieceListResponse;

/** Pieces that promote into a given code, used by the detail view. */
const PROMOTED_FROM = new Map<string, string[]>();
for (const piece of PIECES.pieces) {
	if (!piece.promotes_to) continue;
	const list = PROMOTED_FROM.get(piece.promotes_to) ?? [];
	list.push(piece.abbrev);
	PROMOTED_FROM.set(piece.promotes_to, list);
}

/** Piece codes that promote into `abbrev`, sorted for stable display. */
export function promotedFrom(abbrev: string): string[] {
	return [...(PROMOTED_FROM.get(abbrev) ?? [])];
}

/** Kanji glyph for a piece code; promoted codes strip the leading `+` first. */
export function pieceGlyph(abbrev: string): string {
	const base = abbrev.startsWith("+") ? abbrev.slice(1) : abbrev;
	const glyph = pieceKanji(base);
	// Unknown glyphs fall back to the raw code so labels are never blank.
	return glyph || abbrev;
}

/** Human-readable label: `King (王将)`, `Angry Boar (嗔猪)`. */
export function pieceLabel(piece: PieceInfo): string {
	const glyph = pieceGlyph(piece.abbrev);
	return glyph === piece.abbrev ? piece.name : `${piece.name} (${glyph})`;
}

/** Lowercase haystack over the English name, kanji glyph and code. */
function haystack(piece: PieceInfo): string {
	return `${piece.name} ${pieceGlyph(piece.abbrev)} ${piece.abbrev}`.toLowerCase();
}

/** Case-insensitive substring match over name, kanji and abbreviation. */
export function filterPieces(query: string): PieceInfo[] {
	const needle = query.trim().toLowerCase();
	const out: PieceInfo[] = [];
	for (const piece of PIECES.pieces) {
		if (!needle || haystack(piece).includes(needle)) out.push(piece);
	}
	return out;
}

/** Look up a single piece by engine abbreviation (including promoted codes). */
export function pieceByAbbrev(abbrev: string): PieceInfo | undefined {
	return PIECES.pieces.find((piece) => piece.abbrev === abbrev);
}

/** Rebuild the searchable piece list (empty query = full index). */
export function renderPieceIndex(
	container: HTMLElement,
	query: string,
	onPick: (piece: PieceInfo) => void,
): void {
	const pieces = filterPieces(query);
	container.replaceChildren();
	container.classList.remove("is-detail");

	const status = document.createElement("p");
	status.className = "hint";
	status.textContent = pieces.length
		? `${pieces.length} ${pieces.length === 1 ? "piece" : "pieces"} found.`
		: "No pieces found.";
	container.appendChild(status);

	const list = document.createElement("div");
	list.className = "piece-rows";
	for (const piece of pieces) {
		const button = document.createElement("button");
		button.type = "button";
		button.className = "piece-row";
		button.dataset["piece"] = piece.abbrev;
		button.textContent = pieceLabel(piece);
		button.addEventListener("click", () => onPick(piece));
		list.appendChild(button);
	}
	container.appendChild(list);
}

/** Render the selected piece's detail view, with a Back control to the list. */
export function renderPieceDetail(
	container: HTMLElement,
	piece: PieceInfo,
	onBack: () => void,
): void {
	container.replaceChildren();
	container.classList.add("is-detail");
	container.scrollTop = 0;

	const back = document.createElement("button");
	back.type = "button";
	back.className = "pieces-back";
	back.textContent = "← Back";
	back.addEventListener("click", onBack);

	const title = document.createElement("h3");
	title.className = "piece-detail-title";
	title.textContent = `${pieceGlyph(piece.abbrev)} (${piece.name})`;

	const addRow = (
		label: string,
		value: string | HTMLElement,
	): HTMLDivElement => {
		const row = document.createElement("div");
		row.className = "info-row";
		const labelEl = document.createElement("span");
		labelEl.className = "label";
		labelEl.textContent = label;
		const valueEl = document.createElement("span");
		valueEl.className = "value";
		if (typeof value === "string") valueEl.textContent = value;
		else valueEl.appendChild(value);
		row.appendChild(labelEl);
		row.appendChild(valueEl);
		return row;
	};

	/** Inner button handled by the delegated listener in main.ts. */
	const pieceLink = (abbrev: string): HTMLButtonElement => {
		const target = pieceByAbbrev(abbrev);
		const button = document.createElement("button");
		button.type = "button";
		button.className = "piece-link";
		button.dataset["piece"] = abbrev;
		button.textContent = target ? pieceGlyph(abbrev) : abbrev;
		button.title = target?.name ?? abbrev;
		return button;
	};

	const meta = document.createElement("div");
	meta.appendChild(addRow("Abbrev", `[${piece.abbrev}]`));
	meta.appendChild(addRow("Value", `value ${piece.value}`));
	meta.appendChild(
		addRow(
			"Promotes to",
			piece.promotes_to ? pieceLink(piece.promotes_to) : "no promotion",
		),
	);

	const sources = promotedFrom(piece.abbrev);
	if (sources.length) {
		const links = document.createElement("span");
		sources.forEach((abbrev, index) => {
			if (index) links.append(", ");
			links.appendChild(pieceLink(abbrev));
		});
		meta.appendChild(addRow("Promoted from", links));
	}

	meta.appendChild(
		addRow("Betza", piece.betza ? `Betza: ${piece.betza}` : "—"),
	);

	const tags: string[] = [];
	if (piece.slide_directions > 0) tags.push(`${piece.slide_directions} slides`);
	if (piece.jump_destinations > 0)
		tags.push(`${piece.jump_destinations} jumps`);
	if (piece.area_steps > 0) tags.push(`area ×${piece.area_steps}`);
	if (piece.has_hook) tags.push("hook");
	if (piece.has_range_capture) tags.push("range capture");
	if (piece.has_igui) tags.push("igui");
	const tagRow = document.createElement("div");
	tagRow.className = "piece-tags";
	tagRow.textContent = tags.join(" · ");

	const movement = document.createElement("div");
	const movementTitle = document.createElement("h4");
	movementTitle.className = "piece-movement-title";
	movementTitle.textContent = "Movement";
	movement.appendChild(movementTitle);
	const diagram = document.createElement("div");
	movement.appendChild(diagram);
	paintMovementDiagram(diagram, piece, pieceGlyph(piece.abbrev));

	container.appendChild(back);
	container.appendChild(title);
	container.appendChild(meta);
	container.appendChild(tagRow);
	container.appendChild(movement);
}
