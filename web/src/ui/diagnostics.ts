import {
	fetchConfig,
	fetchEval,
	fetchGpu,
	fetchLogs,
	fetchPerft,
	analyze as runAnalysis,
} from "../api/client";
import type { GameState } from "../game/state";
import { MAX_AI_DEPTH } from "../game/view";
import { describeSearch, telemetrySeries } from "./telemetry";

type Dollar = <T extends HTMLElement = HTMLElement>(id: string) => T;

export function setupDiagnostics(
	state: GameState,
	$: Dollar,
): { toggleDevTools: () => void } {
	const devPanel = document.querySelector(".dev-tools") as HTMLElement | null;
	let devVisible = false;

	function toggleDevTools(): void {
		if (!devPanel) return;
		devVisible = !devVisible;
		devPanel.hidden = !devVisible;
		state.announce(
			devVisible ? "Developer tools shown" : "Developer tools hidden",
			"info",
		);
		if (devVisible) void refreshDiagnostics();
	}

	let logFilter: "error" | "warn" | "info" = "info";
	let autoRefresh = false;
	let autoTimer: number | null = null;
	let lastLogs: Awaited<ReturnType<typeof fetchLogs>> | null = null;

	/** Draw nps / score / hashfull over the last searches on a canvas. */
	function drawSearchChart(): void {
		const canvas = document.getElementById(
			"dev-search-chart",
		) as HTMLCanvasElement | null;
		const out = document.getElementById("dev-search-stats");
		if (!canvas) return;
		const ctx = canvas.getContext("2d");
		if (!ctx) return;
		const { width: w, height: h } = canvas;
		ctx.clearRect(0, 0, w, h);
		const history = state.searchHistory;
		const last = history.at(-1);
		if (out)
			out.textContent = last
				? `${history.length} searches · last ${describeSearch(last)}`
				: "No searches yet";
		if (history.length < 2) return;
		const colors = ["#38bdf8", "#4ade80", "#fbbf24"]; // score, nps, TT fill
		const series = telemetrySeries(history);
		ctx.lineWidth = 1.5;
		series.forEach((values, s) => {
			ctx.strokeStyle = colors[s] ?? "#38bdf8";
			ctx.beginPath();
			values.forEach((v, i) => {
				const x = (i / Math.max(1, values.length - 1)) * (w - 4) + 2;
				const y = h - 3 - ((v + 1) / 2) * (h - 6);
				if (i === 0) ctx.moveTo(x, y);
				else ctx.lineTo(x, y);
			});
			ctx.stroke();
		});
		ctx.fillStyle = "#64748b";
		ctx.font = "8px sans-serif";
		ctx.fillText("score", 4, 10);
		ctx.fillText("nps", 40, 10);
		ctx.fillText("TT", 68, 10);
	}

	/** Render the cached logs with the active level filter. */
	function renderLogs(): void {
		const el = document.getElementById("dev-logs");
		if (!el || !lastLogs) return;
		const rank = { error: 3, warn: 2, info: 1, debug: 0 };
		const shown = lastLogs.entries.filter(
			(e) => rank[e.level] >= rank[logFilter],
		);
		el.textContent = shown.length
			? shown
					.map(
						(e) =>
							`${new Date(e.ts_ms).toLocaleTimeString()} ${e.level.toUpperCase().padEnd(5)} ` +
							`[${e.request_id}] ${e.target}: ${e.message}`,
					)
					.join("\n")
			: `No ${logFilter}+ entries (${lastLogs.total} buffered)`;
	}

	// Keep the telemetry chart live while diagnostics are open.
	state.subscribe(() => {
		if (devVisible) drawSearchChart();
	});

	/** Load the server's public config and the most recent structured logs. */
	async function refreshDiagnostics(): Promise<void> {
		const configEl = document.getElementById("dev-config");
		try {
			const [config, logs, gpu] = await Promise.all([
				fetchConfig(),
				fetchLogs(50),
				fetchGpu(),
			]);
			const gpuEl = document.getElementById("dev-gpu");
			if (gpuEl) {
				gpuEl.textContent = gpu.detect_enabled
					? `GPU: ${gpu.adapters.length} adapter(s) · ${gpu.adapters.map((a) => `${a.name} (${a.backend})`).join(", ") || "none"}`
					: "GPU: detection off — rebuild with --features gpu-detect";
				gpuEl.title = gpu.report;
			}
			if (configEl) {
				configEl.textContent =
					`v${config.version} · ${config.sessions ? "sessions" : "shared"} (${config.anon_policy}) · ` +
					`body ≤ ${(config.max_body_bytes / 1024).toFixed(0)} KiB · ` +
					`search ≤ ${config.max_concurrent_searches} · ` +
					`log ring ${config.log_capacity}${config.log_file_enabled ? " + file" : ""}`;
			}
			lastLogs = logs;
			renderLogs();
			drawSearchChart();
		} catch (err) {
			const message = err instanceof Error ? err.message : String(err);
			const el = document.getElementById("dev-logs");
			if (el) el.textContent = `Diagnostics unavailable: ${message}`;
		}
	}

	function toolOutput(text: string): void {
		const el = document.getElementById("engine-tool-output");
		if (el) el.textContent = text;
	}

	$("btn-perft").addEventListener("click", async () => {
		const depth = Number($<HTMLInputElement>("perft-depth").value) || 2;
		toolOutput("Running perft…");
		try {
			const result = await fetchPerft(depth);
			toolOutput(
				`perft(${result.depth}) = ${result.nodes.toLocaleString()} nodes in ${result.time_ms} ms`,
			);
		} catch (err) {
			toolOutput(
				`Perft failed: ${err instanceof Error ? err.message : String(err)}`,
			);
		}
	});

	$("btn-analyze-depth").addEventListener("click", async () => {
		const depth = Math.min(
			MAX_AI_DEPTH,
			Number($<HTMLInputElement>("analyze-depth").value) || 2,
		);
		toolOutput("Analyzing…");
		try {
			const result = await runAnalysis(depth);
			toolOutput(
				`d${result.depth}: score ${result.score} · ${result.nodes.toLocaleString()} nodes · ${result.time_ms} ms`,
			);
			void state.init();
		} catch (err) {
			toolOutput(
				`Analysis failed: ${err instanceof Error ? err.message : String(err)}`,
			);
		}
	});

	$<HTMLInputElement>("wasm-net").addEventListener("change", async (event) => {
		const file = (event.target as HTMLInputElement).files?.[0];
		if (!file) return;
		try {
			const { wasmLoadNetwork } = await import("../api/wasm");
			await wasmLoadNetwork(new Uint8Array(await file.arrayBuffer()));
			state.announce(`NNUE loaded in WASM: ${file.name}`, "success");
			void state.init();
		} catch (err) {
			state.announce(
				`NNUE load failed: ${err instanceof Error ? err.message : String(err)}`,
				"error",
			);
		}
	});

	$("btn-refresh-eval").addEventListener("click", async () => {
		try {
			const info = await fetchEval();
			toolOutput(
				`Eval ${info.eval_score} · material ${info.material_score} · ${info.black_pieces}/${info.white_pieces} pieces`,
			);
		} catch (err) {
			toolOutput(
				`Eval failed: ${err instanceof Error ? err.message : String(err)}`,
			);
		}
	});

	$("btn-refresh-diag").addEventListener("click", () => {
		toolOutput("Refreshing config, GPU and logs…");
		void refreshDiagnostics().then(() => toolOutput("Diagnostics refreshed."));
	});

	/** Map each dev button to the make/Cargo target it runs. */
	const devTargets: Record<string, string> = {
		"dev-nnue-pack": "make nnue-pack   (zstd-compress nets/tk.tkn + sha256)",
		"dev-nnue-parity": "make nnue-parity   (dump positions + parity_gate.py)",
		"dev-version-race": "make version-race   (play current vs older commit)",
		"dev-strength": "make strength   (Elo ladder vs depth d-1)",
		"dev-coverage": "make coverage   (dataset coverage analyzer)",
		"dev-calibration": "make calibration   (bucket calibration analyzer)",
	};

	document
		.getElementById("dev-refresh-logs")
		?.addEventListener("click", () => void refreshDiagnostics());
	document.getElementById("dev-export-logs")?.addEventListener("click", () => {
		const blob = new Blob([JSON.stringify(lastLogs, null, 2)], {
			type: "application/json",
		});
		const a = document.createElement("a");
		a.href = URL.createObjectURL(blob);
		a.download = `taikyoku-logs-${Date.now()}.json`;
		a.click();
		URL.revokeObjectURL(a.href);
		state.announce("Logs exported", "success");
	});
	document
		.getElementById("dev-toggle-auto")
		?.addEventListener("click", (event) => {
			autoRefresh = !autoRefresh;
			const btn = event.currentTarget as HTMLButtonElement;
			btn.textContent = `Auto: ${autoRefresh ? "on" : "off"}`;
			btn.setAttribute("aria-pressed", String(autoRefresh));
			if (autoRefresh) {
				autoTimer = window.setInterval(() => void refreshDiagnostics(), 5000);
			} else if (autoTimer !== null) {
				window.clearInterval(autoTimer);
				autoTimer = null;
			}
		});
	document
		.querySelectorAll<HTMLButtonElement>(".dev-filter button")
		.forEach((btn) => {
			btn.addEventListener("click", () => {
				logFilter = btn.dataset["level"] as typeof logFilter;
				document.querySelectorAll(".dev-filter button").forEach((b) => {
					b.setAttribute("aria-pressed", "false");
				});
				btn.setAttribute("aria-pressed", "true");
				renderLogs();
			});
		});
	document.getElementById("dev-copy-config")?.addEventListener("click", () => {
		void fetchConfig().then((cfg) => {
			void navigator.clipboard
				.writeText(JSON.stringify(cfg, null, 2))
				.then(() => {
					state.announce("Server config copied", "success");
				});
		});
	});

	Object.entries(devTargets).forEach(([id, cmd]) => {
		const btn = document.getElementById(id) as HTMLButtonElement | null;
		if (!btn) return;
		btn.addEventListener("click", () => {
			navigator.clipboard.writeText(cmd).then(() => {
				state.announce(`Copied: ${cmd}`, "success");
			});
		});
	});

	return { toggleDevTools };
}
