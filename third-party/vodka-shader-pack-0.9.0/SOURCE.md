# VODKA 0.9.0 shader pack

`shader-replace/` is copied unchanged from the official VODKA v0.9.0 Windows release
(`vodka-win64.zip`, build `e71f45ab581e-20261222045308`), GPL-3.0-or-later, by skuza and
contributors. It is compiled from `shaders/replace` at tag v0.9.0 and uses the 9-bit
wide-tile lighting format, so it only pairs with a VI.exe built from v0.9.0 or newer.

VI Launcher ships these files instead of compiling them again, because a different DXC
version produces different DXIL, and the launcher's shader check expects this exact pack
(`SHADER_PACK_SHA256` in `launcher/src-tauri/src/pcsetup.rs`).

Replace this folder with the official pack of the matching release when the runtime moves
to a newer VODKA version.
