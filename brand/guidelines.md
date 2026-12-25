# Neatfall brand guidelines

See everything in use: open `brand-sheet.html`.

## The idea

Printers kept metal letters, called **sorts**, in a **type case**: one box per
letter, with bigger boxes for the letters used most. Neatfall is a type case
for downloads. Every file is a block marked with its ending, every folder is a
box, and fuller folders get wider boxes.

## Name

**Neatfall**: files fall into Downloads and land neat.

- One word. Capital N in sentences; the logo is all lowercase.
- Tagline: **Downloads that land neatly.**
- In one line: Neatfall is a free, open-source app that sorts your finished
  downloads into folders.
- Promise: see it first, undo it any time, nothing leaves your PC.

## Logo

| File in `logo/` | Use |
|---|---|
| `logo.svg` | First choice, on sage, paper or white |
| `logo-light.svg` | On ink |
| `logo-one-colour.svg` | One-colour printing |
| `logo-level.svg`, `logo-level-light.svg` | Tight places with no room above for the "f" |
| `icon.svg` | App icon, 40 px and larger |
| `icon-small.svg` | App icon below 40 px, redrawn to stay crisp |
| `tray-for-*-taskbar.svg` | Windows tray |

- The notch in each foot is the "nick" of real metal type. Keep it.
- Leave clear space around the logo equal to the width of the "n" block.
- Smallest full logo: 96 px wide. Use the icon below that.
- Only the "f" may be red or tilted. Don't round corners, outline or add shadows.

`icons/` has PNGs and `neatfall.ico`. The letters are outlines of Archivo,
stored in `letters.json`. After changing the art in `build.mjs`, run
`node brand/build.mjs` from the project folder.

## Colour

| Name | Hex | Use |
|---|---|---|
| Sage | #9FB6A8 | Boxes and large areas |
| Ink | #141B17 | Text, blocks, frames, buttons |
| Paper | #EEF2EC | Page background |
| Red | #C8103E | The block that is moving, and the app icon |

Contrast: Ink on sage 8.1:1, ink on paper 15.5:1, white on red 5.8:1,
quiet text on paper 6.9:1, error text on paper 6.9:1.

Errors use a darker shade of the red as text, and always say what happened.
`tokens.css` holds every value, plus the dark theme.

## Type

Archivo, one variable font used at three widths, with Anek Devanagari for Hindi
(both SIL Open Font License).

| Use | Weight | Width |
|---|---|---|
| Blocks | 900 | 62% |
| Headings | 800 | 75% |
| Buttons, labels | 650 | 100% |
| Text | 400 | 100% |

14 px minimum. The app includes the font files, because Neatfall never goes
online. The website should host them too.

## Shape

Square corners. No shadows, gradients, outlines around panels or icons in
circles. Things are separated by a change of colour or a thick ink frame.

## Motion

One idea: a red block drops, touches down, straightens and turns to ink.
Nothing loops. Switch it off when Windows animations are off.

## Voice

Calm, plain, exact.

- Name the file and the folder: "Moved setup.exe to Installers."
- For problems, say what happened and what happens next.
- Avoid: "Oops", exclamation marks, "smart", "AI-powered", "supercharge".
- Never claim more than the app does.
