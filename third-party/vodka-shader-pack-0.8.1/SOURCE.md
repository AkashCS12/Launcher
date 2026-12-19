# VODKA 0.8.1 shader pack

`shader-replace/` is copied unchanged from the official VODKA v0.8.1 Windows release
(`vodka-win64.zip`, build `da4549a76632-20261219050901`), GPL-3.0-or-later, by skuza and
contributors. It is compiled from `shaders/replace` at tag v0.8.1 and is identical to the
v0.8.0 pack (the 0.8.1 release changed only the launcher).

VI Launcher ships these files instead of compiling them again, because a different DXC
version produces different DXIL, and the launcher's shader check expects this exact pack
(`SHADER_PACK_SHA256` in `launcher/src-tauri/src/pcsetup.rs`).

Replace this folder with the official pack of the matching release when the runtime moves
to a newer VODKA version.
