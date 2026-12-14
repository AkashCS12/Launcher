# Source provenance

This repository is an unmodified copy of VODKA v0.7.1 from https://github.com/skuza-oss/vodka
(tag `v0.7.1`, commit `0585b4086b34ce767e0e2e16274ddab240ceba9a`), licensed GPL-3.0-or-later.

Changes from upstream:

- Upstream GitHub workflows removed (PR checks and issue bots).
- Added `.github/workflows/build-from-source.yml`, a manual Windows build that uploads the portable zip as an artifact.
- Added this file.

To verify the source matches upstream, diff against the tag:

    git clone https://github.com/skuza-oss/vodka && cd vodka && git checkout v0.7.1
