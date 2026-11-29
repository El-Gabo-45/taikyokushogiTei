#!/usr/bin/env bash
# One-command release: CI gates -> version bump -> commit -> tag -> push.
#
#   bash scripts/release.sh 1.3.0                          # commit msg: "Release 1.3.0"
#   bash scripts/release.sh 1.3.0 "Release 1.3.0: fixed X" # custom commit message
#   bash scripts/release.sh 1.3.0 [MSG] --dry-run          # plan only, changes nothing
#   bash scripts/release.sh 1.3.0 [MSG] --no-push          # stop right before pushing
#   bash scripts/release.sh 1.3.0 [MSG] --no-wait-ci       # publish without waiting for remote CI
#   make release VERSION=1.3.0 [MSG="..."]                 # same thing, via make
#
# What it does, in order — it aborts at the first problem, BEFORE touching
# anything, so a failed release never leaves a half-bumped tree:
#   0. guards: X.Y.Z format, strictly greater than Cargo.toml, tag unused,
#      on main/master, clean tree (untracked files are fine), not behind origin
#   1. full CI gates: scripts/ci-check.sh (never tag red code again)
#   2. bump in lockstep: Cargo.toml + Cargo.lock (verified!) + web/package.json
#      + web/package-lock.json + web HTML (footer + JSON-LD version)
#      (pyproject.toml needs nothing: version is dynamic, from Cargo.toml)
#   3. commit ONLY the version files (including the HTML), with your message
#   4. annotated tag vX.Y.Z (softprops/action-gh-release generates the notes)
#   5. push main, WAIT for the remote CI run on that commit to be green
#      (gh CLI; skips gracefully without it), then push the tag — the tag push
#      is what publishes the GitHub Release, now gated on remote CI passing.
#
# It is idempotent: if a push fails, fix the network and run the same command
# again — the bump becomes a no-op and it re-tags/re-pushes safely.
set -euo pipefail

usage() { echo "usage: bash scripts/release.sh <X.Y.Z> [commit-message] [--dry-run] [--no-push]" >&2; exit 2; }
die()   { echo "✗ RELEASE ABORTED: $*" >&2; exit 1; }
step()  { printf '\n==> %s\n' "$1"; }

REPO="$(git rev-parse --show-toplevel 2>/dev/null)" || die "not inside a git repository"
cd "$REPO"

# ── arguments ──────────────────────────────────────────────────────────────
VERSION="${1:-}"; [ -n "$VERSION" ] || usage; shift
MSG=""; DRY_RUN=0; NO_PUSH=0; NO_WAIT_CI=0; TAG_ON_REMOTE=0
while [ $# -gt 0 ]; do
    case "$1" in
        --dry-run) DRY_RUN=1 ;;
        --no-push) NO_PUSH=1 ;;
        --no-wait-ci) NO_WAIT_CI=1 ;;
        "") ;;
        *) [ -z "$MSG" ] || usage; MSG="$1" ;;
    esac
    shift
done
TAG="v$VERSION"
MSG="${MSG:-Release $VERSION}"

# ── 0) preflight guards ────────────────────────────────────────────────────
step "preflight: release $VERSION (tag $TAG)"

echo "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
    || die "'$VERSION' is not in X.Y.Z format"

CUR="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[ -n "$CUR" ] || die "could not read the current version from Cargo.toml"
if [ "$VERSION" = "$CUR" ]; then
    echo "    note: Cargo.toml is already at $VERSION — nothing to bump (idempotent re-run)"
else
    printf '%s\n%s\n' "$CUR" "$VERSION" | sort -Vc 2>/dev/null \
        || die "$VERSION is not greater than the current $CUR"
fi

if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    TAG_HERE="$(git rev-parse "$TAG^{commit}")"
    if [ "$TAG_HERE" = "$(git rev-parse HEAD)" ]; then
        echo "    note: tag $TAG already exists at HEAD — reusing it (idempotent re-run)"
    else
        die "tag $TAG already exists at $(git rev-parse --short "$TAG_HERE"), not HEAD — delete it first: git tag -d $TAG"
    fi
fi

BRANCH="$(git symbolic-ref --short HEAD 2>/dev/null)" || die "detached HEAD — check out main first"
case "$BRANCH" in
    main|master) ;;
    *) die "releases go out from main/master, you are on '$BRANCH'" ;;
esac

DIRTY="$(git status --porcelain | grep -v '^??' || true)"
if [ -n "$DIRTY" ]; then
    echo "$DIRTY" >&2
    die "uncommitted changes above (untracked files are fine) — commit or stash them first"
fi

[ -x scripts/ci-check.sh ] || die "scripts/ci-check.sh missing or not executable"

