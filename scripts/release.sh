#!/usr/bin/env bash
# One-command release: CI gates -> version bump -> commit -> tag -> push.
#
#   bash scripts/release.sh X.Y.Z                          # bump to the next version
#   bash scripts/release.sh X.Y.Z "Release X.Y.Z: fixed X" # custom commit message
#   bash scripts/release.sh X.Y.Z [MSG] --dry-run          # plan only, changes nothing
#   bash scripts/release.sh X.Y.Z [MSG] --no-push          # stop right before pushing
#   bash scripts/release.sh X.Y.Z [MSG] --no-wait-ci       # publish without waiting for remote CI
#   make release VERSION=X.Y.Z [MSG="..."]                 # same thing, via make
#
# What it does, in order — it aborts at the first problem, BEFORE touching
# anything, so a failed release never leaves a half-bumped tree:
#   0. guards: X.Y.Z format, strictly greater than Cargo.toml, tag unused,
#      on main/master, clean tree (untracked files are fine), not behind origin
#   1. full CI gates: scripts/ci-check.sh (never tag red code again)
#   2. bump in lockstep: Cargo.toml + Cargo.lock (verified!) + web package
#      metadata + every tracked text file that mentions the old engine version
#      (pyproject.toml needs nothing: version is dynamic, from Cargo.toml)
#   3. commit only the version-bearing files, with your message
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

verify_legacy_version_wiring() {
    local gradle_file="android-legacy/app/build.gradle"
    local activity_file="android-legacy/app/src/main/java/com/elgabo45/taikyokushogi/MainActivity.java"
    grep -Fq 'rootProject.file("../Cargo.toml")' "$gradle_file" \
        && grep -Fq 'versionName appVersion' "$gradle_file" \
        || die "legacy APK versionName must be derived from Cargo.toml"
    grep -Fq 'engineVersion.setText(BuildConfig.VERSION_NAME)' "$activity_file" \
        || die "legacy interface version must display the APK VERSION_NAME"
}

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
RECOVER_TAURI_VERSION=0

# ── 0) preflight guards ────────────────────────────────────────────────────
step "preflight: release $VERSION (tag $TAG)"

echo "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
    || die "'$VERSION' is not in X.Y.Z format"

PACKAGE_NAME="$(sed -n 's/^name = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
CUR="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[ -n "$PACKAGE_NAME" ] || die "could not read the package name from Cargo.toml"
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

# deploy/ helpers are part of the release contract. A prior interrupted/manual
# bump is recoverable only when the main manifests are already at VERSION and
# every Tauri version is the same older value; all other drift is rejected.
if ! python3 deploy/tk_releasecheck.py; then
    [ "$CUR" = "$VERSION" ] \
        || die "release manifests disagree before bump"
    python3 deploy/tk_releasecheck.py --expect "$VERSION" --allow-stale-tauri \
        || die "release manifests disagree before bump (not a recoverable Tauri-only mismatch)"
    RECOVER_TAURI_VERSION=1
    echo "    note: recovering a partial version bump; Tauri manifests will be synchronized to $VERSION"
fi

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
verify_legacy_version_wiring

# Find every tracked text reference to the current engine version. The package
# manifests are updated through their native tooling and lockfiles are excluded.
mapfile -t VERSION_REF_FILES < <(git grep -IlF -e "$CUR" -- . \
    ':(exclude)Cargo.toml' ':(exclude)Cargo.lock' ':(exclude)**/Cargo.lock' \
    ':(exclude)web/package.json' ':(exclude)**/package-lock.json' \
    ':(exclude)deploy/chk_tk_releasecheck.py' || true)

