# `deploy/` automation

Small, dependency-light Python helpers for operating the engine: data
preparation, model handling, release checks and host diagnostics. Every tool
is runnable on its own (`python3 deploy/tk_<name>.py --help`) and has a
matching `chk_tk_<name>.py` self-check.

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

Each check builds its own temporary fixtures and exits non-zero on failure:

```bash
python3 deploy/chk_tk_jsonsplit.py
python3 deploy/chk_tk_releasecheck.py
```

`scripts/ci-check.sh` additionally parses every shell and Python file in this
directory, so a syntax error fails CI even when no linter is installed.
