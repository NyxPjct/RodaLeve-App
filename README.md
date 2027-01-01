# SmoothVoicer

A free, open-source voice changer for Windows. Your friends hear a monster, an announcer or a squirrel, in games and on
Discord, while you talk into your own microphone. For Windows 10 and 11, in English and Brazilian Portuguese.

**[Download SmoothVoicer](https://github.com/NyxPjct/SmoothVoicer/releases/latest/download/SmoothVoicer-Setup.exe)**, or
see [all versions](https://github.com/NyxPjct/SmoothVoicer/releases). Windows may say it doesn't recognize the app,
because it has no paid signature: click **More info**, then **Run anyway**. When a new version comes out, a button inside
the app installs it.

**Is the app in Portuguese?** Click **English** at the top of the window. [More about the language](#change-the-language).

![The SmoothVoicer window: a big mouth for the chosen voice on the left, and a wall of voices on the right](docs/imagens/smoothvoicer.png)

## Change the language

On a new PC, the app opens in English, unless Windows is in Portuguese. If you used it before version 1.1.0, it stays in
Portuguese until you change it.

To change it from Portuguese to English, click **English** at the top of the window, next to **Ajustes** (Settings):

![The top of the window in Portuguese, with a circle around the English button](docs/imagens/mudar-para-ingles.png)

The whole app changes right away, and it remembers your choice. You can also do it in the settings:

1. Click **Ajustes** at the top of the window.
2. Under **Idioma (Language)**, the first item, click **English**.

Don't see the **English** button? Your version is older than 1.1.0. Click **Atualizar agora** (Update now) at the bottom of
the window, or download the app again from the link above.

*Em português: clique em **Português**, no topo da janela.*

## What it does

- **38 voices**, plus your own with no effect:
  - **People**: sexy male, soft female, announcer, female, male, husky female, deep, high, kid, baby, grandpa, grandma and
    whisper.
  - **Creatures**: monster, demon, giant, orc, zombie, ghost, witch, goblin, squirrel and alien.
  - **Machines**: robot, cyborg, helmet lord, computer, 8-bit, autotune and choir.
  - **Places**: radio, phone, megaphone, stadium, cave, cathedral, underwater and fan.
- **Voices that fit you.** The app learns the pitch you usually speak at, so "deep" sounds deep for any person.
- **Make your own voice.** Start from any voice, move the sliders, give it a name and keep it.
- **Keyboard shortcuts** that work with the game open: one for each voice, one to turn it on and off, and one to jump to
  your next favorite.
- **Hear it first.** Listen to yourself live, or record a short phrase and play it back in each voice.
- **Cleaner sound.** It removes background noise, like a fan or a keyboard, while you talk.
- **Everything happens on your PC.** Your voice isn't saved to a file and isn't sent anywhere by the app.

![The voice editor, with sliders for pitch, throat, growl and more](docs/imagens/criar-voz.png)

## How to use it

1. Click **Install virtual microphone**. Windows asks for permission once. If the virtual microphone doesn't show up,
   restart the PC.
2. Pick a voice and click **Turn voice on** before you open the game.
3. In the game or on Discord, leave the microphone on **Default**. If it only shows a list, pick **CABLE Output**.

Your real microphone comes back when you turn the voice off, close the app or shut down the PC.

The virtual microphone is [VB-CABLE](https://www.vb-cable.com), made by VB-Audio. It is donationware: free to use, and you
can support its author on that page. It isn't part of this repository. The app downloads it from VB-Audio's own site and
checks the file before opening it.

## What to expect

- The effects change **your** voice. They don't turn you into another person, and they don't copy anyone.
- The changed voice arrives slightly late. The effects add about 0.05 seconds, and Windows adds a bit more.
- The better your microphone, the better every voice sounds. Headphones keep the sound from going back into it.
- Some games and servers have rules about voice changers. Check them, and don't use the app to pretend to be someone else.
- It has been tested on real Windows machines in the cloud, with simulated microphones, and on few home PCs so far.
  [Tell us how it went on yours](https://github.com/NyxPjct/SmoothVoicer/issues/new/choose). The form is in Portuguese,
  but you can answer in English.

## What it changes on your PC

- **Sound**, only while the voice is on: the default microphone becomes the virtual one. A second small program gives your
  real microphone back if the app crashes.
- **Startup**, only while the voice is on: the app opens with Windows, because without it the virtual microphone is silent.
- **Internet**: it talks to GitHub, to look for new versions, and to VB-Audio's site, if you install the virtual
  microphone. It doesn't send your data. Details are in the [security policy](.github/SECURITY.md) (in Portuguese).

It never enters the game or changes its files. To remove the virtual microphone, open **Settings** and click **Remove from
PC** before you uninstall the app.

## Coming from Smoth RunVoice or RodaLeve

Those were the names of this app until version 0.7.0, when it also had a **Modo Monstro** that changed Windows and the
games to help weak PCs. SmoothVoicer is only a voice changer.

The update button inside those versions can't reach this one, because the project's address changed along with the name.
Download SmoothVoicer once from the link at the top and install it: it replaces the old app, puts back what Modo Monstro
had changed, and keeps the voice you had picked. If a game is open at that moment, the app finishes putting things back
later, by itself.

## For developers

You need Rust and Node.js. `crates/core` has everything that isn't the window, and `app` has the window (Tauri and Svelte).

```bash
cargo test -p smoothvoicer-core
```

```bash
cd app && npm ci && npm test
```

The Windows installer comes out of this command, inside `app`:

```bash
npx tauri build
```

Outside GitHub Actions, set `GITHUB_REPOSITORY=NyxPjct/SmoothVoicer` before building, so the app knows where to look for
new versions.

Everything the app says is in `app/src/words`, one file for each language.

More, in Portuguese: [how to help](.github/CONTRIBUTING.md), [how the voices work](docs/modificador-de-voz.md),
[how to test on a real PC](docs/teste.md) and [what changed in each version](CHANGELOG.md).

## Credits and license

[GPL-3.0 or later](LICENSE). Noise removal uses [RNNoise](https://jmvalin.ca/demo/rnnoise/), through
[nnnoiseless](https://github.com/jneem/nnnoiseless) (BSD 3-Clause). The fonts are
[Anybody](https://github.com/EtceteraType/Anybody) and [Instrument Sans](https://github.com/Instrument/instrument-sans) (SIL Open
Font License 1.1).
