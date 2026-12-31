# Ruvis development snapshot

This tree contains the Ruvis 0.2.6 development sources from commit `06a2fa8d4d0a56470bb5976cff3fd01bf8c46bf6`. Windows builds ship the matching icudtl.dat beside each executable. Set RUVIS_ICU_PROFILE or RUVIS_ICU_LANGUAGES at build time to change the default zh-en data profile. Use separate output directories for different profiles. The snapshot README points to the upstream revision for documents and images outside the vendored source tree. See [the upstream license](ruvis/LICENSE).

The facade and the generated hosts use the same renderer. The [input manifest](../crates/ruvue-build/src/ruvis-snapshot.sha256) covers 243 files under `crates` and `vendor` and the workspace manifest. Keep their original line endings. The SHA-256 of the manifest is pinned in the build crate and verification configuration. Cargo resolves dependencies through the consuming workspace lockfile.

For a replacement, update the snapshot, inventory, capability profile, digests and locks together. Verify the resolved paths and generated hosts before integration. Registry publication requires a matching published renderer and a separate release review.
