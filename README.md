# FoxyCompressor 4.0

**A focused desktop workspace for turning folders of mixed media into smaller, organized output.**

FoxyCompressor processes files locally. It converts images to WebP, converts video to H.264 MP4 through FFmpeg, and places audio, documents, and other files into 7z archives. It preserves relative folder structure and never edits the source tree.

FoxyCompressor is maintained by [VulpierreLabs](https://github.com/VulpierreLabs), which builds free software and tools for the benefit of sentient beings.

## Highlights

- **Safe by design:** source and destination must be separate; originals remain untouched.
- **One workflow:** desktop GUI and command-line engine share the same settings and output format.
- **Useful presets:** Quality, Balanced, and Compact profiles for images and video.
- **Predictable output:** categorized folders for converted media, plus `.7z` archives for other file types.
- **Flexible video support:** FFmpeg is optional; without it, videos are copied rather than discarded.
- **Local processing:** files are not uploaded to a service.

## Download for Linux

Linux x86_64 release archives are published on the [Releases page](../../releases). Extract the `.tar.gz`, keep the GUI, CLI, and `assets/` directory together, then run:

```bash
./foxycompressor-gui
```

The archive uses the host's system libraries and glibc. It is intended for modern x86_64 desktop Linux and is not an AppImage; compatibility with older distributions depends on their glibc and graphics stack. The GUI supports X11 or Wayland.

### Fedora

Install FFmpeg from RPM Fusion to enable video encoding:

```bash
sudo dnf install https://download1.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm
sudo dnf install ffmpeg
```

### Other distributions

Install FFmpeg with your package manager (for example, `sudo apt install ffmpeg` on Ubuntu/Debian or `sudo pacman -S ffmpeg` on Arch). If FFmpeg is not installed, video files are copied in their original format.

## Windows: build from source

**Prebuilt Windows releases are not provided.** Windows users can build the GUI and CLI locally:

1. Install Rust using [rustup](https://rustup.rs/) and choose the **MSVC** toolchain.
2. Install Visual Studio 2022 Build Tools (or Visual Studio) with the **Desktop development with C++** workload. This supplies the MSVC linker and Windows SDK Rust needs.
3. Download or clone this repository, open a terminal in its folder, and build:

   ```powershell
   cargo build --release --bins
   ```

4. Run `target\release\foxycompressor-gui.exe`. Keep `foxycompressor.exe` beside the GUI executable and keep the `assets` directory beside them.

### Install FFmpeg on Windows

Download a Windows FFmpeg build from the links on [ffmpeg.org/download.html](https://ffmpeg.org/download.html) (the Windows builds section links to reputable distributors). Extract the archive and either:

- copy `ffmpeg.exe` into `assets\` beside `foxycompressor.exe`, or
- add FFmpeg's `bin` directory to your Windows `PATH`.

Use a build that includes the `libx264` encoder for H.264 output. Verify installation in PowerShell with `ffmpeg -encoders` (or run `ffmpeg -version`).

## Build on Linux

Install Rust with [rustup](https://rustup.rs/) and the native GUI build dependencies for your distribution. Example Fedora packages:

```bash
sudo dnf install gcc pkgconf-pkg-config libX11-devel libXcursor-devel \
  libXrandr-devel libXi-devel libxkbcommon-devel wayland-devel mesa-libEGL-devel
```

Then build and run:

```bash
cargo build --locked --release --bins
./target/release/foxycompressor-gui
```

Create a portable archive for the current CPU architecture with:

```bash
./scripts/package-linux.sh
```

The archive is written to `dist/foxycompressor-linux-<architecture>.tar.gz`. FFmpeg is not bundled; install it separately or place its executable in `assets/`.

## Use the GUI

1. Choose a **Source folder** and a separate **Destination**. Browse buttons open your native folder picker; paths can also be pasted directly.
2. Choose an image and video profile. **Quality** preserves more detail, **Balanced** is the recommended starting point, and **Compact** prioritizes smaller output.
3. Open **Advanced settings** to adjust exact encoder quality, speed, optional bitrate target, archive strength, overwrite behavior, and video-copy mode.
4. Select **Start processing**. The activity panel shows progress and logs. Canceling stops the current run; output already completed remains available.

Output is organized into `Images/`, `Videos/`, and `.7z` files for `Audio`, `Documents`, and `Other`. Nested paths are preserved within each category.

## Command line

```bash
foxycompressor <source-folder> <destination-folder> [OPTIONS]
```

For a preview without writing output:

```bash
foxycompressor ./input ./output --dry-run
```

| Option | Default | Description |
| --- | --- | --- |
| `--image-quality <1-100>` | `84` | WebP quality; higher preserves more detail |
| `--video-crf <0-51>` | `24` | H.264 quality; lower preserves more detail |
| `--video-preset <PRESET>` | `medium` | Encoding speed/efficiency: `ultrafast` through `veryslow` |
| `--video-bitrate <VALUE>` | automatic | Optional bitrate target such as `2M`; CRF is used when omitted |
| `--archive-level <0-9>` | `6` | 7z LZMA2 strength; higher can use more time and memory |
| `--ffmpeg <PATH>` | auto-detect | Use a specific FFmpeg executable |
| `--copy-videos` | off | Keep video files unchanged |
| `--overwrite` | off | Replace files already in the destination |
| `--dry-run` | off | Print the planned file classification without writing output |

Quality profiles set image quality and video CRF/speed together. Advanced values override those defaults. H.264 encoding requires FFmpeg with `libx264`; if FFmpeg is missing or encoding fails, the original video is retained.

## Notes

- Back up important data and inspect the output before deleting originals.
- Already-compressed media and archives may not become smaller.
- Compression results depend on source files, settings, and hardware.

## AI transparency

AI tools assisted with development of this release, and the new fox mark in `assets/foxy-mark.png` was generated with an image-generation tool. The implementation, source, and build/test steps are available here for inspection and modification.

## License

FoxyCompressor is licensed under **GNU AGPL-3.0-only**; see [`LICENSE`](LICENSE). The AGPL is strong copyleft: modified versions that are conveyed, including as a network service, must make their corresponding source available under the license.

The AGPL still permits commercial use and resale. A “non-commercial” restriction would conflict with standard FOSS freedoms, so this project uses copyleft to keep improvements shareable rather than prohibiting commerce.

## Development checks

```bash
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo build --locked --release --bins
```
