# VI LMB

VI LMB is LarpMoreBetter v0.8.1 built from this source by the VI Launcher workflow
(`.github/workflows/build-vi-lmb.yml`). LarpMoreBetter is GPL-3.0-or-later, by the
larp-more-better contributors (https://github.com/larp-more-better/larp-more-better),
based on larp-frontier by CuddlyBlanket. See `CREDITS.md` and `LICENSE`.

Changes from upstream v0.8.1:

- The launcher never checks for updates online. The only download it can still make is the
  hash-pinned MFG-Unlocker 1.7.3, and only when the user asks for it.
- Shader cache under `%LOCALAPPDATA%\vi-lmb`, launcher state under `%LOCALAPPDATA%\VI-LMB`
  and its own window class, so VI LMB and an official LMB install never share or clean up
  each other's files.
- VI branding: window title, icon, file details, the header badge and the F10 title.

The vendor runtimes in the package (NVIDIA DLSS and Streamline, AMD FSR, Intel XeSS,
Direct3D 12 Agility SDK, SDL3) are downloaded from their publishers by
`scripts/get-runtimes.ps1` and checked against pinned SHA-256 hashes and signatures, and
against the hashes of the official LMB v0.8.1 release in `lmb/vi-lmb-vendor.sha256`.
