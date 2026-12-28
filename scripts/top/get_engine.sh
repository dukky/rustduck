#!/bin/bash
# get_engine.sh NAME OUTDIR: fetch and build one engine of the peer or anchor lists, as peer-match.yml does.
set -euo pipefail
name=$1; out=$2; mkdir -p "$out"
eval "$(python3 -I - "$name" <<'EOF'
import json, shlex, sys
d = {}
for f in ("scripts/anchors-elite.json", "scripts/peers.json"):
    for a in json.load(open(f))["anchors"]:
        d[a["name"]] = a
a = d[sys.argv[1]]
for k in ("repo", "ref", "kind", "pkg", "bin", "dir", "make_args", "out", "net_url", "net_sha256", "net_path", "net_env",
          "asset_url", "asset_sha256", "asset_env", "asset_lib"):
    print(f"P_{k}={shlex.quote(a.get(k, ''))}")
EOF
)"
if [ "$P_kind" = release ]; then
  curl -sSfL -o "$out/$name.file" "$P_asset_url"
  echo "$P_asset_sha256  $out/$name.file" | sha256sum -c -
  if [ -n "$P_asset_lib" ]; then
    sudo apt-get update -qq && { sudo apt-get install -y -qq libasound2t64 || sudo apt-get install -y -qq libasound2; }
    cp -L "$(ldconfig -p | awk -v l="$P_asset_lib" '$1 == l {print $NF; exit}')" "$out/$P_asset_lib"
  fi
  printf '#!/bin/sh\nd=$(dirname "$0")\nexec env %s LD_LIBRARY_PATH="$d" "$d/%s.file" "$@"\n' "$P_asset_env" "$name" > "$out/$name"
else
  src=$(mktemp -d)
  git clone --quiet --depth 1 --branch "$P_ref" "https://github.com/$P_repo.git" "$src/peer-src"
  if [ -n "$P_net_url" ]; then
    mkdir -p "$(dirname "$src/peer-src/$P_net_path")"
    curl -sSfL -o "$src/peer-src/$P_net_path" "$P_net_url"
    echo "$P_net_sha256  $src/peer-src/$P_net_path" | sha256sum -c -
  fi
  case "$P_kind" in
    make) make -C "$src/peer-src/$P_dir" -j"$(nproc)" $P_make_args > "$out/$name.build.log" 2>&1 || { tail -30 "$out/$name.build.log"; exit 1; }
          cp "$src/peer-src/$P_out" "$out/$name" ;;
    *) echo "kind $P_kind not handled"; exit 1 ;;
  esac
fi
chmod +x "$out/$name" "$out/$name.file" 2>/dev/null || true
printf 'uci\nisready\nposition startpos\ngo depth 4\n' | (cat; sleep 2; echo quit) | "$out/$name" 2>&1 | grep bestmove