# ── dry run: show the plan and stop ────────────────────────────────────────
if [ "$DRY_RUN" -eq 1 ]; then
    step "--dry-run: plan (nothing has been changed)"
    cat <<PLAN
    1. bash scripts/ci-check.sh            # Rust/web/Android/Java checks, deploy self-checks, Ruff
  2. Cargo.toml:            version $CUR -> $VERSION  (source of truth)
     cargo update -w:       Cargo.lock refreshed and verified to say $VERSION (hard-fails otherwise)
     web/package.json:      version forced to $VERSION from Cargo.toml
     web/package-lock.json: version forced to $VERSION from Cargo.toml
     src-tauri:             Cargo.toml, tauri.conf.json, and Cargo.lock synchronized to $VERSION
     android-legacy:        APK and interface versionName derived from Cargo.toml ($VERSION)
      tracked text references: every exact $CUR mention -> $VERSION
  3. git add Cargo.toml Cargo.lock web/package.json web/package-lock.json + references above
     git commit -m "$MSG"
  4. git tag -a $TAG -m "$TAG"
  5. git push origin $BRANCH
     wait for the remote CI run on that commit to be green (gh CLI)
     git push origin $TAG                              # tag push publishes the GitHub Release
PLAN
    if [ "${#VERSION_REF_FILES[@]}" -gt 0 ]; then
        printf '    version references to update:\n'
        printf '      %s\n' "${VERSION_REF_FILES[@]}"
    fi
    exit 0
fi

# ── 1) CI gates ────────────────────────────────────────────────────────────
step "CI gates (scripts/ci-check.sh)"
if [ "$RECOVER_TAURI_VERSION" -eq 1 ]; then
    TK_RELEASE_RECOVERY_VERSION="$VERSION" bash scripts/ci-check.sh
else
    bash scripts/ci-check.sh
fi

# ── Ruff (Python lint) ─────────────────────────────────────────────────────
step "python: ruff check ."
if command -v ruff >/dev/null 2>&1; then
    ruff check .
else
    echo "    ruff SKIPPED (run 'make python-setup' to install Ruff)"
fi

# ── Biome (JS/JSON format + lint) ──────────────────────────────────────────
step "javascript/json: Biome"
if [ -x node_modules/.bin/biome ]; then
    npx --no-install biome ci .
else
    echo "    biome SKIPPED (run npm ci in the repository root)"
fi

# ── 2) bump version files ──────────────────────────────────────────────────
# ── 2) bump version files and every tracked text reference ─────────────────
step "bump: $CUR -> $VERSION (Cargo + web + tracked text references)"

[ "$(grep -c '^version = ' Cargo.toml)" = "1" ] \
    || die "unexpected Cargo.toml layout (not exactly one '^version =' line) — bump manually"
sed -i "s/^version = \".*\"$/version = \"$VERSION\"/" Cargo.toml
grep -q "^version = \"$VERSION\"$" Cargo.toml || die "Cargo.toml bump failed (nothing committed)"

# Refresh the lock's own-package entry and VERIFY it — a stale Cargo.lock was
# a real past incident, so this hard-fails instead of shipping drift.
cargo update -w --quiet || die "failed to refresh Cargo.lock"
grep -A1 "^name = \"$PACKAGE_NAME\"$" Cargo.lock | grep -q "^version = \"$VERSION\"$" \
    || die "Cargo.lock did not pick up $VERSION (stale lock). Aborting; fix manually with 'cargo update -w'"
echo "    Cargo.lock says $VERSION ✓"

# Tauri has its own manifest, config, and lockfile. Update all three explicitly
# rather than relying on finding the old engine version in a text search.
[ "$(grep -c '^version = ' src-tauri/Cargo.toml)" = "1" ] \
    || die "unexpected src-tauri/Cargo.toml layout — cannot update Tauri version"
sed -i "s/^version = \".*\"$/version = \"$VERSION\"/" src-tauri/Cargo.toml
grep -q "^version = \"$VERSION\"$" src-tauri/Cargo.toml \
    || die "src-tauri/Cargo.toml bump failed"
[ "$(grep -c '\"version\":' src-tauri/tauri.conf.json)" = "1" ] \
    || die "unexpected src-tauri/tauri.conf.json layout — cannot update Tauri version"