if git remote get-url origin >/dev/null 2>&1; then
    if git fetch origin --tags --quiet 2>/dev/null; then
        BEHIND="$(git rev-list --count "$BRANCH..origin/$BRANCH" 2>/dev/null || echo 0)"
        [ "$BEHIND" -gt 0 ] && die "local $BRANCH is $BEHIND commit(s) behind origin/$BRANCH — git pull first"
        # The tag may already be on origin: either a genuine conflict or a
        # previous run whose push response was lost (the retry must adopt
        # it instead of dying). Peel annotated tags to their commit.
        REMOTE_COMMIT="$(git ls-remote origin "refs/tags/$TAG" "refs/tags/$TAG^{}" 2>/dev/null | awk '{print $1}' | tail -1)"
        if [ -n "$REMOTE_COMMIT" ]; then
            if [ "$REMOTE_COMMIT" = "$(git rev-parse HEAD)" ]; then
                TAG_ON_REMOTE=1
                echo "    note: tag $TAG is already on origin at HEAD — adopting it (previous push likely succeeded)"
            else
                die "tag $TAG already exists on origin at a different commit ($(git rev-parse --short "$REMOTE_COMMIT"))"
            fi
        fi
    else
        echo "    note: cannot reach origin — skipping remote checks (push will fail if offline)"
    fi
fi
echo "    $CUR -> $VERSION on $BRANCH, tree clean, tag $TAG free"

# ── dry run: show the plan and stop ────────────────────────────────────────
if [ "$DRY_RUN" -eq 1 ]; then
    step "--dry-run: plan (nothing has been changed)"
    cat <<PLAN
  1. bash scripts/ci-check.sh          # fmt, clippy -D warnings, check, USI smoke, tests, web, ruff+pyright
  2. Cargo.toml:            version $CUR -> $VERSION  (source of truth)
     cargo update -w:       Cargo.lock refreshed and verified to say $VERSION (hard-fails otherwise)
     web/package.json:      version forced to $VERSION from Cargo.toml
     web/package-lock.json: version forced to $VERSION from Cargo.toml
  3. git add Cargo.toml Cargo.lock web/package.json web/package-lock.json
     git commit -m "$MSG"
  4. git tag -a $TAG -m "$TAG"
  5. git push origin $BRANCH
     wait for the remote CI run on that commit to be green (gh CLI)
     git push origin $TAG                              # tag push publishes the GitHub Release
PLAN
    exit 0
fi

# ── 1) CI gates ────────────────────────────────────────────────────────────
step "CI gates (scripts/ci-check.sh)"
bash scripts/ci-check.sh

# ── 2) bump version files ──────────────────────────────────────────────────
step "bump: Cargo.toml $CUR -> $VERSION (+ Cargo.lock + web, lockstep)"

[ "$(grep -c '^version = ' Cargo.toml)" = "1" ] \
    || die "unexpected Cargo.toml layout (not exactly one '^version =' line) — bump manually"
sed -i "s/^version = \".*\"$/version = \"$VERSION\"/" Cargo.toml
grep -q "^version = \"$VERSION\"$" Cargo.toml || die "Cargo.toml bump failed (nothing committed)"

# Refresh the lock's own-package entry and VERIFY it — a stale Cargo.lock was
# a real past incident, so this hard-fails instead of shipping drift.
cargo update -w --quiet 2>/dev/null || true
if ! grep -A1 '^name = "taikyokushogi"$' Cargo.lock | grep -q "^version = \"$VERSION\"$"; then
    cargo metadata --format-version 1 >/dev/null 2>&1 || true
fi
grep -A1 '^name = "taikyokushogi"$' Cargo.lock | grep -q "^version = \"$VERSION\"$" \
    || die "Cargo.lock did not pick up $VERSION (stale lock). Aborting; fix manually with 'cargo update -w'"
echo "    Cargo.lock says $VERSION ✓"

# web/ version is forced from Cargo.toml (source of truth), not the other way
# around. npm version rewrites both package.json and package-lock.json.
( cd web && npm version "$VERSION" --no-git-tag-version >/dev/null ) \
    || die "npm version failed inside web/"
grep -q "\"version\": \"$VERSION\"" web/package.json \
    || die "web/package.json did not pick up $VERSION"
grep -q "\"version\": \"$VERSION\"" web/package-lock.json \
    || die "web/package-lock.json did not pick up $VERSION"
echo "    web/package.json + package-lock.json say $VERSION ✓"

