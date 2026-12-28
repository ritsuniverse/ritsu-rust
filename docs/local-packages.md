# Local desktop packages

Use the [release guide](../artifacts/README.md) for a shared update key and combined release preview. The commands below are standalone experiments.

These commands run locally. They do not create a tag, upload assets or publish a release.
The test workflow uses no GitHub Actions. GitHub Releases is the download source for installed versions.

## Windows host

Run PowerShell 7.2 or newer from the workspace. The version comes from Cargo.toml.
The Windows installer needs Rust MSVC, Visual Studio C++ build tools, the Windows SDK and .NET 10 with access to NuGet.

    ./tools/package-local.ps1 -Plan -Platform win-x64,win-arm64,linux-x64,linux-arm64,osx-x64,osx-arm64
    ./tools/package-local.ps1 -Platform win-x64

For win-arm64 on x64, install the ARM64 MSVC toolchain and aarch64-pc-windows-msvc Rust target first. The reader and package use the same target. Run final acceptance on an ARM64 PC.

## Linux

    ./tools/package-local.ps1 -Platform linux-x64 -Distribution Ubuntu-24.04

This runs the native Python builder inside the chosen WSL distribution. A normal Linux host can run python3 tools/package-native.py linux-x64 directly.
Use Rust stable, Python 3.11+, an OpenSSL CLI, .NET 10, Velopack CLI 1.3.39-g8d2844f, a C/C++ toolchain, pkg-config, ALSA development files and squashfs-tools.
The optional -LinuxTools argument points at the prepared WSL tool cache on this test machine.
Linux ARM64 needs an ARM64 host or the aarch64-unknown-linux-gnu Rust target, a GNU cross compiler and target ALSA development files. Set PKG_CONFIG_LIBDIR for that target during cross compilation.
Test audio, input, mounting and updating the AppImage on a desktop Linux machine.

## macOS

Use a Mac with Xcode tools, Rust stable, Python 3.11+, .NET 10, OpenSSL and the same vpk version.
Install the corresponding Rust targets for cross-architecture builds.

    python3 tools/package-native.py osx-arm64
    python3 tools/package-native.py osx-x64

Verify each package on matching hardware, including the Realm helper. Production distribution requires Apple signing and notarization.

## Release boundary

All packages built by the commands above are for local testing only. Windows test builds use the Windows user's existing CNG test key. The Python script creates a fresh disposable test key for each build. Those builds cannot be used to establish a production update chain. Make a separate first install with the production key. Keep private keys outside the repository and packages.

For future production versions, embed the same trusted public key in each client, then sign each channel's feed after the final package has been signed and hashed. The stable public release at ritsuniverse/ritsu-rust must include RitsuDesktop-<channel>.json, its .sig, and the matching RitsuDesktop-<version>-<channel>-full.nupkg alongside each end-user download. The versioned tag must be v<version>. Use distinct names for every architecture. Downloads come from the latest stable release and its matching tag. Do not mix test and production feeds.

The local transfer test covers the Windows package, its signed feed, a partial download and a damaged cache. It does not exercise a public GitHub release or a real user's installed profile.
