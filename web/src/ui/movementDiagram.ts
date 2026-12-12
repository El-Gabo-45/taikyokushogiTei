/**
 * Piece movement diagrams.
 *
 * The GitHub Pages piece reference draws a small board per piece. This module
 * does the same from the engine's own movement descriptors (no hand-written
 * per-piece tables): sliding rays, jumps, hook movers, lion area moves, range
 * capture and igui. Directions and jump deltas use the engine's Black-side
 * convention (`0 = N`, forward = up).
 */

import type { PieceInfo } from "../types/board";

export interface MovementPattern {
	/** Merged sliding rays as `[direction, range]`; `0` means unlimited. */
	slides: [number, number][];
	/** Jump destinations as `[deltaRow, deltaCol]`. */
	jumps: [number, number][];
	hook: "orthogonal" | "diagonal" | null;
	area: number;
	rangeCapture: number[];
	igui: boolean;
}

/** Engine direction constants → screen deltas (x right, y down). */
const DIR_VECTORS: readonly (readonly [number, number])[] = [
	[0, -1], // N
	[1, -1], // NE
	[1, 0], // E
	[1, 1], // SE
	[0, 1], // S
	[-1, 1], // SW
	[-1, 0], // W
	[-1, -1], // NW
];

const SVG_NS = "http://www.w3.org/2000/svg";

/** Unique marker ids: several diagrams can live on one page at once. */
let diagramSeq = 0;

/** Normalise the engine's slide list (it can repeat a direction). */
export function movementPatternFrom(piece: PieceInfo): MovementPattern {
	const byDir = new Map<number, number>();
	for (const [dir, range] of piece.slides ?? []) {
		if (!Number.isInteger(dir) || dir < 0 || dir > 7) continue;
		const next = Math.max(range, 0);
		const current = byDir.get(dir);
		if (current === undefined || next === 0) {
			byDir.set(dir, next);
		} else if (current !== 0) {
			byDir.set(dir, Math.max(current, next));
		}
	}
	return {
		slides: [...byDir.entries()].sort((a, b) => a[0] - b[0]),
		jumps: (piece.jumps ?? []).filter(
			([dr, dc]) =>
				Number.isFinite(dr) && Number.isFinite(dc) && (dr !== 0 || dc !== 0),
		),
		hook: piece.hook ?? null,
		area: piece.area ?? 0,
		rangeCapture: [...new Set(piece.range_capture ?? [])]
			.filter((d) => d >= 0 && d <= 7)
			.sort(),
		igui: piece.has_igui,
	};
}

/** Number of squares from the centre that the diagram must cover. */
export function diagramRadius(pattern: MovementPattern, cap = 5): number {
	let radius = 1;
	for (const [, range] of pattern.slides) {
		radius = Math.max(radius, range === 0 ? cap : Math.min(range, cap));
	}
	for (const [dr, dc] of pattern.jumps) {
		radius = Math.max(
			radius,
			Math.min(cap, Math.max(Math.abs(dr), Math.abs(dc))),
		);
	}
	if (pattern.area > 0) radius = Math.max(radius, Math.min(cap, pattern.area));
	if (pattern.hook) radius = Math.max(radius, 2);
	return Math.max(1, Math.min(cap, radius));
}

const DIRECTION_NAMES = [
	"N",
	"NE",
	"E",
	"SE",
	"S",
	"SW",
	"W",
	"NW",
] as const;

/**
 * Exact movement breakdown, mirroring the native inspector's mono text:
 * one line per descriptor (slides, jumps, hook, lion area, range capture,
 * igui). Returns an empty string when the piece only needs the diagram.
 */
export function describeMovementDetails(piece: PieceInfo): string {
	const pattern = movementPatternFrom(piece);
	const lines: string[] = [];
	if (pattern.slides.length) {
		lines.push(
			`Slides: ${pattern.slides
				.map(
					([dir, range]) =>
						`${DIRECTION_NAMES[dir] ?? "?"}${range === 0 ? "∞" : range}`,
				)
				.join(", ")}`,
		);
	}
	if (pattern.jumps.length) {
		lines.push(
			`Jumps: ${pattern.jumps.map(([dr, dc]) => `(${dr},${dc})`).join(" ")}`,
		);
	}
	if (pattern.hook) lines.push(`Hook: ${pattern.hook}`);
	if (pattern.area > 0) lines.push(`Lion area: ${pattern.area} step(s)`);
	if (pattern.rangeCapture.length) {
		lines.push(
			`Range capture: ${pattern.rangeCapture
				.map((dir) => DIRECTION_NAMES[dir] ?? "?")
				.join(", ")}`,
		);
	}
	if (pattern.igui) lines.push("Igui: yes");
	return lines.join("\n");
}

