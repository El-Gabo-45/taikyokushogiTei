import { describe, expect, it, vi } from "vitest";

import { findAvailableUpdate, isNewerVersion } from "../src/ui/updateNotice";

describe("update availability", () => {
	it("compares semantic versions including a v-prefixed release tag", () => {
		expect(isNewerVersion("1.4.0", "v1.5.0")).toBe(true);
		expect(isNewerVersion("1.4.0", "v1.4.0")).toBe(false);
		expect(isNewerVersion("1.4.0", "v2.0.0")).toBe(true);
		expect(isNewerVersion("1.4.0", "v1.3.9")).toBe(false);
		expect(isNewerVersion("1.4.0", "latest")).toBe(false);
	});

	it("returns the newer tag from the releases API", async () => {
		const fetcher = vi.fn<typeof fetch>().mockResolvedValue(
			new Response(JSON.stringify({ tag_name: "v1.5.0" }), {
				status: 200,
				headers: { "Content-Type": "application/json" },
			}),
		);

		await expect(findAvailableUpdate(fetcher, "1.4.0")).resolves.toBe("v1.5.0");
		expect(fetcher).toHaveBeenCalledWith(
			expect.stringContaining("/releases/latest"),
			expect.objectContaining({
				headers: { Accept: "application/vnd.github+json" },
			}),
		);
	});

	it("ignores a release that is not newer than the running version", async () => {
		const fetcher = vi.fn<typeof fetch>().mockResolvedValue(
			new Response(JSON.stringify({ tag_name: "v1.5.0" }), {
				status: 200,
				headers: { "Content-Type": "application/json" },
			}),
		);

		await expect(findAvailableUpdate(fetcher, "1.5.0")).resolves.toBeNull();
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
