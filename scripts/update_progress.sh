#!/usr/bin/env bash
set -euo pipefail

START_SECONDS=$SECONDS
log() {
  printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*" >&2
}

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPTS="$ROOT/shine-rust/scripts"
OUTPUT_DIR="${PROGRESS_OUTPUT_DIR:-$ROOT/shine-rust/progress}"
JSON_DIR="${PROGRESS_JSON_DIR:-/tmp}"
TMP_BASE="${TMPDIR:-/tmp}"
WORK_DIR="$(mktemp -d "$TMP_BASE/shine-progress.XXXXXXXX")"
trap 'rm -rf -- "$WORK_DIR"' EXIT

log "Starting progress update (output=$OUTPUT_DIR, json=$JSON_DIR)"
if python3 "$SCRIPTS/export_progress_mcp.py" \
  "${GHIDRA_MCP_URL:-http://127.0.0.1:8089}" "$WORK_DIR"; then
  for name in ShineEng RendOGL; do
    if [[ "${SHINE_UPDATE_DECOMPILE_CACHE:-0}" == "1" ]]; then
      log "Refreshing $name decompile cache..."
      python3 "$SCRIPTS/ghidra_mcp.py" "/$name.dll" export-cache
    fi
    log "Checking $name decompile cache..."
    if ! python3 "$SCRIPTS/ghidra_mcp.py" "/$name.dll" check-cache; then
      log "WARNING: $name decompile cache is stale, missing or unverifiable. Run python3 scripts/ghidra_mcp.py /$name.dll export-cache to refresh it."
    fi
  done
else
  status=$?
  if [[ $status -ne 75 ]]; then
    exit "$status"
  fi
  log "WARNING: Offline export cannot verify or refresh decompile caches."
  # Ghidra treats a nested script directory as a Java package when both
  # it and its parent are on the script path. Use one flat, temporary bundle.
  mkdir "$WORK_DIR/scripts"
  cp "$SCRIPTS/ExportProgressInventory.java" \
    "$SCRIPTS/ghidra/"{ExportAnalysis,ValidateAnnotations,AuditFunctionBoundaries,AuditStaleReferences}.java \
    "$WORK_DIR/scripts/"
  for name in ShineEng RendOGL; do
    log "Running offline headless Ghidra export for $name.dll..."
    /opt/ghidra/support/analyzeHeadless "$ROOT" \
      'Hired team trial gold' -process "$name.dll" -noanalysis -readOnly \
      -scriptPath "$WORK_DIR/scripts" \
      -postScript ExportProgressInventory.java "$WORK_DIR/$name-inventory.json" \
      -postScript ExportAnalysis.java "$WORK_DIR/$name-analysis.json" \
      -postScript ValidateAnnotations.java "$WORK_DIR/$name-validation.json" \
      -postScript AuditStaleReferences.java "$WORK_DIR/$name-texts.json" --snapshot \
      -postScript AuditFunctionBoundaries.java "$WORK_DIR/$name-audit.json"
  done
fi

log "Generating ShineEng progress report and CSVs..."
python3 "$SCRIPTS/progress-report.py" "$WORK_DIR/ShineEng-inventory.json" \
  --dll "$ROOT/Bin/ShineEng.dll" \
  --json "$JSON_DIR/ShineEng-progress.json" \
  --csv "$OUTPUT_DIR/ShineEng.csv" \
  --structs-csv "$OUTPUT_DIR/ShineEng-structs.csv" \
  --enums-csv "$OUTPUT_DIR/ShineEng-enums.csv" \
  --globals-csv "$OUTPUT_DIR/ShineEng-globals.csv"

log "Generating RendOGL progress report and CSVs..."
python3 "$SCRIPTS/progress-report.py" "$WORK_DIR/RendOGL-inventory.json" \
  --dll "$ROOT/Bin/RendOGL.dll" \
  --json "$JSON_DIR/RendOGL-progress.json" \
  --csv "$OUTPUT_DIR/RendOGL.csv" \
  --structs-csv "$OUTPUT_DIR/RendOGL-structs.csv" \
  --enums-csv "$OUTPUT_DIR/RendOGL-enums.csv" \
  --globals-csv "$OUTPUT_DIR/RendOGL-globals.csv"

log "Checking exported struct CSVs for broken/deleted references..."
if grep -nE -- '-BAD-|was deleted' \
  "$OUTPUT_DIR/ShineEng-structs.csv" "$OUTPUT_DIR/RendOGL-structs.csv" >&2; then
  log "ERROR: broken or deleted struct references found in exported structs CSVs"
  exit 1
fi

log "Generating analysis reports..."
python3 "$SCRIPTS/analysis_report.py" "$WORK_DIR" "$OUTPUT_DIR"
log "Generating annotation quality reports..."
python3 "$SCRIPTS/annotation_quality.py" "$WORK_DIR" "$OUTPUT_DIR" "$JSON_DIR" "$@"

if [[ "${SHINE_CAPTURE_DEMO:-0}" == "1" ]]; then
  log "Capturing demo comparison screenshots (SHINE_CAPTURE_DEMO=1)..."
  python3 "$SCRIPTS/progress_page.py" --capture --progress-dir "$OUTPUT_DIR"
fi

log "Progress update complete in $((SECONDS - START_SECONDS))s"