/** Short human-readable summary used as the diagram's accessible name. */
export function describeMovement(pattern: MovementPattern): string {
	const parts: string[] = [];
	const steps = pattern.slides.filter(([, range]) => range === 1).length;
	const slides = pattern.slides.length - steps;
	const jumpCount = pattern.jumps.length;
	if (steps) parts.push(`${steps} ${steps === 1 ? "step" : "steps"}`);
	if (slides)
		parts.push(`${slides} slide ${slides === 1 ? "direction" : "directions"}`);
	if (jumpCount)
		parts.push(`${jumpCount} ${jumpCount === 1 ? "jump" : "jumps"}`);
	if (pattern.rangeCapture.length) parts.push("range capture");
	if (pattern.hook) parts.push(`${pattern.hook} hook`);
	if (pattern.area > 0) parts.push(`area ×${pattern.area}`);
	if (pattern.igui) parts.push("igui");
	return parts.length ? parts.join(" · ") : "no movement";
}

/**
 * Build the diagram for a piece. Returns a wrapper with the SVG plus a short
 * symbol legend, so callers only have to append one node.
 */
export function createMovementDiagram(
	piece: PieceInfo,
	glyph: string,
): HTMLDivElement {
	const pattern = movementPatternFrom(piece);
	const radius = diagramRadius(pattern);
	const cell = 22;
	const size = cell * (radius * 2 + 1);
	const center = (radius + 0.5) * cell;

	const wrap = document.createElement("div");
	wrap.className = "movement-diagram";

	const svg = document.createElementNS(SVG_NS, "svg");
	svg.setAttribute("viewBox", `0 0 ${size} ${size}`);
	svg.setAttribute("role", "img");
	svg.setAttribute("aria-label", `${piece.name}: ${describeMovement(pattern)}`);
	// Native caps the board at 210dp but shrinks it for short-range pieces
	// (22dp per square), so small diagrams do not get blown up into coarse
	// 3×3 grids. Mirror that sizing here.
	svg.style.width = `min(100%, ${Math.min(210, size)}px)`;
	svg.classList.add("movement-diagram-svg");

	const title = document.createElementNS(SVG_NS, "title");
	title.textContent = `${piece.name}: ${describeMovement(pattern)}`;
	svg.appendChild(title);

	// Arrowheads for unlimited slides and range captures. Ids are unique per
	// diagram because the detail view and the inspector can both be visible.
	const arrowId = `md-arrow-${++diagramSeq}`;
	const captureArrowId = `md-arrow-capture-${diagramSeq}`;
	const defs = document.createElementNS(SVG_NS, "defs");
	for (const [id, className] of [
		[arrowId, "md-arrow-normal"],
		[captureArrowId, "md-arrow-capture"],
	] as const) {
		const marker = document.createElementNS(SVG_NS, "marker");
		marker.setAttribute("id", id);
		marker.setAttribute("viewBox", "0 0 8 8");
		marker.setAttribute("refX", "7");
		marker.setAttribute("refY", "4");
		marker.setAttribute("markerWidth", "5");
		marker.setAttribute("markerHeight", "5");
		marker.setAttribute("orient", "auto-start-reverse");
		const path = document.createElementNS(SVG_NS, "path");
		path.setAttribute("d", "M0,0 L8,4 L0,8 z");
		path.classList.add(className);
		marker.appendChild(path);
		defs.appendChild(marker);
	}
	svg.appendChild(defs);

	const board = document.createElementNS(SVG_NS, "rect");
	board.setAttribute("x", "0.5");
	board.setAttribute("y", "0.5");
	board.setAttribute("width", String(size - 1));
	board.setAttribute("height", String(size - 1));
	board.setAttribute("rx", "4");
	board.classList.add("md-board");
	svg.appendChild(board);

	// Grid lines.
	for (let i = 1; i < radius * 2 + 1; i++) {
		const offset = i * cell;
		const vertical = document.createElementNS(SVG_NS, "line");
		vertical.setAttribute("x1", String(offset));
		vertical.setAttribute("x2", String(offset));
		vertical.setAttribute("y1", "0");
		vertical.setAttribute("y2", String(size));
		vertical.classList.add("md-grid");
		svg.appendChild(vertical);

		const horizontal = document.createElementNS(SVG_NS, "line");
		horizontal.setAttribute("x1", "0");
		horizontal.setAttribute("x2", String(size));
		horizontal.setAttribute("y1", String(offset));
		horizontal.setAttribute("y2", String(offset));
		horizontal.classList.add("md-grid");
		svg.appendChild(horizontal);
	}

	const point = (dx: number, dy: number): [number, number] => [
		center + dx * cell,
		center + dy * cell,
	];

	// Range-capture rays first, so ordinary slide lines stay readable on top.
	for (const dir of pattern.rangeCapture) {
		const vector = DIR_VECTORS[dir];
		if (!vector) continue;
		const [ux, uy] = vector;
		const [x2, y2] = point(ux * radius, uy * radius);
		const line = document.createElementNS(SVG_NS, "line");
		line.setAttribute("x1", String(center));
		line.setAttribute("y1", String(center));
		line.setAttribute("x2", String(x2));
		line.setAttribute("y2", String(y2));
		line.setAttribute("marker-end", `url(#${captureArrowId})`);
		line.classList.add("md-capture");
		svg.appendChild(line);
	}

	// Sliding moves: a circle for one step, a line for longer rays.
	for (const [dir, range] of pattern.slides) {
		const vector = DIR_VECTORS[dir];
		if (!vector) continue;
		const [ux, uy] = vector;
		const steps = range === 0 ? radius : Math.min(range, radius);
		if (steps <= 0) continue;
		const [x2, y2] = point(ux * steps, uy * steps);
		if (steps === 1) {
			const dot = document.createElementNS(SVG_NS, "circle");
			dot.setAttribute("cx", String(x2));
			dot.setAttribute("cy", String(y2));
			dot.setAttribute("r", "4");
			dot.classList.add("md-step");
			svg.appendChild(dot);
			continue;
		}
		const line = document.createElementNS(SVG_NS, "line");
		line.setAttribute("x1", String(center));
		line.setAttribute("y1", String(center));
		line.setAttribute("x2", String(x2));
		line.setAttribute("y2", String(y2));
		if (range === 0 || range > radius) {
			// Unlimited rays, and finite rays longer than the drawing area, get an
			// arrow so the diagram never implies a stop at the capped radius.
			line.setAttribute("marker-end", `url(#${arrowId})`);
			line.classList.add("md-unlimited");
		} else {
			const end = document.createElementNS(SVG_NS, "circle");
			end.setAttribute("cx", String(x2));
			end.setAttribute("cy", String(y2));
			end.setAttribute("r", "2.5");
			end.classList.add("md-range-end");
			svg.appendChild(end);
		}
		line.classList.add("md-slide");
		svg.appendChild(line);
	}

	// Jumps are drawn as stars on their destination square.
	for (const [dr, dc] of pattern.jumps) {
		const [x, y] = point(dc, dr);
		const star = document.createElementNS(SVG_NS, "text");
		star.setAttribute("x", String(x));
		star.setAttribute("y", String(y));
		star.setAttribute("text-anchor", "middle");
		star.setAttribute("dominant-baseline", "central");
		star.classList.add("md-jump");
		star.textContent = "☆";
		svg.appendChild(star);
	}

	// Centre piece token.
	const token = document.createElementNS(SVG_NS, "circle");
	token.setAttribute("cx", String(center));
	token.setAttribute("cy", String(center));
	token.setAttribute("r", String(cell * 0.42));
	token.classList.add("md-token");
	svg.appendChild(token);

	// Stack the kanji vertically, as on the board, and shrink long glyphs so
	// four-character forms (e.g. Mocking Bird) still fit inside the token.
	const label = document.createElementNS(SVG_NS, "text");
	label.setAttribute("x", String(center));
	label.setAttribute("text-anchor", "middle");
	label.classList.add("md-glyph");
	const chars = [...glyph];
	const fontSize = Math.min(cell * 0.55, (cell * 0.78) / (chars.length * 0.92));
	const line = fontSize * 0.92;
	const startY = center - ((chars.length - 1) * line) / 2;
	label.setAttribute("font-size", String(fontSize));
	chars.forEach((ch, index) => {
		const span = document.createElementNS(SVG_NS, "tspan");
		span.setAttribute("x", String(center));
		span.setAttribute("y", String(startY + index * line));
		span.setAttribute("dominant-baseline", "central");
		span.textContent = ch;
		label.appendChild(span);
	});
	svg.appendChild(label);

	wrap.appendChild(svg);

	const legend = document.createElement("p");
	legend.className = "movement-legend";
	const symbols = ["○ step", "— slide", "☆ jump"];
	if (pattern.rangeCapture.length) symbols.push("orange = range capture");
	if (pattern.area > 0) symbols.push(`area ×${pattern.area}`);
	if (pattern.hook) symbols.push(`${pattern.hook} hook`);
	if (pattern.igui) symbols.push("igui");
	legend.textContent = symbols.join(" · ");
	wrap.appendChild(legend);

	// Mono breakdown under the diagram, same content as the native inspector.
	const detailsText = describeMovementDetails(piece);
	if (detailsText) {
		const details = document.createElement("pre");
		details.className = "movement-details";
		details.textContent = detailsText;
		wrap.appendChild(details);
	}

	return wrap;
}

/**
 * Draw `piece` into `container`, skipping the work when the same piece is
 * already displayed (the inspector calls this on every state change).
 */
export function paintMovementDiagram(
	container: HTMLElement,
	piece: PieceInfo,
	glyph: string,
): void {
	const signature = `${piece.abbrev}|${glyph}`;
	if (container.dataset["movement"] === signature) return;
	container.dataset["movement"] = signature;
	container.replaceChildren(createMovementDiagram(piece, glyph));
	container.hidden = false;
}
