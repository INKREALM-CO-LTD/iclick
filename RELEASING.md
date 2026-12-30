# Release guide

1. Set `version` in `Cargo.toml`, run `cargo build`, write the lines of the version in `CHANGELOG.md`.
2. Run the checks of `CONTRIBUTING.md`.
3. Commit, then `git tag -a v0.x.y -m "iClick 0.x.y"` and `git push origin main v0.x.y`.
4. GitHub Actions builds `iClick-portable-win64.zip` and `SHA256SUMS.txt` and puts them into a draft release. No file is built by hand.
5. Download the zip from the draft, compare the SHA-256, run `gh attestation verify iClick-portable-win64.zip -R INKREALM-CO-LTD/iclick` and start the program.
6. Publish the draft: `gh release edit v0.x.y --draft=false --latest`.

The file name has no version, so `releases/latest/download/iClick-portable-win64.zip` always gives the newest one.
