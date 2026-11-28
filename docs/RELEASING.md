# Releasing

Releases are cut by a repository administrator from `dev` after all required CI checks (`format`, `lint`, `test`, `build-no-gui`, `sql-tests`, `deny`, `docs`, `smoke`) and CodeQL pass.

## Steps

1. Update `CHANGELOG.md` and workspace version in `Cargo.toml`, open a pull request to `dev`, and squash-merge once green.
2. Create and push an immutable signed release tag `vX.Y.Z` on the merged `dev` commit:
   ```bash
   git checkout dev
   git pull origin dev
   git tag -a v0.1.0 -m "Release v0.1.0"
   git push origin v0.1.0
   ```
3. `.github/workflows/release.yml` builds:
   - `logforge-siem-linux-x64.tar.gz`
   - `logforge-siem-macos-arm64.tar.gz`
   - `logforge-siem-windows-x64.exe`
   attaches a GitHub build provenance attestation (`actions/attest-build-provenance`) to each asset, and creates a draft release using `.github/release.yml`.
4. Review the draft release notes on GitHub and publish the release.
