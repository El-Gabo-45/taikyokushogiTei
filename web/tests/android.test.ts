import { afterEach, describe, expect, it, vi } from "vitest";
import {
	androidBridge,
	androidSaveText,
	copyText,
	installAndroidTransport,
	isAndroidApp,
} from "../src/api/android";
import { health, setApiBackend, setFetchTransport, undo } from "../src/api/client";

interface AndroidRequest {
	method: string;
	path: string;
	body: string;
}

interface FakeBridge {
	request: (method: string, path: string, body: string) => string;
	saveText?: (filename: string, mime: string, contents: string) => boolean;
	copyText?: (text: string) => boolean;
}

function installFakeBridge(bridge: FakeBridge): void {
	(globalThis as { TaikyokuAndroid?: FakeBridge }).TaikyokuAndroid = bridge;
}

function removeBridge(): void {
	delete (globalThis as { TaikyokuAndroid?: FakeBridge }).TaikyokuAndroid;
}

afterEach(() => {
	removeBridge();
	setFetchTransport(null);
	setApiBackend(null);
	vi.restoreAllMocks();
});

describe("Android WebView bridge", () => {
	it("is inert outside the APK", () => {
		expect(androidBridge()).toBeNull();
		expect(isAndroidApp()).toBe(false);
		expect(installAndroidTransport()).toBe(false);
		expect(androidSaveText("a.txt", "text/plain", "x")).toBe(false);
	});

	it("routes API calls through the JNI bridge", async () => {
		const calls: AndroidRequest[] = [];
		installFakeBridge({
			request(method, path, body) {
				calls.push({ method, path, body });
				return JSON.stringify({
					ok: true,
					status: 200,
					body: {
						ok: true,
						name: "taikyokushogi",
						version: "6.0.5",
						board_size: 36,
						piece_types: 301,
					},
				});
			},
		});

		expect(isAndroidApp()).toBe(true);
		expect(installAndroidTransport()).toBe(true);

		const info = await health();
		expect(info).toMatchObject({ ok: true, board_size: 36 });
		expect(calls).toEqual([
			{ method: "GET", path: "/api/health", body: "" },
		]);
	});

	it("forwards JSON bodies and preserves the native HTTP status", async () => {
		const calls: AndroidRequest[] = [];
		installFakeBridge({
			request(method, path, body) {
				calls.push({ method, path, body });
				return JSON.stringify({
					ok: false,
					status: 409,
					body: { ok: false, error: "Nothing to undo" },
				});
			},
		});
		installAndroidTransport();

		await expect(undo(2)).rejects.toMatchObject({
			message: "Nothing to undo",
			status: 409,
		});
		expect(calls).toEqual([
			{ method: "POST", path: "/api/undo", body: '{"plies":2}' },
		]);
	});

	it("saves exports and copies text through the shell", async () => {
		const writes: string[] = [];
		installFakeBridge({
			request: () => "{}",
			saveText: (filename, mime, contents) => {
				writes.push(`${filename}|${mime}|${contents}`);
				return true;
			},
			copyText: (text) => {
				writes.push(`clip|${text}`);
				return true;
			},
		});

		expect(androidSaveText("game.tsfen", "text/plain", "abc")).toBe(true);
		expect(writes[0]).toBe("game.tsfen|text/plain|abc");

		// jsdom/node has no clipboard; the native fallback must absorb that.
		await copyText("TSFEN");
		expect(writes[1]).toBe("clip|TSFEN");
	});
});
