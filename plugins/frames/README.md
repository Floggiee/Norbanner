<p align="center">
  <img src="art/frames.png" width="735" alt="The 44 frames, each one around a round picture">
</p>

# Norbanner Frames

Moving round frames for your picture in Norbanner's bar. Thin, perfectly round and
drawn by the graphics card.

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

## And Steam's

The **Steam** tab shows the avatar frames of Steam's points shop, page by page, as
it does. Press one to wear it: it moves, and your picture turns square to fit it.

They belong to Valve and to each game's makers, and none comes with this plugin:
they are read from Steam while you look at them, and only the one you wear is
kept on your computer. This plugin is not Valve's, and does not use your Steam
account. Frames of adult-only games are left out.

## How it is used

Open it and its panel appears, with your own picture in every frame:

- Press a frame to wear it, or **No frame** to take it off.
- **Movement**: still, slow, normal or fast.
- In **Steam**, the numbers, the wheel and the arrow keys go from page to page.
- In the others, the arrow keys go from one frame to the next, and `Esc` closes the panel.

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

It uses the internet only for Steam's frames: when you open that tab, it asks
Steam for the list and its pictures, as a browser would, in your language. It
sends nothing else about you. The one you wear is kept in
`%LOCALAPPDATA%\Norbanner\frames`. It reads your account's picture, to show it in
the panel. Its settings are in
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

It is written in Rust. Each frame of its own is a small program for the graphics card, in
[`shaders`](shaders). The first drawings are a page,
[`source/prototype.html`](source/prototype.html), and
[`source/pictures.mjs`](source/pictures.mjs) makes the icon and the picture above.

## Licence

The code and the frames are under the [MIT licence](../../LICENSE). The letter,
Rubik, is under the [SIL Open Font License](art/fonts/OFL-Rubik.txt), and Google's
Material Symbols are under the
[Apache licence](art/fonts/LICENSE-MaterialSymbols.txt).
