# Native mods in Mixed

Mixed loads native mods the way its base does: every `.dll` and `.asi` in
`<mixed-root>\mods`, `<exe-dir>\mods` and `%LOCALAPPDATA%\clancy\mods`, the
first of two with the same file name, none with `CLANCY_NO_MODS=1`.

The launcher's Mods page manages only mods already in those folders: list,
on/off per mod (off renames the file to `<name>.off`), a master switch,
shadowed and failed-to-load state from the last `play.log`, and loaded state
from the same log. Turning a mod on backs the saves up first
(`backups\saves-<stamp>`, last five kept); if the backup fails the mod stays
off. Mixed does not download or install third-party mods: no official source
and licence, no automatic install.

A mod runs its own code inside the game with your rights. Experimental and
release-candidate mods can write the save and refuse to save after changes;
test on a copy when the mod asks for it.

## Homestead (13 purchasable homes) — compatibility declared, not proven

The Homestead mod (LibertyCity file 250348, published 2026-12-18) declares
support for stock LarpCity 1.3.1 NVIDIA, larp-more-better 0.6.2 Universal and
Vodka 0.7.6 on the Xbox Series 1.0.2.1 game build; ViceHook is optional. It
is not a plain `.asi` drop-in: it ships its own unsigned setup app
(`Homestead.exe`, WebView2) that detects those launchers by their folders and
executables, starts with the game, and is a release candidate whose own note
says to back up the save folder and test on a copy first.

Mixed is not in that supported list, and its layout (`bin\clancy.exe`, data
folder) is none of the three the setup looks for, so the installer is
expected not to recognise it. The engine side is the same larp-family native
mod loader, so a mod file placed in `mods\` would load — but Homestead's
pause-menu integration, save writing and startup are its setup's, unproven
here. Do not point its setup at the Mixed folder expecting support; if it is
ever tested, it is on a copy of the saves, with native mods enabled, and the
result recorded here before any claim.

The Mods page detects Homestead where it already is (`mods::homestead`,
read-only): a Homestead mod file (`.asi`/`.dll`, on or `.off`) in the mods
folders gets the same switch as any mod, with the saves backed up before
it is turned on (no backup, it stays off); a lone `Homestead.exe` in the
launcher folder, `bin` or the mods folders is reported with a declared
state and no switch — Mixed never runs the setup, never downloads or
installs Homestead, and offers a save-backup button either way.
