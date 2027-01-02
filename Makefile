# Run `make` to list the targets.

GRADLE := cd android && ./gradlew
# Build for some processor types only, e.g. make android-install ABIS=arm64-v8a
GRADLE_FLAGS := $(if $(ABIS),-Pabis=$(ABIS))

# Where `make install` puts the GTK app.
PREFIX ?= $(HOME)/.local
BINDIR := $(PREFIX)/bin
DATADIR := $(PREFIX)/share
APP_ID := org.gpkvt.RssFeedVideoPlayer
APP := $(BINDIR)/rss-feed-video-player
# Install the checkout as it is, without a pull: make install UPDATE=0
UPDATE ?= 1

.DEFAULT_GOAL := help

.PHONY: help
help: ## List the targets
	@awk -F ':.*## ' '/^[a-z-]+:.*## / { printf "%-18s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

.PHONY: run
run: ## Run the GTK app
	cargo run --locked --package player-gtk

.PHONY: build
build: ## Build all crates in release mode
	cargo build --workspace --release --locked

.PHONY: install
install: ## Pull, build, install and restart the GTK app
	@if [ -t 1 ]; then clear || true; fi
	@if [ "$(UPDATE)" = 1 ]; then git pull --ff-only; fi
	$(MAKE) install-current
	@$(MAKE) --no-print-directory restart

.PHONY: install-current
install-current: ## Build and install the GTK app without a pull or restart
	cargo build --release --locked --package player-gtk
	install -Dm755 target/release/player-gtk "$(APP)"
	install -d "$(DATADIR)/applications"
	sed 's|^Exec=.*|Exec="$(APP)"|' packaging/linux/$(APP_ID).desktop > "$(DATADIR)/applications/$(APP_ID).desktop"
	install -Dm644 android/app/src/main/res/drawable-nodpi/icon.png "$(DATADIR)/icons/hicolor/512x512/apps/$(APP_ID).png"

# Linux cuts process names to 15 characters. The app has a single instance, so
# the old one must be gone before the new one starts.
.PHONY: restart
restart: ## Restart the installed GTK app if it is running
	@running() { pgrep -u "$$(id -u)" -x rss-feed-video-; }; \
	pids=$$(running) || { echo "The app is not running."; exit 0; }; \
	kill $$pids; n=0; \
	while running >/dev/null; do \
		n=$$((n + 1)); [ "$$n" -lt 100 ] || { echo "The app did not quit; restart it yourself." >&2; exit 1; }; sleep 0.1; \
	done; \
	echo "Restarting the app..."; \
	setsid -f "$(APP)" >/dev/null 2>&1 </dev/null

.PHONY: uninstall
uninstall: ## Remove the installed GTK app, but keep its data
	rm -f "$(APP)" "$(DATADIR)/applications/$(APP_ID).desktop" "$(DATADIR)/icons/hicolor/512x512/apps/$(APP_ID).png"

.PHONY: deb
deb: ## Build a Debian package of the GTK app (needs cargo-deb)
	cargo deb --locked --package player-gtk

.PHONY: fmt
fmt: ## Format the Rust code
	cargo fmt --all

.PHONY: lint
lint: ## Check the format and run Clippy
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --locked -- -D warnings

.PHONY: test
test: ## Run the Rust tests
	cargo test --workspace --locked

.PHONY: check
check: lint test ## Run all Rust checks

.PHONY: android-check
android-check: ## Run the tests and lint of the Android TV app
	$(GRADLE) $(GRADLE_FLAGS) :app:testDebugUnitTest :app:lintDebug

.PHONY: android-build
android-build: ## Build a debug APK of the Android TV app
	$(GRADLE) $(GRADLE_FLAGS) :app:assembleDebug

.PHONY: android-release
android-release: ## Build a release APK, see android/README.md for its signature
	$(GRADLE) $(GRADLE_FLAGS) --no-configuration-cache :app:assembleRelease

.PHONY: android-install
android-install: ## Install the Android TV app on the connected device
	$(GRADLE) $(GRADLE_FLAGS) :app:installDebug

.PHONY: clean
clean: ## Delete all build output
	cargo clean
	rm -rf android/build android/app/build
