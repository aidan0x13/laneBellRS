#!/usr/bin/env bash
# Builds the Void Linux package with xbps-src and collects it into a local
# repository under dist/void/ that can be copied to a Void machine.
#
# usage: packaging/void/build.sh <void-packages checkout> [xbps-src options]
#   e.g. packaging/void/build.sh ~/void-packages
#        packaging/void/build.sh ~/void-packages -A x86_64-musl
#
# The checkout must already be bootstrapped (./xbps-src binary-bootstrap).
set -euo pipefail

if [[ $# -lt 1 || ! -x "$1/xbps-src" ]]; then
    sed -n '2,9p' "${BASH_SOURCE[0]}" | sed 's/^# \?//'
    exit 1
fi

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
vp="$(cd "$1" && pwd)"
shift

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$repo/Cargo.toml" | head -n1)"
template="$repo/packaging/void/srcpkgs/lanebellrs/template"
if ! grep -qx "version=$version" "$template"; then
    echo "build.sh: Cargo.toml is $version but the template is not; update it." >&2
    exit 1
fi

pkgdir="$vp/srcpkgs/lanebellrs"
rm -rf "$pkgdir"
cp -r "$repo/packaging/void/srcpkgs/lanebellrs" "$pkgdir"
mkdir -p "$pkgdir/files"

echo "Packing source…"
tar -C "$repo" \
    --exclude=./target --exclude=./.git --exclude=./dist \
    --sort=name --owner=0 --group=0 --numeric-owner --mtime='2026-01-01' \
    --transform "s,^\.,lanebellrs-$version," \
    -czf "$pkgdir/files/lanebellrs-$version.tar.gz" .

echo "Building with xbps-src…"
(cd "$vp" && ./xbps-src "$@" pkg lanebellrs)

out="$repo/dist/void"
mkdir -p "$out"
found=0
while IFS= read -r -d '' pkg; do
    cp -f "$pkg" "$out/"
    found=1
done < <(find "$vp/hostdir/binpkgs" -name "lanebellrs-${version}_*.xbps" -newer "$pkgdir/files/lanebellrs-$version.tar.gz" -print0)
if (( ! found )); then
    echo "build.sh: xbps-src finished but no package turned up in $vp/hostdir/binpkgs" >&2
    exit 1
fi

(cd "$out" && xbps-rindex -a ./*.xbps)
cp -f "$repo/packaging/void/README.txt" "$out/README.txt"

echo
echo "Repository ready in $out:"
ls -1 "$out"
