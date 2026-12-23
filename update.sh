#!/usr/bin/env bash
# Builds pack.tsv. To update the lists, set COMMIT to a newer commit of libretro-database.
set -euo pipefail
cd "$(dirname "$0")"

COMMIT=b38daf5f8572d377696e3370d2c7a2a73bdbc32c

lists=()
for kind in no-intro hacks; do
    [ "$kind" = no-intro ] || lists+=(--hacks)
    for console in "Game Boy" "Game Boy Color" "Game Boy Advance" "Nintendo DS"; do
        list="sources/$COMMIT/$kind/$console.dat"
        if [ ! -f "$list" ]; then
            mkdir -p "${list%/*}"
            url="https://raw.githubusercontent.com/libretro/libretro-database/$COMMIT/metadat/$kind/Nintendo - $console.dat"
            curl --fail --silent --show-error --location --output "$list.part" "${url// /%20}"
            mv "$list.part" "$list"
        fi
        lists+=("$list")
    done
done

cargo run --quiet --release -- data/homebrew.tsv "${lists[@]}" > sources/titles.tsv
# The first line has the hash of the rest, and when that content was new, so Diptych can tell which pack is newer
hash=$(sha1sum < sources/titles.tsv | cut -d' ' -f1)
if [ -f pack.tsv ] && [ "$(head -n 1 pack.tsv | cut -f1)" = "$hash" ] && head -n 1 pack.tsv | grep -q $'\t'; then
    first=$(head -n 1 pack.tsv)
else
    first="$hash"$'\t'"$(date -u +%Y-%m-%dT%H:%M:%SZ)"
fi
{ echo "$first"; cat sources/titles.tsv; } > pack.tsv.new
mv pack.tsv.new pack.tsv
echo "pack.tsv: $(wc -l < sources/titles.tsv) titles"
