VI LMB
======

VI LMB is LarpMoreBetter 0.8.1 built from source for VI Launcher by Akash Gupta.
LarpMoreBetter is GPL-3.0-or-later by the larp-more-better contributors
(https://github.com/larp-more-better/larp-more-better), based on larp-frontier
by CuddlyBlanket. The source of this build is the lmb folder of
https://github.com/AkashCS12/Launcher.

SET UP WITH VI LAUNCHER
-----------------------
1. Extract this archive next to your VI Launcher folder, so the two folders sit
   side by side (for example D:\Games\VI-Launcher and D:\Games\VI-LMB).
2. In VI Launcher, open Settings -> Extras -> Game engine and turn on
   "Play with LarpMoreBetter". VI finds this folder and tells it where the game is.
3. Press Play. The first start builds this engine's shader cache once.

VI keeps game saves the same in both engines, and each engine keeps its own
shader cache and settings, so switching never compiles pipelines again.

You can also start larp-launcher.exe directly. Its settings are in lmb.toml in
this folder.

WHAT IS DIFFERENT FROM THE OFFICIAL BUILD
-----------------------------------------
- It never checks for updates online. VI Launcher delivers new builds. The only
  download left is the hash-pinned MFG-Unlocker, when you ask for it.
- Shader cache in %LOCALAPPDATA%\vi-lmb and launcher state in
  %LOCALAPPDATA%\VI-LMB, so it never shares or cleans up the files of an
  official LMB install.
- The runtimes in bin (NVIDIA DLSS and Streamline, AMD FSR, Intel XeSS,
  Direct3D 12 Agility SDK, SDL3) come from their publishers and match the
  official LMB 0.8.1 release byte for byte.

IN-GAME KEYS
------------
F10 settings, F9 FPS overlay, Ctrl+F12 local bug report zip in logs, F2 mouse.

Licenses: bin\legal\LICENSE.txt and bin\legal\THIRD-PARTY.txt.
Build details: bin\BUILD.txt. File hashes: bin\SHA256SUMS.txt.
