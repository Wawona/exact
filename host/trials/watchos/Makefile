# Run from the checkout root with make -f host/trials/watchos/Makefile.
src := host/trials/watchos
out := target/watch-trial
app := $(out)/ExactWatchKit.app
target := aarch64-apple-watchos-sim
entry ?= $(src)/Counter.contract
driver := -I $(out) -import-objc-header apple/include/Session.h $(out)/Scene.swift $(src)/WatchDriver.swift
CARGO ?= cargo
WATCH_BUILD_STD ?= -Zbuild-std=std,panic_abort
export CARGO_TARGET_DIR := target
export RUSTFLAGS := $(strip $(RUSTFLAGS) --cfg exact_native)

.PHONY: test prepare simulator run

define copy_scene
import json, pathlib, shutil
with open("$(out)/build.jsonl") as build:
    scene, = (pathlib.Path(row["out_dir"]) for row in map(json.loads, build)
              if row["reason"] == "build-script-executed" and "#exact-scene@" in row["package_id"])
for ext in ("h", "swift"):
    shutil.copy(scene / ("Scene-native." + ext), pathlib.Path("$(out)") / ("Scene." + ext))
endef
export copy_scene

test: prepare
	target/debug/contract build $(src)/Counter.contract -o $(out)/counter.plan
	target/debug/contract build $(src)/Styled.contract -o $(out)/styled.plan
	swiftc $(driver) $(src)/Conformance.swift target/debug/libexact_apple_session.a -o $(out)/check
	$(out)/check $(out)/counter.plan $(out)/styled.plan

prepare:
	mkdir -p $(out)
	$(CARGO) build --locked -p contract
	$(CARGO) rustc --locked -p exact-apple-session --lib --crate-type staticlib --message-format=json-render-diagnostics > $(out)/build.jsonl
	python3 -c "$$copy_scene"

# Separate the build-std cache so it cannot invalidate the host compiler's proc macros.
simulator: prepare
	mkdir -p $(app)
	target/debug/contract build "$(entry)" -o $(out)/watch.plan
	cp $(out)/watch.plan $(app)/watch.plan
	WATCHOS_DEPLOYMENT_TARGET=26.0 RUSTC_BOOTSTRAP=1 $(CARGO) rustc --locked --lib --crate-type staticlib \
		$(WATCH_BUILD_STD) --target-dir $(out)/rust --target $(target) -p exact-apple-session
	xcrun --sdk watchsimulator swiftc -target arm64-apple-watchos26.0-simulator \
		-module-name ExactWatchKit $(driver) $(src)/WatchKitApp.swift \
		$(out)/rust/$(target)/debug/libexact_apple_session.a -framework WatchKit -o $(app)/ExactWatchKit
	xcrun --sdk watchsimulator ibtool --compile $(out)/WatchKit.storyboardc $(src)/WatchKit.storyboard --target-device watch --minimum-deployment-target 26.0
	cp $(out)/WatchKit.storyboardc/Interface.plist $(app)/Interface.plist
	cp $(src)/WatchKitInfo.plist $(app)/Info.plist
	xcrun strip -S $(app)/ExactWatchKit
	codesign --force --sign - $(app)
	codesign --verify $(app)

run: simulator
	xcrun simctl install "$(device)" $(app)
	xcrun simctl launch --terminate-running-process "$(device)" dev.exact.trial.watchkitnative
