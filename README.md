<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo/logo-light.svg">
  <img src="brand/logo/logo.svg" alt="Neatfall" width="360">
</picture>

**Downloads that land neatly.** Neatfall is a free, open-source Windows app that
sorts your finished downloads into folders: Installers, Images, Videos, Audio,
Documents, Archives, Code and Other.

**[Download it from the website](https://jatinpal548.github.io/Neatfall/)** or from
[Releases](https://github.com/jatinpal548/Neatfall/releases/latest). It needs 64-bit Windows.

The installer isn't signed yet, so Windows may warn about an unknown publisher.
GitHub builds it from this code, and the website shows its SHA-256 code.

- **Straight away.** Files are sorted as soon as they finish downloading.
- **See it first.** Nothing moves until you agree to a preview.
- **Undo any time.** Files you put back stay where you put them.
- **Nothing is lost.** It never deletes or overwrites. A taken name becomes `name (1)`.
- **Your folders stay as they are.** Only loose files directly in Downloads move.
- **Private.** No account, no tracking, and Neatfall never goes online.

You can change the folders, file types and waiting time in Settings, or send files
to a folder by words in their name.

## Build it yourself

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) and Microsoft's
C++ Build Tools.

    npm install
    npm run build       # installer: target/release/bundle/nsis
    npm run dev         # run without installing
    cargo test          # engine tests

If Windows reports `LNK1104`, move the project to a shorter path.

## What's inside

| Folder | Contents |
|---|---|
| `engine/` | The sorting engine and `neatfall-cli`, a command line version |
| `app/` | The window, tray icon and installer settings |
| `website/` | The website. `npm run site` builds it into `website/dist` |
| `brand/` | Logo, icons, colours and guidelines |

Settings and undo history are kept in `%LOCALAPPDATA%\app.neatfall.desktop`.

## Licence

MIT. The Archivo and Anek Devanagari fonts in `app/ui/fonts` use the SIL Open Font
License. The website uses [GSAP](https://gsap.com) under its own standard licence and
[GoatCounter](https://www.goatcounter.com)’s counting script under the ISC licence.
The3rdFloor Co. name and logo belong to The3rdFloor Co. and aren't covered by the MIT licence.

## Built by

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/built-by-light.png">
  <img src="brand/built-by.png" alt="The3rdFloor Co." width="260">
</picture>
