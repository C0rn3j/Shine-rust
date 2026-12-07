#!/usr/bin/env bash
set -euo pipefail

rm -f /tmp/ShineEng-inventory.json
/opt/ghidra/support/analyzeHeadless '/home/c0rn3j/_MOUNT_AI/HTT' \
  'Hired team trial gold' -process ShineEng.dll -noanalysis -readOnly \
  -scriptPath "/home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts" \
  -postScript ExportProgressInventory.java /tmp/ShineEng-inventory.json

rm -f /tmp/RendOGL-inventory.json
/opt/ghidra/support/analyzeHeadless '/home/c0rn3j/_MOUNT_AI/HTT' \
  'Hired team trial gold' -process RendOGL.dll -noanalysis -readOnly \
  -scriptPath "/home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts" \
  -postScript ExportProgressInventory.java /tmp/RendOGL-inventory.json


python /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts/progress-report.py /tmp/ShineEng-inventory.json \
  --dll /home/c0rn3j/_MOUNT_AI/HTT/Bin/ShineEng.dll \
  --json /tmp/ShineEng-progress.json \
  --csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/ShineEng.csv \
  --structs-csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/ShineEng-structs.csv

python /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/scripts/progress-report.py /tmp/RendOGL-inventory.json \
  --dll /home/c0rn3j/_MOUNT_AI/HTT/Bin/RendOGL.dll \
  --json /tmp/RendOGL-progress.json \
  --csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/RendOGL.csv \
  --structs-csv /home/c0rn3j/_MOUNT_AI/HTT/shine-rust/progress/RendOGL-structs.csv
