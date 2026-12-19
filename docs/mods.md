# Native mods in Mixed

Mixed loads native mods the way its base does: every `.dll` and `.asi` in
`<mixed-root>\mods`, `<exe-dir>\mods` and `%LOCALAPPDATA%\clancy\mods`, the
first of two with the same file name, none with `CLANCY_NO_MODS=1`.

The launcher's Mods page manages only mods already in those folders: list,
on/off per mod (off renames the file to `<name>.off`), a master switch,
shadowed and failed-to-load state from the last `play.log`, and loaded state
from the same log. Turning a mod on backs the saves up first
(`backups\saves-<stamp>`, last five kept); if the backup fails the mod stays
off. Mixed downloads a third-party mod only from its official source, under
its licence, at the player's click — Homestead below is the one case; no
official source and licence, no automatic install.

A mod runs its own code inside the game with your rights. Experimental and
release-candidate mods can write the save and refuse to save after changes;
test on a copy when the mod asks for it.

## Homestead (13 purchasable homes) — one switch, official download

Source and licence, checked 2026-12-19: the author's own project page,
seven/homestead on GTA HUB (https://git.gtahub.st/seven/homestead), release
0.2.0-rc.20. Its LICENSE.md (copyright svnvs) allows downloading Homestead
from that project and using it free of charge for one's own play; uploading,
mirroring or passing it on elsewhere needs written permission, so Mixed
never bundles or mirrors it. The guide's manual route is plain: extract
`Homestead-<version>.zip` into the launcher's `mods` folder so
`homestead.dll` and the `Homestead` folder sit directly in `mods`; launchers
that load native mods from a `mods` folder need nothing extra, and Homestead
checks the Xbox Series 1.0.2.1 game build itself.

The Mods page switch (`homestead.rs`) does exactly that: turning it on backs
the saves up first (backup fails, nothing downloads), fetches the ZIP and
`SHA256SUMS.txt` from the official release, refuses the install on a SHA-256
mismatch, and copies only `homestead.dll` + the `Homestead` folder into the
main mods folder (extra files already there — home packs, pictures — are
kept; the unsigned `Homestead.exe` setup is never downloaded or run).
Turning it off renames the DLL to `.off` and keeps the homes.

Compatibility is declared, not proven: the project lists LarpCity 1.3.1
NVIDIA, larp-more-better 0.6.2/0.6.3, Vodka 0.7.6/0.7.7, Vodka RDNA 1.4.1 and
VIctory Bogdy 2.5.0, tested on NVIDIA graphics; Mixed on AMD is not in that
list. It is a release candidate whose own note asks for a save backup, a test
on a copy, and a manual save after buying property or moving cash. The proof
is the player's screenshot/log on the Mixed folder, recorded here before any
claim of working.
