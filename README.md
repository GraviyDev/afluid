# afluid

[English](README.md) | [Русский](README.ru.md)

![Rust](https://img.shields.io/badge/Rust-1.88%2B-orange?logo=rust&logoColor=white)
![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-informational)
![License](https://img.shields.io/badge/license-MIT-blue)

**afluid** is a terminal fluid simulation inspired by Yusuke Endoh's
[`2012/endoh1`](https://www.ioccc.org/2012/endoh1/) IOCCC entry. It reads a text
file as an initial particle arrangement and animates the result in a Ratatui TUI.

## Features

- Text-as-particles input: every non-whitespace character becomes a particle.
- Fixed walls: `#` characters stay in place and form floors, bowls, funnels, and
  other containers.
- SPH-style physics: density, pressure, gravity, and viscosity modeled after the
  original IOCCC entry.
- ASCII contour rendering using Endoh's 16-character Marching-squares-like
  glyph table.
- In-app file browser: load another layout without restarting or recompiling.
- Adjustable gravity, pressure, and viscosity while the simulation is running.

## Requirements

- Rust 1.88 or newer
- A terminal that supports Unicode box-drawing characters and 256/true color

## Installation

### One-command install

Linux / macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/GraviyDev/afluid/main/install.sh | bash
```

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/GraviyDev/afluid/main/install.ps1 | iex
```

The installer detects your OS and CPU architecture, downloads the matching
archive from the latest GitHub Release, verifies its SHA-256 checksum, and
installs `afluid` to `~/.local/bin` (`%LOCALAPPDATA%\Programs\afluid` on
Windows). Set `VERSION=v0.1.0` to install a specific release, or `INSTALL_DIR=...`
to change the install location.

### npm

Install globally from npm:

```bash
npm install -g afluid
```

Or directly from the GitHub repository if the npm package is not published yet:

```bash
npm install -g https://github.com/GraviyDev/afluid/archive/refs/heads/main.tar.gz
```

The npm package installs a small Node.js launcher and downloads the matching
binary for your OS and CPU architecture from GitHub Releases during `postinstall`
(or on first run if install scripts are disabled). Uninstall with:

```bash
npm uninstall -g afluid
```

### Uninstall (curl / PowerShell installer)

Linux / macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/GraviyDev/afluid/main/install.sh | bash -s -- --uninstall
```

Windows (PowerShell):

```powershell
$env:UNINSTALL = '1'; irm https://raw.githubusercontent.com/GraviyDev/afluid/main/install.ps1 | iex
```

The uninstaller removes the installed binary, and on Windows also removes the
install directory from the user `PATH`. If you installed to a custom directory,
pass the same `INSTALL_DIR=...` when uninstalling.

### Manual download

Download the archive for your OS and CPU architecture from the
[Releases](https://github.com/GraviyDev/afluid/releases) page:

| OS | Intel / x86_64 | Apple Silicon / ARM64 |
|---|---|---|
| Linux | `afluid-<version>-linux-x86_64.tar.gz` | `afluid-<version>-linux-aarch64.tar.gz` |
| macOS | `afluid-<version>-macos-x86_64.tar.gz` | `afluid-<version>-macos-aarch64.tar.gz` |
| Windows | `afluid-<version>-windows-x86_64.zip` | `afluid-<version>-windows-aarch64.zip` |

Unpack the archive, put the `afluid` binary (`afluid.exe` on Windows) somewhere in
your `PATH`, and run it. `SHA256SUMS.txt` contains checksums for all release
assets.

### Build from source

Build and install the `afluid` binary from the repository root:

```bash
cargo install --path .
```

Or run it directly with Cargo:

```bash
# Built-in water-column demo
cargo run --release

# Use any text file as the initial particle arrangement
cargo run --release -- path/to/file.txt

# Feed source code directly
cargo run --release -- src/main.rs

# Read the layout from stdin
cat src/main.rs | cargo run --release -- -
```

Once installed, the same commands use the shorter `afluid` binary:

```bash
afluid
afluid path/to/file.txt
afluid -
```

Every non-whitespace character becomes a movable particle. The character `#`
becomes a fixed wall particle, so you can draw a floor, bowl, column, or other
container directly in the input file.

## Examples

The `examples/` directory contains ready-to-load layouts:

| File | Description |
|---|---|
| `examples/column.txt` | Water column collapse (built-in demo) |
| `examples/bowl.txt` | Layered liquid made of `~ o O @ * + = . :` characters |
| `examples/funnel.txt` | Upper chamber draining through a narrow neck into a lower tank |
| `examples/logo.txt` | The word `FLOW` built from `@`, `*`, `o`, and `+` characters |
| `examples/rain.txt` | A `& % @` cloud dropping `' , . : ;` rain into a pool |
| `examples/sieve.txt` | Liquid flowing through holes in a divider wall |

Load one from the command line:

```bash
cargo run --release -- examples/bowl.txt
# or, after cargo install --path .
afluid examples/bowl.txt
```

You can also start the program and press `F` to choose a file from the in-app
browser.

## Controls

| Key | Action |
|---|---|
| `Space` / `P` | Pause or resume |
| `N` | Advance one frame while paused |
| `R` | Reset to the original input |
| `F` / `L` / `O` | Open the in-app file browser |
| `+` / `-` | Increase / decrease gravity |
| `[` / `]` | Decrease / increase pressure |
| `,` / `.` | Decrease / increase viscosity |
| `Q` / `Esc` | Quit |

## In-app file browser

Press `F`, `L`, or `O` while the simulation is running to open the file browser.
You can browse directories and load another text file without restarting or
recompiling the program.

| Key | Action |
|---|---|
| `↑` / `↓` or `K` / `J` | Move selection |
| `PgUp` / `PgDn` | Move by a page |
| `Home` / `End` (or `g` / `G`) | Jump to first / last entry |
| `Enter`, `→`, or `L` | Open directory or load selected file |
| `Backspace`, `←`, or `H` | Go to parent directory |
| `Esc`, `Q`, `F`, or `O` | Close the file browser |

After loading a file, the simulation is recreated from its character layout using
the current terminal size and force settings. Press `R` at any time to reset the
simulation to the currently loaded file.

## How it works

The simulation follows the readable structure of Endoh's de-obfuscated IOCCC
program:

1. **Density:** each particle estimates local density from nearby particles using
   a compact-support kernel.
2. **Forces:** gravity acts downwards; pressure creates short-range resistance and
   keeps the fluid cohesive; viscosity couples neighboring velocities.
3. **Integration:** velocity and then position are updated. Wall particles (`#`)
   are not integrated, so they remain fixed.

There is intentionally no special `if particle_y >= floor_y` rule. A floor is
simply a row of fixed wall particles: nearby fluid particles feel their pressure
and viscosity interaction, while the wall particles themselves never move.

For performance, a spatial hash groups particles into neighborhood bins, avoiding
a full O(n²) all-pairs scan for large source files.

Rendering follows the original Marching-squares-like approach. Fluid particles
mark the four surrounding cells with corner bits, and each cell is drawn using
the original 16-character ASCII glyph table:

```text
' ` - . | / , \ _ #
```

Walls are drawn directly as `#` cells. Fluid glyphs are all cyan; wall cells are
yellow and bold, so the two are easy to tell apart.

This is a readable, interactive Rust adaptation of the approach, not a line-by-line
translation of the intentionally obfuscated C source. The wall-particle idea,
density/pressure/viscosity/gravity model, and text-as-particles input are
preserved; a modest velocity cap is added for stability with arbitrary inputs.

## References

- [Original IOCCC entry](https://www.ioccc.org/2012/endoh1/)
- [De-obfuscated C source](https://github.com/ioccc-src/winner/blob/master/2012/endoh1/endoh1.alt2.c)
- [Ratatui documentation](https://docs.rs/ratatui/latest/ratatui/)

## License

MIT — see [LICENSE](LICENSE).
