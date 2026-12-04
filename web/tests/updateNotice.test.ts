import { describe, expect, it, vi } from "vitest";

import {
	findAvailableUpdate,
	isNewerVersion,
} from "../src/ui/updateNotice";

describe("update availability", () => {
	it("compares semantic versions including a v-prefixed release tag", () => {
		expect(isNewerVersion("6.0.5", "v6.0.6")).toBe(true);
		expect(isNewerVersion("6.0.5", "v6.1.0")).toBe(true);
		expect(isNewerVersion("6.0.5", "v7.0.0")).toBe(true);
		expect(isNewerVersion("6.0.5", "v6.0.5")).toBe(false);
		expect(isNewerVersion("6.0.5", "v6.0.4")).toBe(false);
		expect(isNewerVersion("6.0.5", "latest")).toBe(false);
	});

	it("returns the newer tag from the releases API", async () => {
		const fetcher = vi.fn<typeof fetch>().mockResolvedValue(
			new Response(JSON.stringify({ tag_name: "v6.0.6" }), {
				status: 200,
				headers: { "Content-Type": "application/json" },
			}),
		);

		await expect(findAvailableUpdate(fetcher)).resolves.toBe("v6.0.6");
		expect(fetcher).toHaveBeenCalledWith(
			expect.stringContaining("/releases/latest"),
			expect.objectContaining({
				headers: { Accept: "application/vnd.github+json" },
			}),
		);
	});

	it("rejects a malformed release tag", async () => {
		const fetcher = vi.fn<typeof fetch>().mockResolvedValue(
			new Response(JSON.stringify({ tag_name: "development" }), {
				status: 200,
				headers: { "Content-Type": "application/json" },
			}),
		);

		await expect(findAvailableUpdate(fetcher)).rejects.toThrow(
			"invalid version tag",
		);
	});
});