# Also bump the engine version string in non-lock files that carry it
# (e.g. web footer + JSON-LD softwareVersion). This must happen BEFORE the
# commit so the shipped HTML already reports the new version. Lockfiles are
# intentionally excluded: their 3.x.y entries are dependency versions, not the
# engine version, and must not be touched by a blind sed.
ESC_CUR="$(printf '%s' "$CUR" | sed 's/[.]/\\./g')"
for f in web/index.html web/dist/index.html; do
    if [ -f "$f" ] && grep -qF "$CUR" "$f"; then
        sed -i "s/${ESC_CUR}/${VERSION}/g" "$f"
        echo "    updated $f ($CUR -> $VERSION)"
    fi
done

# Sanity check: any other tracked file still carrying the OLD version
# ($CUR) is a candidate for manual update. Exclude lockfiles, target/ and
# .git which legitimately hold old values.
STRAY="$(git grep -l -- '$CUR' -- ':(exclude)Cargo.lock' ':(exclude)web/package-lock.json' ':(exclude)target/*' ':(exclude).git/*' 2>/dev/null || true)"
if [ -n "$STRAY" ]; then
    echo "    ⚠  These tracked files still show the old version $CUR — update manually:"
    echo "$STRAY" | sed 's/^/        /'
fi

# ── 3) commit ──────────────────────────────────────────────────────────────
step "commit: $MSG"
# Include the HTML files so the version bump is actually committed and pushed.
git add Cargo.toml Cargo.lock web/package.json web/package-lock.json \
    web/index.html web/dist/index.html
if git diff --cached --quiet; then
    echo "    nothing to commit (version files already at $VERSION) — continuing"
else
    git commit -m "$MSG"
fi

# ── 4) tag ─────────────────────────────────────────────────────────────────
if [ "$TAG_ON_REMOTE" -eq 0 ] && ! git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    step "tag: $TAG (annotated)"
    git tag -a "$TAG" -m "$TAG"
fi

# Wait until the remote CI run for HEAD finishes, and require success, so a
# release is never published from a commit that fails on GitHub.
wait_for_remote_ci() {
    if [ "$NO_WAIT_CI" -eq 1 ]; then
        echo "    (--no-wait-ci: publishing without waiting for remote CI)"
        return 0
    fi
    if ! command -v gh >/dev/null 2>&1; then
        echo "    note: gh CLI not installed — cannot verify remote CI; tagging anyway"
        return 0
    fi
    SHA="$(git rev-parse HEAD)"
    RUN_ID="$(gh run list --commit "$SHA" --limit 10 --json databaseId,workflowName \
        --jq '.[] | select(.workflowName == "CI") | .databaseId' 2>/dev/null | head -1)"
    if [ -z "$RUN_ID" ]; then
        echo "    note: no remote CI run found for ${SHA:0:7} (API lag?) — tagging anyway"
        return 0
    fi
    echo "==> waiting for remote CI run #$RUN_ID on ${SHA:0:7}"
    if ! gh run watch "$RUN_ID" --exit-status --interval 20 >/dev/null 2>&1; then
        die "remote CI did NOT pass for ${SHA:0:7} — tag NOT pushed. Inspect: gh run view $RUN_ID --log-failed"
    fi
    echo "    remote CI green ✓ — publishing the tag"
}

# ── 5) push ────────────────────────────────────────────────────────────────
if [ "$NO_PUSH" -eq 1 ]; then
    step "--no-push: local release $TAG is ready. Finish manually with:"
    echo "  git push origin $BRANCH && git push origin $TAG"
    exit 0
fi

step "push: origin $BRANCH + $TAG (the tag push publishes the GitHub Release)"
git push origin "$BRANCH"

# GitHub Pages site, published right after main is pushed.
REPO_SLUG="$(git remote get-url origin 2>/dev/null | sed -E 's#.*github\.com[:/]##; s/\.git$//' || true)"
if [ -n "${REPO_SLUG:-}" ]; then
    OWNER="$(printf '%s' "$REPO_SLUG" | cut -d/ -f1)"
    REPONAME="$(printf '%s' "$REPO_SLUG" | cut -d/ -f2)"
    echo "  GitHub Pages: https://${OWNER,,}.github.io/${REPONAME}/"
fi

wait_for_remote_ci
if [ "$TAG_ON_REMOTE" -eq 1 ]; then
    echo "    tag $TAG is already on origin at HEAD — nothing to publish"
else
    git push origin "$TAG"
fi

step "release $VERSION pushed"
if [ -n "${REPO_SLUG:-}" ]; then
    echo "  CI (main):      https://github.com/$REPO_SLUG/actions"
    echo "  Release build:  https://github.com/$REPO_SLUG/actions/workflows/release.yml"
    echo "  Releases:       https://github.com/$REPO_SLUG/releases"
fi
echo "  next: watch the release.yml run — green there means the archives are up."
