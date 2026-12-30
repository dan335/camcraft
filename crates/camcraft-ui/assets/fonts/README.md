# Fonts

The CamCraft Design System's typefaces, bundled in the binary so the app looks the same
everywhere and never fetches anything (the design system's own `tokens/fonts.css` loads them
from Google Fonts as a stand-in, and asks for local files).

| File | Source | Licence |
|---|---|---|
| `IBMPlexSans-{Regular,Medium,SemiBold}.ttf` | IBM Plex v6.4.0, `IBM-Plex-Sans/fonts/complete/ttf/` (github.com/IBM/plex) | SIL OFL 1.1, `OFL-IBMPlexSans.txt` |
| `FiraCode-{Regular,Medium}.ttf` | npm `firacode@6.2.0`, `distr/ttf/` | SIL OFL 1.1, `OFL-FiraCode.txt` |
| `lucide-subset.ttf` | npm `lucide-static@1.47.0`, `font/lucide.ttf`, cut to the icons in `src/widgets.rs` | ISC, `LICENSE-Lucide.txt` |

The Lucide font is 900 KB whole, so only the glyphs the app draws are kept. To add an icon, look
its codepoint up in `font/codepoints.json` of the same package, add it to `Icon` in
`src/widgets.rs`, and cut the font again with every codepoint listed there:

```text
pip install fonttools
pyftsubset lucide.ttf --output-file=lucide-subset.ttf --unicodes="U+E13D,U+E1B2,U+E070,U+E06D,U+E06F,U+E09E,U+E18E,U+E151,U+E19E,U+E0D9,U+E0D7,U+E334,U+E042,U+E13C,U+E12E,U+E15F,U+E160,U+E3E9,U+E3EA,U+E147,U+E243,U+E244,U+E120,U+E148,U+E167,U+E29A,U+E061,U+E581,U+E1C1,U+E2E5,U+E529,U+E231,U+E38B,U+E58D,U+E0C3,U+E259,U+E29F"
```

The last twelve are the tree's pictures of what a row is: sliders-horizontal, box, brick-wall,
layout-dashboard, move-3d, layers, mountain, spline, drill, file-code, pin, a
fixture's, and factory, a machine's
([decision 0095](../../../../docs/decisions/0095-how-the-tree-is-drawn.md)). The
font was last cut with fontTools 4.69.1 from the same `lucide-static@1.47.0`.
