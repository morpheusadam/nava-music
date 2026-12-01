# Pets: credits and licenses

Nava's pet (Settings > Pet) uses only sprites that may be redistributed.

| Asset | Source | License | Used as |
|---|---|---|---|
| `oneko/oneko.gif` (Neko cat sprite sheet, 8x4 frames of 32 px) | [adryd325/oneko.js](https://github.com/adryd325/oneko.js), after the classic Neko program | MIT, Copyright (c) 2022 adryd (see `oneko/LICENSE`) | `src/assets/pets/oneko.gif` |
| `oneko/oneko.js` | same repository | MIT | Reference only: the sprite map and the idle / sleep / scratch behaviour were ported to `src/components/Pet.svelte` |

Colour variants (ginger, shadow, mint) are CSS filters on the same sprite, not new artwork.

## Original Nava pets (CC0)

Shiba, Kitsune, Tanuki, Red panda, Bunny, Penguin, Hamster, Mochi slime and Chibi dragon are original 16x16 pixel art
drawn for Nava as character grids in `src/lib/petsprites.ts` (no external artwork, no copyrighted characters).
They are dedicated to the public domain under CC0 1.0 (see `nava/LICENSE`). Moods without their own frames
(sad, angry, mysterious...) are shown with tints, overlays (rain cloud, hearts, notes, sparks) and animation speed.

Not included, on purpose:
- **vscode-pets** (tonybaloney/vscode-pets): the code is MIT, but its pet artwork comes from separate itch.io artists
  (seethingswarm, NVPH Studio, Elthen, Marc Duiker and others) whose asset licenses do not clearly allow redistribution
  inside another app.
- **WindowPet** (SeakMengs/WindowPet): MIT code, but the sprites are collected from many third-party packs with
  their own terms.
