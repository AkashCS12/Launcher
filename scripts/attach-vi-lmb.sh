#!/usr/bin/env bash
# Adds a VI LMB package to a VI Launcher release, so Check GitHub for updates can install both.
# Usage: attach-vi-lmb.sh <vi release tag> <VI-LMB-v*-win64.zip>
set -euo pipefail
tag=$1
src=$2
repo=${GITHUB_REPOSITORY:?}
name=$(basename "$src")
case "$name" in VI-LMB-v*-win64.zip) ;; *) echo "Not a VI LMB package: $name" >&2; exit 1 ;; esac
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Standard forward-slash entry names, and the build details VI reads before downloading.
python3 -I - "$src" "$work/$name" "$work/VI-LMB-BUILD.txt" <<'PY'
import sys, zipfile
src, dst, build = sys.argv[1:4]
with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zout:
    found = None
    for info in zin.infolist():
        name = info.filename.replace("\\", "/")
        if not name.startswith("VI-LMB/") or ".." in name.split("/"):
            sys.exit(f"Unexpected entry {info.filename}")
        out = zipfile.ZipInfo(name, date_time=info.date_time)
        out.compress_type = zipfile.ZIP_DEFLATED
        out.external_attr = info.external_attr
        data = b"" if name.endswith("/") else zin.read(info)
        zout.writestr(out, data, compresslevel=9)
        if name == "VI-LMB/bin/BUILD.txt":
            found = data
    if not found or not found.startswith(b"VI LMB") or b"source_tree=" not in found:
        sys.exit("The package has no VI LMB build details")
    open(build, "wb").write(found)
PY

gh release download "$tag" --repo "$repo" --pattern SHA256SUMS.txt --dir "$work/old"
{
  grep -v -E "[[:space:]]\*?(VI-LMB-v.*-win64\.zip|VI-LMB-BUILD\.txt)$" "$work/old/SHA256SUMS.txt" || true
  (cd "$work" && sha256sum "$name" VI-LMB-BUILD.txt)
} > "$work/SHA256SUMS.txt"
cat "$work/SHA256SUMS.txt"
gh release upload "$tag" "$work/$name" "$work/VI-LMB-BUILD.txt" "$work/SHA256SUMS.txt" --clobber --repo "$repo"
# Only one VI LMB package per release.
for old in $(gh release view "$tag" --repo "$repo" --json assets --jq '.assets[].name' | grep -E '^VI-LMB-v.*-win64\.zip$' | grep -vx "$name" || true); do
  gh release delete-asset "$tag" "$old" --repo "$repo" --yes
done
