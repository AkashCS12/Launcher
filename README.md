# VI Launcher mod library

Mods that VI Launcher installs from here with one click. Each file is the author's original
release, unchanged, and the launcher checks its size and SHA-256 before installing.

| Mod | Version | Licence | File | SHA-256 |
|---|---|---|---|---|
| Kerosene (ACDevkit, github.com/ACDevkit/Kerosene) | 0.14.5-alpha | MIT | `kerosene/Kerosene-0.14.5-alpha-larp.zip` | `499cdbd3e5a0d3d32eba5689a3531c4bdc996dbf641d42320f0de3c4d23463ea` |

Only mods whose licence allows redistribution are kept here. The launcher installs the others
from the ZIP you download from their author.

## catalog.json

The mod list VI Launcher shows under Mods → Mod library. "Check for new mods" fetches this file and uses it when its `revision` is higher than the list built into the launcher. Every entry pins one ZIP by size and SHA-256.