sed -i "0,/\"version\": \"[^\"]*\"/s//\"version\": \"$VERSION\"/" src-tauri/tauri.conf.json
grep -q "\"version\": \"$VERSION\"" src-tauri/tauri.conf.json \
    || die "src-tauri/tauri.conf.json bump failed"
cargo update --manifest-path src-tauri/Cargo.toml --workspace --quiet \
    || die "failed to refresh src-tauri/Cargo.lock"
echo "    Tauri manifest + config synchronized to $VERSION"
echo "    Android legacy APK + interface versionName will be $VERSION ✓"

# web/ version is forced from Cargo.toml (source of truth), not the other way
# around. npm version rewrites both package.json and package-lock.json.
( cd web && npm version "$VERSION" --no-git-tag-version >/dev/null ) \
    || die "npm version failed inside web/"
grep -q "\"version\": \"$VERSION\"" web/package.json \
    || die "web/package.json did not pick up $VERSION"
grep -q "\"version\": \"$VERSION\"" web/package-lock.json \
    || die "web/package-lock.json did not pick up $VERSION"
echo "    web/package.json + package-lock.json say $VERSION ✓"

# Every manifest must now agree on the new version, not merely be non-empty.
python3 deploy/tk_releasecheck.py --expect "$VERSION" \
    || die "release manifests disagree after bump (expected $VERSION)"

# Update every tracked text reference, including Markdown and generated web
# HTML. Lockfiles are excluded because matching versions may be dependencies.
ESC_CUR="$(printf '%s' "$CUR" | sed 's/[.]/\\./g')"
for f in "${VERSION_REF_FILES[@]}"; do
    [ -f "$f" ] || continue
    sed -i "s/${ESC_CUR}/${VERSION}/g" "$f"
    echo "    updated $f ($CUR -> $VERSION)"
done

# docs/LIBRARY.md uses a semver range (taikyokushogi = "X.Y"), not the exact
# patch version, so it is not found by the exact-string grep above. Bump the
# major.minor when it changes (e.g. 6.1 -> 6.2 or 6.1 -> 7.0).
CUR_MM="$(printf '%s' "$CUR" | cut -d. -f1-2)"
NEW_MM="$(printf '%s' "$VERSION" | cut -d. -f1-2)"
if [ "$CUR_MM" != "$NEW_MM" ] && [ -f docs/LIBRARY.md ]; then
    sed -i 's/taikyokushogi = "'"$CUR_MM"'"/taikyokushogi = "'"$NEW_MM"'"/' docs/LIBRARY.md
    grep -q 'taikyokushogi = "'"$NEW_MM"'"' docs/LIBRARY.md \
        || die "docs/LIBRARY.md crate version bump failed ($CUR_MM -> $NEW_MM)"
    echo "    updated docs/LIBRARY.md ($CUR_MM -> $NEW_MM)"
elif [ -f docs/LIBRARY.md ]; then
    echo "    docs/LIBRARY.md already at $NEW_MM (no major/minor change)"
fi

python3 deploy/tk_releasecheck.py --expect "$VERSION" \
    || die "release manifests disagree after bump"

# Sanity check: no tracked text file outside lockfiles may retain the old
# engine version after the synchronization pass above.
STRAY="$(git grep -IlF -e "$CUR" -- . \
    ':(exclude)Cargo.toml' ':(exclude)Cargo.lock' ':(exclude)**/Cargo.lock' \
    ':(exclude)web/package.json' ':(exclude)**/package-lock.json' \
    ':(exclude)deploy/chk_tk_releasecheck.py' 2>/dev/null || true)"
[ -z "$STRAY" ] || die "version synchronization incomplete; old version remains in: $STRAY"

# ── 3) commit ──────────────────────────────────────────────────────────────
step "commit: $MSG"
# Include every synchronized text reference so no version bump is left behind.
git add -- Cargo.toml Cargo.lock src-tauri/Cargo.lock \
    web/package.json web/package-lock.json \
    docs/LIBRARY.md \
    "${VERSION_REF_FILES[@]}"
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
