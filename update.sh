#!/usr/bin/env bash
# Builds pack.tsv. To update the lists, set COMMIT to a newer commit of libretro-database.
set -euo pipefail
cd "$(dirname "$0")"

COMMIT=b38daf5f8572d377696e3370d2c7a2a73bdbc32c

lists=()
for kind in no-intro hacks; do
    [ "$kind" = no-intro ] || lists+=(--hacks)
    for console in "Game Boy" "Game Boy Color" "Game Boy Advance"; do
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
# The first line names this exact content, so Diptych knows when it has a new pack
{ sha1sum < sources/titles.tsv | cut -d' ' -f1; cat sources/titles.tsv; } > pack.tsv
echo "pack.tsv: $(wc -l < sources/titles.tsv) titles"
