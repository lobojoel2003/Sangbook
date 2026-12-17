# Releasing

1. Make sure `main` is green.
2. Pick the version (SemVer) and bump it everywhere:

   ```bash
   node scripts/version.mjs set 1.1.0
   ```

3. Move the **Unreleased** notes in `CHANGELOG.md` under a new
   `## [1.1.0] - YYYY-MM-DD` heading and update the compare links.
4. Refresh the lockfile and check:

   ```bash
   cargo check --workspace && node scripts/version.mjs check
   ```

5. Commit (`Release 1.1.0`), then tag and push:

   ```bash
   git tag -a v1.1.0 -m "Sangbook 1.1.0"
   ```

   ```bash
   git push origin main v1.1.0
   ```

The [release workflow](../.github/workflows/release.yml) then:

- checks that the tag matches the version and the changelog has an entry;
- builds installers for Windows (NSIS, MSI), macOS (Apple silicon and Intel,
  DMG) and Linux (AppImage, deb, rpm) with the run number as build number;
- builds the `sangbook` CLI for each platform and bundles the state rules;
- writes `SHA256SUMS.txt`, and publishes the release with the changelog
  section as its notes.

State rules corrections that need no code change can ship in a patch release
(`1.0.1`), or be sent to dealers directly as a file.
