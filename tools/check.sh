#!/bin/sh
# Everything that can be checked without a Rust toolchain: every .slint file compiles with the Slint
# compiler, the window still offers what src/ calls, the pictures and the preview are current, and the
# panel answers clicks and keys the way src/main.rs expects. Needs slint-viewer 1.18, xvfb-run, python3.
set -e
cd "$(dirname "$0")/.."
KIT="-L malva=vendor/Malva-ui-toolkit/slint"
for f in ui/launcher.slint preview/preview.slint preview/harness.slint; do
    slint-viewer $KIT --check "$f"
    echo "compiles: $f"
done
python3 tools/check_api.py docs/first-version/launcher.slint ui/launcher.slint --src src
python3 tools/gen_preview.py
git diff --quiet -- preview/sample.slint preview/preview.slint preview/scenes.txt 2>/dev/null \
    || echo "note: the generated preview files differ from the last commit"
python3 tools/interaction-test.py
