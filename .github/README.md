<!-- markdownlint-disable MD033 MD041 -->

<div align="center">
  <img width="96" src="../assets/header-logo.png" alt="mint-easy logo">
</div>

<div align="center">
  <strong>mint-easy</strong>
</div>

<p align="center">
  <em>Mod manager for Deep Rock Galactic.</em>
</p>

## About

mint-easy installs Deep Rock Galactic mods. It keeps everything the existing loaders do and puts a plainer (DRG-like) interface in front of it.

It builds on two projects. [mint](https://github.com/trumank/mint) by trumank, and [mint-notag](https://github.com/Strappazzon/drg-mint-notag). Most of what is new here is the interface, though there are fixes and changes underneath as well.

A few features (non-exhaustive):

- Thumbnails, author lines, tag filters and search in the mod list.
- A dark and a light color scheme.
- Compact or large rows, for reading the list comfortably on any screen.
- "Check mods" replaces the lint toggle list. It runs all ten checks at once and groups the results by mod.
- mod.io subscriptions can be imported in one step, replacing the copy-the-URLs workaround.
- Applying shows download and install progress, and skips mods it cannot fetch instead of stopping the whole run.
- Version pinning and per-mod notes sit in each row's info view.
- Mods added from disk are copied into the app's own folder, so the file they came from can be moved or deleted afterwards.
- A mod's own files can be written back out from the row menu, either as the `.pak` or unpacked into a folder.
- Settings can remove local copies that no profile uses any more.
- API requests are paced to stay inside mod.io's documented budget of 120 per minute.

## Preview

![The mint-easy mod list](../assets/screenshot.png)

## Install

Download the zip from the [Releases page](https://github.com/StarkillerHDX/mint-easy/releases/latest) and unpack it into a folder of its own, somewhere you can write to, then run `mint-easy.exe`. The app writes next to the exe, and a few mods need an extra library that it downloads into that folder by itself, which is why it wants a folder to itself rather than Program Files.

There is no installer and nothing is written to the registry.

## Using it

The first launch asks for the game folder, which it usually finds by itself, and optionally for a mod.io token.

Add mods by pasting a mod.io link, by dropping `.pak` or `.zip` files onto the window, or by importing your mod.io subscriptions. Nothing reaches the game until "Apply changes", which needs the game closed. The "?" button opens the help page.

If mods do not load, add `-disablemodding` to the game's Steam launch options and try again. It is normally unnecessary, because the hook turns the game's own mod manager off as the game starts, but that is the fallback when it does not, particularly after a game update.

## Removing it

Press "Uninstall all" first, which takes the mods back out of the game, then delete the folder you unpacked.

That leaves your profiles and the mods it downloaded behind, and the downloads can run to several hundred megabytes. They live outside the program folder, in `%APPDATA%\mint` and `%LOCALAPPDATA%\mint`, and the settings dialog has links that open both. Delete those two to remove every trace. If you came from mint-notag, the folders are named `drg-mod-integration` instead, because mint-easy keeps using the ones you already had.

## Compatibility

Windows and the Steam version of the game. The config and cache formats stay compatible with mint-notag, including the legacy `drg-mod-integration` directories, so an existing setup is picked up as it is.

## Building

See [BUILDING.md](../BUILDING.md).

## Support

This is a personal vibe-coded fork, shared in case it is useful to others. Bug reports and suggestions are welcome as issues.

## License

MIT, unchanged from both projects this builds on. See [LICENSE.txt](../LICENSE.txt).
