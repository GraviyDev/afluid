# ASCII Fluid — Rust + Ratatui

A terminal fluid simulation inspired by Yusuke Endoh's `2012/endoh1` IOCCC entry.
It reads a text file as an initial particle arrangement and animates the result in a Ratatui TUI.

## Requirements

- Rust 1.88 or newer
- A terminal that supports Unicode block characters and 256/true color

## Run

```bash
# Built-in water-column demo
cargo run --release

# Use any text file as the initial particle arrangement
cargo run --release -- path/to/file.txt

# Feed source code directly
cargo run --release -- src/main.rs

# Or read the layout from stdin
cat src/main.rs | cargo run --release -- -
```

Every non-whitespace character becomes a movable particle. The character `#` becomes a fixed wall particle. This means you can make a floor, bowl, column, or other container simply by drawing it with `#` characters in the input file.

## Controls

| Key | Action |
|---|---|
| `Space` / `P` | Pause or resume |
| `N` | Advance one frame while paused |
| `R` | Reset to the original input |
| `+` / `-` | Increase / decrease gravity |
| `[` / `]` | Decrease / increase pressure |
| `,` / `.` | Decrease / increase viscosity |
| `Q` / `Esc` | Quit |

## How it works

The simulation follows the readable structure of Endoh's de-obfuscated IOCCC program:

1. **Density:** each particle estimates local density from nearby particles using a compact-support kernel.
2. **Forces:** gravity acts downwards; pressure creates short-range resistance and keeps the fluid cohesive; viscosity couples neighboring velocities.
3. **Integration:** velocity and then position are updated. Wall particles (`#`) are not integrated, so they remain fixed.

There is intentionally no special `if particle_y >= floor_y` rule. The floor is simply a row of fixed wall particles. Nearby fluid particles feel their pressure/viscosity interaction, while the wall particles themselves never move.

For performance, a spatial hash groups particles into neighborhood bins; this avoids the full O(n²) all-pairs scan for large source files. Rendering splats each particle into a 2×2 sub-cell mask and maps that mask to Unicode block glyphs, producing a smooth ASCII/Unicode liquid contour.

This is a readable, interactive Rust adaptation of the approach, not a line-by-line translation of the intentionally obfuscated C source. The wall-particle idea, density/pressure/viscosity/gravity model, and text-as-particles input are preserved; a modest velocity cap is added for stability with arbitrary inputs.

## Reference

- Original IOCCC entry: <https://www.ioccc.org/2012/endoh1/>
- De-obfuscated C source: <https://github.com/ioccc-src/winner/blob/master/2012/endoh1/endoh1.alt2.c>
- Ratatui documentation: <https://docs.rs/ratatui/latest/ratatui/>
