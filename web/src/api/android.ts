/**
 * Native transport for the legacy Android WebView app.
 *
 * The Android APK hosts this same frontend in a WebView and exposes the Rust
 * router through `window.TaikyokuAndroid.request(method, path, body)` (JNI).
 * Swapping only the HTTP transport keeps *every* existing endpoint, schema and
 * UI behaviour identical to the web/WASM build, instead of maintaining a
 * second, hand-written API backend that would drift from the server.
 *
 * Loaded unconditionally: when the bridge is absent (normal browsers, GitHub
 * Pages, Tauri) this module is inert.
 */

import { setFetchTransport } from "./client";

interface AndroidBridge {
	request(method: string, path: string, body: string): string;
	saveText?(filename: string, mime: string, contents: string): boolean;
	copyText?(text: string): boolean;
}

declare global {
	interface Window {
		TaikyokuAndroid?: AndroidBridge;
	}
}

/** The injected Java bridge, or `null` when not running in the APK. */
export function androidBridge(): AndroidBridge | null {
	const bridge = (globalThis as { TaikyokuAndroid?: AndroidBridge })
		.TaikyokuAndroid;
	return bridge && typeof bridge.request === "function" ? bridge : null;
}

/** True when the page runs inside the legacy Android shell. */
export function isAndroidApp(): boolean {
	return androidBridge() !== null;
}

interface Envelope {
	ok?: boolean;
	status?: number;
	body?: unknown;
}

/** The bridge returns `{ok, status, body}`; turn it into a real `Response`. */
function envelopeToResponse(text: string): Response {
	let envelope: Envelope;
	try {
		envelope = JSON.parse(text) as Envelope;
	} catch {
		return new Response(text || "Native bridge error", { status: 502 });
	}
	const status =
		typeof envelope.status === "number"
			? envelope.status
			: envelope.ok === false
				? 500
				: 200;
	const body = envelope.body;
	const payload =
		body === null || body === undefined
			? ""
			: typeof body === "string"
				? body
				: JSON.stringify(body);
	return new Response(payload, {
		status,
		headers: { "Content-Type": "application/json" },
	});
}

/** Keep only the path/query the JNI bridge understands. */
function nativePath(input: RequestInfo | URL): string {
	const raw =
		typeof input === "string"
			? input
			: input instanceof URL
				? input.href
				: input.url;
	try {
		const url = new URL(raw, "https://appassets.androidplatform.net");
		return `${url.pathname}${url.search}`;
	} catch {
		return raw;
	}
}

/**
 * Install the native transport when the Java bridge exists.
 * Returns `true` when the Android shell was detected.
 */
export function installAndroidTransport(): boolean {
	const bridge = androidBridge();
	if (!bridge) return false;
	setFetchTransport((input, init) => {
		const method = (init?.method ?? "GET").toUpperCase();
		const body = typeof init?.body === "string" ? init.body : "";
		try {
			return Promise.resolve(
				envelopeToResponse(bridge.request(method, nativePath(input), body)),
			);
		} catch (error) {
			const message = error instanceof Error ? error.message : String(error);
			return Promise.resolve(
				new Response(JSON.stringify({ ok: false, error: message }), {
					status: 500,
					headers: { "Content-Type": "application/json" },
				}),
			);
		}
	});
	return true;
}

/**
 * Save generated text (TSFEN, PGN, JSON, logs) through the Android shell.
 * Returns `false` outside the APK so callers keep the browser download path.
 */
export function androidSaveText(
	filename: string,
	mime: string,
	contents: string,
): boolean {
	const bridge = androidBridge();
	if (!bridge?.saveText) return false;
	try {
		return bridge.saveText(filename, mime, contents);
	} catch {
		return false;
	}
}

/**
 * Clipboard write with a native fallback: older Android WebViews ship without
 * `navigator.clipboard`, but the Java shell can always fill the clipboard.
 */
export async function copyText(text: string): Promise<void> {
	try {
		await navigator.clipboard.writeText(text);
		return;
	} catch (error) {
		const bridge = androidBridge();
		if (bridge?.copyText?.(text)) return;
		throw error;
	}
}
