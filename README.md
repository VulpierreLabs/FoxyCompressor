
# FoxyCompressor

> Hello, FoxyCompressor v3.0 beta. This version is a complete rewrite in Rust,
> focused on lower overhead, faster startup, safer file handling, and a more
> reliable foundation for future releases. Depending on the workload and
> hardware, it can provide up to 2x faster processing than the previous version.
> Actual results vary by file type, compression settings, and hardware.

<div align="center">
    <img src="https://github.com/user-attachments/assets/453b0588-e758-46c9-854b-097e497bb30d" alt="FoxyCompressor Logo">
</div>

FoxyCompressor is a Rust application for processing folders in batches. It
classifies files, preserves their relative folder structure, and writes
organized compressed output without modifying the input folder.

I originally created the software because I had **1.8 Terabytes of data** unsorted, huge,
and needed something to make the most of my space. If you are anything like me, you will
benefit hugely from using FoxyCompressor.

## Features

- Converts supported images to WebP, controllable via quality settings.
- Converts supported videos to H.264 MP4 using FFmpeg controllable with quality settings.
- Stores audio, documents, and other files in `.7z` archives.
- Organizes output into `Images`, `Videos`, `Audio`, `Documents`, and `Other`.
- Preserves relative paths inside category folders and archives.
- Includes both a command-line interface and a desktop GUI.
- Supports dry runs, overwrite control, compression settings, and video-copy mode.

## Installation

### Windows users

1. Open the project's [Releases](../../releases) page.
2. Download `foxycompressor.zip` from the latest release.
3. Unpack the ZIP file into a folder.
4. Run `foxycompressor-gui.exe`.

Keep the files together after unpacking. The ZIP contains both program
executables and the `assets` folder. FFmpeg is not bundled; install it separately
or add `ffmpeg.exe` to `assets` to enable video conversion.

### Linux

You can create a portable `tar.gz` containing the GUI and CLI with the steps
below. It is built for the current CPU architecture. Extract the archive and
run `foxycompressor-gui`; keep both executables together. The bundle does not
include FFmpeg: install it with your distribution's package manager to enable
video conversion. Without FFmpeg, videos are copied unchanged.

To build from source, install Rust/Cargo with [rustup.rs](https://rustup.rs/),
plus your distribution's C compiler, `pkg-config`, and X11/Wayland development
libraries. For example:

| Distribution family | Example packages |
| --- | --- |
| Debian/Ubuntu | `build-essential pkg-config libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxkbcommon-dev libwayland-dev libegl1-mesa-dev` |
| Fedora | `gcc pkgconf-pkg-config libX11-devel libXcursor-devel libXrandr-devel libXi-devel libxkbcommon-devel wayland-devel mesa-libEGL-devel` |
| Arch | `base-devel pkgconf libx11 libxcursor libxrandr libxi libxkbcommon wayland mesa` |

Package names can differ between releases. Build and run both programs with:

```bash
cargo build --release --bins
./target/release/foxycompressor-gui
```

To make a portable archive after building:

```bash
./scripts/package-linux.sh
```

The archive contains both executables and the `assets` folder, and is written to
`dist/foxycompressor-linux-<architecture>.tar.gz`.
Linux executables use the system C runtime and graphics stack; a bundle built
on one Linux system is not guaranteed to run on older systems with an older
glibc. The GUI requires a supported X11 or Wayland desktop session. This is a
portable bundle, not a fully self-contained AppImage.

## GUI Usage

1. Choose the source folder. The source folder is never modified.
2. Choose a destination folder for the processed output.
3. Select image and video compression profiles, or open the advanced controls.
4. Click **Start compression**.

The GUI launches the CLI beside it, so `foxycompressor.exe` must remain beside
`foxycompressor-gui.exe` on Windows and both Linux executables must remain
together. For video conversion, `ffmpeg.exe` can be in the bundled `assets`
folder or on `PATH` on Windows. On Linux, install `ffmpeg` through the system
package manager or place the executable in the bundled `assets` folder.

## CLI Usage

Run the CLI with an input folder and a different output folder:

```bash
cargo run --release -- <input-folder> <output-folder>
```

The input folder is left untouched. Images are converted to lossy WebP at
quality 80 by default. Videos are converted to H.264 MP4 with FFmpeg using CRF
28 and the `slow` preset by default. Audio, documents, and other files are
stored in `.7z` archives using LZMA2. Already-compressed formats such as MP3
and AAC may not become smaller.

### CLI options

```text
--dry-run                 Show the classification plan without writing files
--image-quality <1-100>   WebP quality (default: 80)
--video-crf <0-51>        H.264 visual quality; lower preserves more detail
--video-bitrate <value>   Video bitrate cap, for example 500k or 2M
--video-preset <value>    FFmpeg speed/efficiency preset (default: slow)
--archive-level <0-9>     7z LZMA2 strength; higher is smaller but slower
--ffmpeg <path>           Path to a specific FFmpeg executable
--copy-videos             Keep videos unchanged instead of converting them
--overwrite               Replace existing output files
```

If FFmpeg is unavailable, video files are copied unchanged and a warning is
shown.

## Building

Build both binaries in release mode:

```bash
cargo build --release --bins
```

The resulting files are:

```text
target/release/foxycompressor
target/release/foxycompressor-gui
```

## Roadmap

FoxyCompressor is still in beta. Planned work includes improved compression
controls, additional file formats, UI improvements, and a future companion
organization tool.

## Disclaimer

This is beta software. Back up important files before processing them and
verify the output before deleting any originals.

## Contributing

Bug reports, testing feedback, and code contributions are welcome.

## License

FoxyCompressor is licensed under the AGPL-3.0 license.
```
