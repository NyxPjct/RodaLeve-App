# Smoth RunVoice

A free, open-source Windows app with two jobs: it frees up a weak PC while you play, and it changes your voice in games
that use a microphone. For Windows 10 and 11. The app itself is in Brazilian Portuguese.

**[Download Smoth RunVoice](https://github.com/NyxPjct/RodaLeve-App/releases/latest/download/Smoth-RunVoice-Setup.exe)**,
or see [all versions](https://github.com/NyxPjct/RodaLeve-App/releases). Windows may say it doesn't recognize the app,
because it has no paid signature: click **More info**, then **Run anyway**. After that, it updates itself from the inside.

> Until version 0.6.0 this app was called **RodaLeve**. Updating replaces the old one and keeps your settings.

## Monster Mode (Modo Monstro)

One click prepares Windows and your games. Another click puts everything back.

![The Monster Mode page, with the Supernova 5000 and Kaibam 777 cards](docs/imagens/modo-monstro.png)

- **PC checkup**: looks at each part, reads the errors Windows wrote down, and tells you what to fix first.
- **Game watcher**: notices when any game opens and holds back the programs that are busy in the background. When you
  leave the game, they go back to normal.
- **Automatic light mode**: lowers the graphics settings before the game opens, and puts them back in place if the game
  changes them. Works with FiveM, GTA V (Legacy), ArcaneMP, Hogwarts Legacy and Unreal Engine games you have opened at
  least once. GTA V Enhanced isn't supported yet.
- **Supernova 5000 and Kaibam 777**: the app's "virtual" graphics card and processor. They are a layer on top of your real
  parts: they get the most out of them, and they don't create new power.
- **Out of the way**: while you play, the window leaves memory and only the small watcher stays.

## Voice changer (Modificador de voz)

Other players hear your changed voice, in games and on Discord.

![The voice changer page, on air, with ten voices to pick from](docs/imagens/modificador-de-voz.png)

- **Ten voices**: deep, monster, male, female, high, squirrel, robot, radio, cave and normal, with a slider to make each
  one lower or higher.
- **Everything happens on your PC.** Your voice is never recorded or sent anywhere by the app.
- **Hear yourself first**: test any voice with headphones before you use it.
- **Your real microphone comes back** when you turn it off, close the app, or shut down the PC.

To use it:

1. Open **Modificador de voz** and click **Instalar microfone virtual**. Windows asks for permission once. If the virtual
   microphone doesn't show up, restart the PC.
2. Pick a voice and click **Ligar modificador** before you open the game.
3. In the game, leave the microphone on **Default**. If it only shows a list, pick **CABLE Output**.

The virtual microphone is [VB-CABLE](https://www.vb-cable.com), made by VB-Audio. It is donationware: free to use, and you can
support its author on that page. It isn't part of this repository. The app downloads it from VB-Audio's own site and
checks the file before opening it.

## What to expect

- It doesn't turn your graphics card into a more expensive one. Your own card still draws the game.
- Light mode makes the picture worse. That is where the extra speed comes from.
- A PC far below a game's minimum still won't run it well, and a crowded server is still heavy.
- The changed voice arrives slightly late. The effect itself adds about 0.04 seconds, and Windows adds a bit more.
- Some games have rules about voice changers. Check the rules of the server you play on, and don't use it to pretend to
  be someone else.
- It has been tested on real Windows machines in the cloud, with simulated games and microphones, and on few home PCs so far.
  [Tell us how it went on yours](https://github.com/NyxPjct/RodaLeve-App/issues/new/choose).

## What it changes on your PC

**In games:** only the settings files in your user folder. A copy is saved before any change, in
`%LOCALAPPDATA%\io.github.rodaleve\jogos\originais`. It never changes the game's own files and never enters the game while
it runs.

**In Windows:** only what you leave checked in Monster Mode, and only for your user: Xbox background recording, Game Mode,
transparency, programs that start by themselves, and the app itself starting with Windows. On PCs with two graphics
cards, it asks Windows to open each game on the stronger one. It doesn't replace drivers, overclock, or turn off your
antivirus or Windows services.

**In open programs**, only while the game is in front: browsers, torrent clients, Office and others known to be heavy
wait their turn. Nothing is closed or paused, and a second small program lets them go if the app crashes. It doesn't
touch the game, Windows, antivirus, anti-cheat, or any program it doesn't know. You choose what happens to each one.

**In sound**, only while the voice changer is on: the default microphone becomes the virtual one.

**On the internet**, it talks to GitHub, to look for new versions, and to VB-Audio's site if you install or remove the
virtual microphone. It doesn't send your data. Details are in the [security policy](.github/SECURITY.md) (in Portuguese).

To undo everything, click **Voltar tudo ao que era** in Monster Mode and turn the voice changer off. The uninstaller offers
to do both. To remove the virtual microphone too, use the button at the end of the voice changer page before you uninstall.

## For developers

You need Rust and Node.js. `crates/core` has everything that isn't the window, and `app` has the window (Tauri and Svelte).

```bash
cargo test -p rodaleve-core
```

```bash
cd app && npm ci && npm test
```

The Windows installer comes out of this command, inside `app`:

```bash
npx tauri build
```

Outside GitHub Actions, set `GITHUB_REPOSITORY=NyxPjct/RodaLeve-App` before building, so the app knows where to look for
new versions.

More, in Portuguese: [how to help](.github/CONTRIBUTING.md), [how to test on a real PC](docs/teste.md) and
[what changed in each version](CHANGELOG.md).

License: [GPL-3.0 or later](LICENSE).
