<p align="center">
  <img src="art/frames.png" width="735" alt="The 44 frames, each one around a round picture">
</p>

# Norbanner Frames

Moving round frames for your picture and your logo in Norbanner's bar. Thin,
perfectly round and drawn by the graphics card.

[Léelo en español](README.es.md)

## The 44 frames

| | |
| --- | --- |
| **Jewels** | Titanium, Gold, Pearl, Diamonds, Opal, Chrono, Carbon, Obsidian |
| **Light** | Neon, Comet, Eclipse, Orbits, Aurora, Holographic, Silk |
| **Elements** | Crystal, Plasma, Lava, Ocean, Galaxy |
| **Films** | Code, Duel, Runes, Spell, Reactor, Horizon, Hyperspace, Film, Grid, Noble blood |
| **Games** | Snake, Blocks, Shield, Life & mana, Portals, Chrome city, Cubes, Rhythm, Legendary, Turbo |
| **Anime** | Aura, Magic seal, Petals, Tide |

All of them are original drawings. They bring to mind a kind of film or game, but
carry no one's logos nor characters.

## How it is used

Open it and its panel appears, with your own picture in every frame:

- **Picture** and **Logo** have each their own frame, or none.
- **Movement**: still, slow, normal or fast.
- The arrow keys go from one frame to the next, and `Esc` closes the panel.

What you choose shows in the bar at once. To open the panel again, open *Norbanner
Frames* from the launcher or press *Open* in *Settings → Plugins*.

The panel wears the colours and the letter of your Norbanner, and speaks its
eight languages.

## What it takes from your computer

It is a program of its own, so it never slows down Norbanner. It draws 30 times a
second, and only the small squares where the frames are. It draws nothing while
the bar does not show, with a game or a film in full screen, or with the screen
off or locked. With the battery saver on, or Windows' animations off, the frames
stay still.

It sends nothing over the internet. It reads your account's picture and the logo
you chose in Norbanner, to show them in the panel. Its settings are in
`%APPDATA%\Norbanner\plugins\frames.json`.

## Install

It needs **Norbanner 0.2.47 or newer**, and Windows 10 or 11, 64-bit.

In Norbanner: *Settings → Plugins → Norbanner Frames → Install*. Leave *Open with
Norbanner* on to have your frames always there. It never needs administrator
rights. When you remove it, the bar goes back to how it was.

## Build

```powershell
cd plugins\frames
cargo test
cargo build --release
```

It is written in Rust. Each frame is a small program for the graphics card, in
[`shaders`](shaders). The first drawings are a page,
[`source/prototype.html`](source/prototype.html), and
[`source/pictures.mjs`](source/pictures.mjs) makes the icon and the picture above.

## Licence

The code and the frames are under the [MIT licence](../../LICENSE). The letter,
Rubik, is under the [SIL Open Font License](art/fonts/OFL-Rubik.txt), and Google's
Material Symbols are under the
[Apache licence](art/fonts/LICENSE-MaterialSymbols.txt).
