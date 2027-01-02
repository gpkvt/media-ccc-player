# Run `make` to list the targets.

GRADLE := cd android && ./gradlew
# Build for some processor types only, e.g. make android-install ABIS=arm64-v8a
GRADLE_FLAGS := $(if $(ABIS),-Pabis=$(ABIS))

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
