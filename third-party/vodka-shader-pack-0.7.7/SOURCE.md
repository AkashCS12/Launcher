# VODKA 0.7.7 shader pack

`shader-replace/` is copied unchanged from the official VODKA v0.7.7 Windows release
(`vodka-win64.zip`, build `6a4f304a73eb-20261217013752`), GPL-3.0-or-later, by skuza and
contributors. It is compiled from `shaders/replace` at tag v0.7.7. Compared with v0.7.6 it adds
`6f225b641c5b0708.compute.dxil` (tiled local-light volumetrics); every other file is unchanged.

VI Launcher ships these files instead of compiling them again, because a different DXC
version produces different DXIL, and the launcher's shader check expects this exact pack
(`SHADER_PACK_SHA256` in `launcher/src-tauri/src/pcsetup.rs`).

Replace this folder with the official pack of the matching release when the runtime moves
to a newer VODKA version.
