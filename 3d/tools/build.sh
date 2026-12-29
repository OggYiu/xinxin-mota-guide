#!/usr/bin/env bash
# Builds the parts of 3d/ that nobody wrote by hand. README.md says where they come from.
#   3d/tools/build.sh kit                models/kit.glb, the tower itself. Needs Blender, takes about 30 seconds on an Apple M6
#   3d/tools/build.sh hero zombie ...    models/<name>.glb, the figures, from .cache/sculptures/<name>.glb
#   3d/tools/build.sh fonts <folder>     fonts/, cut down to the characters that js/text.js uses. Do this whenever a text changes!
#   3d/tools/build.sh sounds <folder>    audio/, from the recordings
#   3d/tools/build.sh vendor             vendor/three.min.js
# Needs Node.js and uv. MODULES: the package.json of another project whose node_modules have what package.json asks for.
set -eo pipefail
cd "$(dirname "$0")"
export PYTHONDONTWRITEBYTECODE=1
py() { if [ -n "$PYTHON" ]; then "$PYTHON" "$@"; else uv run --quiet --no-project --python 3.12 --with-requirements requirements.txt python "$@"; fi; }
modules() { [ -n "$MODULES" ] || [ -d node_modules ] || npm install --silent --no-audit --no-fund; }
[ $# -gt 0 ] || { sed -n '2,8p' build.sh; exit 1; }
case $1 in
  kit)
    modules
    blender -b --factory-startup --python kit/kit.py 2>&1 | grep -E "^(wrote|baking)|Error|line [0-9]"
    node pack.mjs --off 0.003 ../models/kit.glb
    ;;
  fonts) py fonts.py "$2" .. ;;
  sounds) py sound/cut.py "$2" ../audio ;;
  vendor)
    [ -d node_modules ] || npm install --silent --no-audit --no-fund
    { echo "/* three.js r188 with its GLTFLoader and SkeletonUtils, cut down to what this page needs: MIT licence, Copyright 2010-2026 three.js authors. meshopt_decoder: MIT licence, Copyright 2016-2026 Arseny Kapoulkine. See LICENSES.txt */"
      npx esbuild vendor/three-entry.js --bundle --minify --format=esm --target=es2020 --legal-comments=none --log-level=warning; } > .cache/three.min.js
    mv .cache/three.min.js ../vendor/three.min.js
    ls -la ../vendor/three.min.js
    ;;
  *)
    modules
    for name; do
      [ -f ".cache/sculptures/$name.glb" ] || { echo "There is no .cache/sculptures/$name.glb. README.md says how to get it."; exit 1; }
      py figures/figure.py "$name" ".cache/sculptures/$name.glb" "../models/$name.glb"
      node pack.mjs --off 0.004 "../models/$name.glb"
      [ "$name" != skeleton ] || node pack.mjs --off 0.004 ../models/skull.glb
    done
    ;;
esac
