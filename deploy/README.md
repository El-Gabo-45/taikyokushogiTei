# `deploy/` automation

Small, dependency-light Python helpers for operating the engine: data
preparation, model handling, release checks and host diagnostics. Tools are
runnable on their own (`python3 deploy/tk_<name>.py --help`); self-checks are
provided for operational workflows where applicable.

Most tools default to a **dry run** or a read-only report. Destructive
operations require an explicit `--apply`/`--force` flag.

## Dataset and JSONL

| Tool | Purpose |
| --- | --- |
| `tk_jsonl.py` | Validate JSONL rows and required fields. |
| `tk_jsonsplit.py` | Group-safe, deterministic train/val/test splits. |
| `tk_jsonmerge.py` | Merge shards with optional line/field dedupe. |
| `tk_jsonsample.py` | Deterministic count or fraction sampling. |
| `tk_jsonlfields.py` | Field inventory with types and numeric ranges. |
| `tk_datasetdiff.py` | Compare two data trees by path/content hash. |
| `tk_json2csv.py` | Export JSONL to CSV (flatten nested objects). |
| `tk_csv2jsonl.py` | Import CSV as JSONL with type coercion. |

## Models and tournaments

| Tool | Purpose |
| --- | --- |
| `tk_modelindex.py` | Inventory model files with size/mtime/SHA-256. |
| `tk_modelsprune.py` | Keep the newest N model files (dry run by default). |
| `tk_tourneysummary.py` | Build standings from JSONL/JSON results. |

## NNUE lifecycle

`training/train.py` writes float `.pt` checkpoints and a quantized TKN1
network; `.pt` checkpoints must be exported before the engine can load them.
`training/export_checkpoint.py` does that conversion and reuses the normal
quantization/saturation checks. The deploy helpers derive field metadata from
`rules/nnue_arch.json`, report the actual Rust/Python test sources, run USI
admission matches with candidate/baseline networks, and store/register/
promote candidates.

```bash
make nnue-export-checkpoint CHECKPOINT=checkpoints/best.pt NET=nets/candidate.tkn
make nnue-admit NET=nets/candidate.tkn NNUE_BASELINE=models/teacher.tkn
make nnue-release NET=nets/candidate.tkn NNUE_BASELINE=models/teacher.tkn NNUE_RUN=run-001
make nnue-test
```

`nnue-release` runs parity and head-to-head admission before the artifact vault,
manifest registration and teacher promotion. It requires a verified baseline;
the default is `models/teacher.tkn`. Admission uses the built USI engine and
defaults to 500 plies per game (`NNUE_MAX_PLIES`).

## Release and build

| Tool | Purpose |
| --- | --- |
| `tk_releasecheck.py` | Assert crate, web, Tauri, and both Cargo lockfiles share one version; release recovery can allow only a uniformly stale Tauri version. |
| `tk_buildcache.py` | Report Cargo `target/` size and stale artifacts. |
| `tk_webassets.py` | Verify `web/dist/index.html` references real files. |
| `tk_doclinks.py` | Check relative Markdown links and heading anchors. |

## Host and operations

| Tool | Purpose |
| --- | --- |
| `tk_envreport.py` | Reproducible OS/CPU/memory/toolchain inventory. |
| `tk_diskguard.py` | Fail fast when free disk space is below a threshold. |
| `tk_tmpclean.py` | Remove stale editor/temp files (dry run by default). |
| `tk_portcheck.py` | Assert a TCP port is open or closed. |
| `tk_httpcheck.py` | Smoke-test REST endpoints for status and JSON. |
| `tk_hashstate.py` | Reproducible content hash of a file tree. |

## Running the self-checks

Each check builds its own temporary fixtures and exits non-zero on failure.
`tk_selfcheck.py` discovers and runs all of them in parallel:

```bash
python3 deploy/tk_selfcheck.py            # every chk_tk_*.py
python3 deploy/tk_selfcheck.py --jobs 8
python3 deploy/chk_tk_jsonsplit.py        # a single check
```

The tools are wired into the normal workflow, not left as standalone files:

| Entry point | What it runs |
| --- | --- |
| `make deploy-check` | `tk_selfcheck.py` (all discovered self-checks) |
| `make nnue-test` | Rust/Python NNUE tests and NNUE/admission deploy self-checks |
| `make nnue-admit` | Rust network verification and head-to-head USI admission |
| `make nnue-release` | Parity + admission, then vault/register/promote |
| `make deploy-release-check` | `tk_releasecheck.py` |
| `make deploy-web-check` | `tk_webassets.py` + `tk_doclinks.py` |
| `make deploy-report` | `tk_envreport.py` + `tk_diskguard.py` |
| `make qa` | includes `deploy-check` |
| `scripts/ci-check.sh` | self-checks, release manifests and doc links |
| `.github/workflows/ci.yml` | the same checks on every push/PR |
| `scripts/release.sh` | version agreement before and after the bump |
| `scripts/build-pages.sh` | verifies the built `web/dist` asset references |

`scripts/ci-check.sh` additionally parses every shell and Python file in this
directory, so a syntax error fails CI even when no linter is installed.
