import { version as currentVersion } from "../../package.json";

const RELEASE_API =
	"https://api.github.com/repos/El-Gabo-45/taikyokushogiTei/releases/latest";
const RELEASE_PAGE =
	"https://github.com/El-Gabo-45/taikyokushogiTei/releases/latest";
const DISMISSED_VERSION_KEY = "taikyokushogi-dismissed-update";

function versionParts(value: string): number[] | null {
	const match = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(value);
	if (!match) return null;
	const parts = match.slice(1).map(Number);
	return parts.every(Number.isSafeInteger) ? parts : null;
}

export function isNewerVersion(current: string, candidate: string): boolean {
	const currentParts = versionParts(current);
	const candidateParts = versionParts(candidate);
	if (!currentParts || !candidateParts) return false;

	for (let index = 0; index < currentParts.length; index += 1) {
		const currentPart = currentParts[index];
		const candidatePart = candidateParts[index];
		if (currentPart === undefined || candidatePart === undefined) return false;
		if (candidatePart !== currentPart) return candidatePart > currentPart;
	}
	return false;
}

async function fetchLatestVersion(fetcher: typeof fetch): Promise<string> {
	const controller = new AbortController();
	const timeout = setTimeout(() => controller.abort(), 8_000);
	try {
		const response = await fetcher(RELEASE_API, {
			headers: { Accept: "application/vnd.github+json" },
			signal: controller.signal,
		});
		if (!response.ok) {
			throw new Error(`GitHub release check returned HTTP ${response.status}`);
		}

		const release: unknown = await response.json();
		if (
			typeof release !== "object" ||
			release === null ||
			!("tag_name" in release) ||
			typeof release.tag_name !== "string" ||
			!versionParts(release.tag_name)
		) {
			throw new Error("GitHub latest release has an invalid version tag");
		}
		return release.tag_name;
	} finally {
		clearTimeout(timeout);
	}
}

export async function findAvailableUpdate(
	fetcher: typeof fetch = fetch,
	current: string = currentVersion,
): Promise<string | null> {
	const latestVersion = await fetchLatestVersion(fetcher);
	return isNewerVersion(current, latestVersion) ? latestVersion : null;
}

function getStorage(view: Window): Storage | null {
	try {
		return view.localStorage;
	} catch (error) {
		console.warn("Update notice preference storage is unavailable:", error);
		return null;
	}
}

export async function initializeUpdateNotice(
	doc: Document = document,
	fetcher: typeof fetch = fetch,
): Promise<void> {
	const notice = doc.getElementById("update-notice");
	const message = doc.getElementById("update-notice-message");
	const link = doc.getElementById(
		"update-notice-link",
	) as HTMLAnchorElement | null;
	const dismiss = doc.getElementById(
		"update-notice-dismiss",
	) as HTMLButtonElement | null;
	const view = doc.defaultView;
	if (!notice || !message || !link || !dismiss || !view) return;

	try {
		const latestVersion = await findAvailableUpdate(fetcher);
		if (!latestVersion) return;

		const storage = getStorage(view);
		let dismissedVersion: string | null = null;
		try {
			dismissedVersion = storage?.getItem(DISMISSED_VERSION_KEY) ?? null;
		} catch (error) {
			console.warn("Could not read the dismissed update version:", error);
		}
		if (dismissedVersion === latestVersion) return;

		message.textContent = `Version ${latestVersion} is available.`;
		link.href = RELEASE_PAGE;
		notice.hidden = false;
		dismiss.addEventListener(
			"click",
			() => {
				notice.hidden = true;
				try {
					storage?.setItem(DISMISSED_VERSION_KEY, latestVersion);
				} catch (error) {
					console.warn("Could not save the dismissed update version:", error);
				}
			},
			{ once: true },
		);
	} catch (error) {
		console.debug("Update check could not complete:", error);
	}
}
