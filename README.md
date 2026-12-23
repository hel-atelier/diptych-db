# diptych-db

The titles of known Game Boy, Game Boy Color, Game Boy Advance and Nintendo DS games, for [Diptych](https://github.com/hel-atelier/diptych). It contains names and hashes only, no games.

## Build the pack

```bash
./update.sh
```

This downloads the lists at a fixed commit and writes `pack.tsv`. The first line has the SHA-1 of all other lines and the time when they were new. Every other line describes one ROM file: its SHA-1, title, version, region, game code, base game, CRC-32 and the name of its cover in the [libretro collection](https://github.com/libretro-thumbnails), which may not have one, separated by tabs. All but the first two may be empty. The game code is in the header of GBA and DS games, also after a hack. Those of DS games start with `NTR-` here, because many are also the code of another game on the GBA; codes that several games share are left out, and so are those of games with the region *World*, which are mostly homebrew with made-up codes. Only hacks have a base game. To use it in Diptych, copy it to `core/metadata/src/main/assets/metadata/pack.tsv`.

*Legend, The* becomes *The Legend*. Notes on languages and hardware are dropped; all others, such as *Rev 1* or *Proto*, are the version.

## Publish it

Diptych downloads `pack.tsv` from the latest release of this repository:

```bash
gh release create "$(date -u +%Y-%m-%d)" pack.tsv --title "Titles of $(date -u +%Y-%m-%d)"
```

Diptych cannot read a private repository. If the columns ever change, publish under another file name: older versions of Diptych keep reading this one.

## Sources

| Source | Used for | Licence |
|---|---|---|
| [libretro-database](https://github.com/libretro/libretro-database), from [No-Intro](https://datomatic.no-intro.org) | Released games | CC BY-SA 4.0 |
| [libretro-database](https://github.com/libretro/libretro-database), `metadat/hacks` | Hacks and translations | CC BY-SA 4.0 |
| `data/homebrew.tsv` | Homebrew, computed from the official releases. Wins over the lists | CC BY-SA 4.0 |

## Licence

The generator is GPL-3.0-or-later (`LICENSE`). `pack.tsv` and `data/` are CC BY-SA 4.0 (`LICENSE-DATA`).
