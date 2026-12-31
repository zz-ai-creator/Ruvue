# Ruvis development snapshot

This tree contains the Ruvis 0.2.6 development sources from commit `7c8d4a75e6aa5f80991c6ac7d02529fe141c7f53`. Windows builds ship the matching icudtl.dat beside each executable. Set RUVIS_ICU_PROFILE or RUVIS_ICU_LANGUAGES at build time to change the default zh-en data profile. Use separate output directories for different profiles. The snapshot README points to the upstream revision for documents and images outside the vendored source tree. See [the upstream license](ruvis/LICENSE).

The facade and the generated hosts use the same renderer. The [input manifest](../crates/ruvue-build/src/ruvis-snapshot.sha256) covers 243 files under `crates` and `vendor` and the workspace manifest. Keep their original line endings. The SHA-256 of the manifest is pinned in the build crate and verification configuration. Cargo resolves dependencies through the consuming workspace lockfile.

For a replacement, update the snapshot, inventory, capability profile, digests and locks together. Verify the resolved paths and generated hosts before integration. Registry publication requires a matching published renderer and a separate release review.
