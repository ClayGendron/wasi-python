# Android in the release

- **Status:** placeholder, 2026-12-13. Nothing here is run yet.
- **Owner:** Clay Gendron
- **Blocks:** whether the wasiverse release carries Android host packages ([the plan](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md), R10 and milestone W3). Nothing else waits on it.
- **Stands on:** the owner's ruling of 2026-12-13: every platform wasmtime-py covers, Android among them "if it can be done reliably and efficiently in CI/CD" ([decisions.md](../decisions.md)). wasmtime-py 51.0.0 ships wheels for `android_26_arm64_v8a` and `android_26_x86_64` (READ, PyPI's file list for `wasmtime`, 2026-12-13). wasi-python has never been tested on Android.

## The question

Can the release build, test and attest Android packages on both architectures, on runners the project already has, without a step that fails for reasons other than the code?

## The experiment

1. Build the Rust core and the Python binding for `aarch64-linux-android` and `x86_64-linux-android`. Record what the build needs.
2. Run the core's own checks on an x86-64 Android emulator in a CI job, ten times. Record how many pass and how long each takes.
3. Find whether any runner the project can use runs arm64 Android, by emulator or device. If none does, arm64 can be built but not tested.
4. Load a module compiled for Linux on Android. Wasmtime matches a module by architecture and operating system (READ, `wasmtime-51.0.1/src/engine/serialization.rs:213-233`); whether an Android triple reads as Linux decides if Android needs compiled sets of its own.

## What would answer it

Android is in when both architectures pass the core's checks in CI ten times out of ten and add no more than one job to a release. It is out, and stated as untested in the documentation, when arm64 cannot be tested or the emulator job fails for its own reasons. Either answer is recorded in `decisions.md` by the owner.
