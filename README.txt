mint-easy
Mod manager for Deep Rock Galactic

Thanks for trying it. This file is the short version, and the "?" button inside the app
opens a longer help page.


GETTING STARTED

1. Unzip this into a folder of its own, somewhere you can write to. Your Desktop or
   Documents is fine, Program Files is not. The app writes next to the exe, and a few
   mods need an extra library which it then downloads into that folder by itself.

2. Start mint-easy.exe. There is no installer and nothing is written to the registry.

3. A short setup dialog opens on the first launch. It normally finds Deep Rock
   Galactic by itself, so most people only have to press the button at the bottom.
   The mod.io token field is optional, and the dialog explains what it is for.

4. Add mods. Paste a mod.io link into the box near the top and press Enter, or drop
   .pak or .zip files onto the window, or press "Import my mods" to pull in
   everything your mod.io account is subscribed to. Files added from disk are copied
   into the app, so you do not have to keep them where they were.

5. Close the game if it is running, then press "Apply changes". Nothing reaches the
   game before you do this.

6. Start the game the way you normally do.


IF MODS DO NOT LOAD

"Check mods" runs all ten checks at once and groups the results by mod.

If they still do not load, add -disablemodding to the game's Steam launch options and
try again. That is normally unnecessary, because the app switches the game's own mod
manager off as the game starts, but it is the fallback when that does not take, which
is most likely right after a game update.

The "?" button opens the help page, which covers the rest.


REMOVING IT AGAIN

Press "Uninstall all" so the game goes back to being unmodded, then delete this folder.

That still leaves your profiles and the mods it downloaded, which can run to several
hundred megabytes. They are kept outside this folder, under %APPDATA%\mint and
%LOCALAPPDATA%\mint, or under drg-mod-integration in both places if you already used
mint or mint-notag before. The settings dialog has links that open them. Delete those
as well to remove every trace.


CREDITS

mint-easy is a fork of mint-notag by Strappazzon, which is itself a fork of mint by
trumank. Thanks to both for the work this is built on.

MIT licensed.
