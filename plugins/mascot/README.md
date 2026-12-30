<p align="center">
  <img src="art/mascot.png" width="700" alt="The mascot waving, happy, dancing, being petted and sleeping">
</p>

# Norbanner Mascot

A little shark girl who lives on your screen. She walks along the taskbar,
climbs up your windows, hides behind the bar, gets bored, says what she thinks
and falls asleep when nobody is there.

[Léelo en español](README.es.md)

## What you can do with her

- **Pet her.** Move the pointer over her head. Not for too long: she gets annoyed.
- **Pick her up and throw her.** Drag her anywhere; let go while moving and she flies.
- **Feed her files.** Drop a file or a folder on her and she eats it. With
  Norbanner it is kept on the dashboard's shelf. The original stays where it was.
- **Ask her for things.** Right-click her and her panel opens: come, walk, run,
  climb, hide, show off, wave, dance, sing, spin, jump, stretch, cheer, sit or
  sleep.
- **Find her.** When she hides, a tab with her little face grows out of the bar.
  Click it and she comes out.
- **Choose who lives there.** Under *Character*: the shark girl; **Nila**, who
  plays records at night in a jacket several sizes too large; **Miga**, who
  bakes; **Hatsune Miku**, with her leek; or **Kasane Teto**, with her bread.
  Each has her own lines and something of her own in her hand.
- **Ask Miku and Teto for more.** Miku twirls her leek, sings to it, eats it and
  waves it as in the video. Teto eats her bread, hugs it, slashes with it, and
  turns plump for a while.
- **Dress the shark girl.** Under *Character* too: uniform or jacket, six things for her hair,
  and any colour you like for each part: her hair, its tips, her eyes, the bows,
  the clothes, the shoes and the tail. The shading follows the colour, and it all
  shows on her while you choose.

The panel wears the colours and the letter of your Norbanner.

## How she behaves

You choose it in her panel, under *Settings*, and her size too:

| | What she does |
| --- | --- |
| **Calm** | Mostly stays put, with a short walk now and then. |
| **Playful** | Walks and runs around, climbs windows, hides behind the bar, comes to see the pointer. This is how she comes. |
| **Naughty** | All that, and sometimes she takes your pointer for a second or two. |

The naughty one lets go at once if you pull hard, press a button or press
`Esc`. She never takes the pointer while you are typing or have a button
pressed, nor with a game or a film in full screen.

## What she notices

- Music: she listens, dances and sings.
- A low battery, the hour of the day, and that you have come back.
- Rain and cold, from Norbanner's weather.
- Your windows: she climbs up their sides, sometimes slips, and walks on their top
  edge. She goes along when you move them and falls when you close them.
- The bar, at whichever edge it is: she climbs it and hides behind it. Without one,
  she hides below the screen.
- A game or a film in full screen: she leaves that screen until it ends.

## What she takes from your computer

She is a program of her own, so she never slows down Norbanner. She is drawn by
the graphics card at the screen's pace, up to 60 frames a second, and more
slowly when she is still or asleep. On a laptop from 2019 (Ryzen 7 3700U) she
used about **1.5% of the processor and 70 MB of memory**. With a game or a
film in front, she draws nothing. If she ever stops answering, she closes and opens
by herself.

She sends nothing over the internet. She looks at where your windows are, not
at what is in them. Her settings are in
`%APPDATA%\Norbanner\plugins\mascot.json`.

## Install

In Norbanner: *Settings → Plugins → Norbanner Mascot → Install*. To have her
always there, leave *Open with Norbanner* on. She never needs administrator
rights.

She also works without Norbanner: download `norbanner-mascot.exe` from the
[releases](https://github.com/NobodyNot543/Norbanner/releases) and open it. She
needs Windows 10 or 11, 64-bit. The program is not signed, so Windows may warn
about it the first time when you download it yourself.

To send her away, right-click her and choose *Say goodbye*.

## Build

```powershell
cd plugins\mascot
cargo test
cargo build --release
```

She is written in Rust and drawn with Direct3D. The original drawing is a page,
[`source/prototype.html`](source/prototype.html), the other characters are in
[`source/cast.js`](source/cast.js), and `source/export.mjs` turns them into
`art/mascot.bin`.

## Credits and licence

The code is under the [MIT licence](../../LICENSE). **The drawings of Hatsune
Miku and Kasane Teto are not**: they are fan drawings, free and only for
non-commercial use.

- This program features an adaptation of Hatsune Miku, © Crypton Future Media,
  INC. 2007, licensed under a
  [CC BY-NC](https://creativecommons.org/licenses/by-nc/3.0/).
- Kasane Teto © 線 (Sen) / Mayo Oyamano / TWINDRILL.
- The shark girl is a fan drawing inspired by Ellen Joe, from *Zenless Zone Zero*
  (HoYoverse).

None of them is official, nor connected with or approved by Crypton Future Media,
TWINDRILL or HoYoverse. If you want to reuse them, read
[CHARACTERS.md](CHARACTERS.md) first.
