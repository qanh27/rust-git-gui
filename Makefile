.PHONY: app dmg

# Universal, ad-hoc signed rust-git-gui.app in target/release/bundle/.
app:
	scripts/build-app.sh

# The app in a drag-to-Applications .dmg, with its SHA-256.
dmg: app
	scripts/build-dmg.sh
