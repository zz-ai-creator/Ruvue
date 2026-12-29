# Ruvis development snapshot

This tree contains the Ruvis 0.2.6 development sources used by the rendering optimization branch at `c2ee43ba`. They include the generic GPU API and use Skia with embedded ICU data. See [the upstream license](ruvis/LICENSE).

The facade and the generated hosts use the same renderer. The [input manifest](../crates/ruvue-build/src/ruvis-snapshot.sha256) covers 215 files under `crates` and `vendor` and the workspace manifest. Keep their original line endings. The SHA-256 of the manifest is pinned in the build crate and verification configuration. Cargo resolves dependencies through the consuming workspace lockfile.

For a replacement, update the snapshot, inventory, capability profile, digests and locks together. Verify the resolved paths and generated hosts before integration. Registry publication requires a matching published renderer and a separate release review.
