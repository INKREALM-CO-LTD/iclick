# Release guide

1. Set `version` in `Cargo.toml`, write the changes in `CHANGELOG.md` and `.github/RELEASE_NOTES.md`.
2. `powershell -ExecutionPolicy Bypass -File scripts/release.ps1` checks, builds and packs.
3. Commit, push `main`, then run it again with `-Publish`. It makes the tag and the release.
