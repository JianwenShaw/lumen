# Text Rendering Sharpness (Windows + Skia)

Date: 2026-01-11

This note documents a real-world “text looks blurry / smudged” regression that appeared after adding the tabstrip UI, and the fixes applied in Lumen.

## Symptoms

- The tabstrip labels looked fine.
- Body text below the tabstrip (e.g. “Lumen Terminal …”) looked like it was **outlined** or **bleeding/smudging**.
- Some other strings (e.g. text drawn after certain filled shapes) looked more normal.

This pattern is an important clue: it often means **render-state leakage** (a previous draw changed shared state, and later text inherits it).

## Root Cause: shared `Paint` state leaked from line drawing into text

Both CPU and GPU Skia renderers keep a shared `Paint` instance and reuse it across all draw calls.

The tabstrip close button draws an “X” using lines, which sets:

- `PaintStyle::Stroke`
- `stroke_width`

Then, the body text was rendered immediately after tabstrip, and `draw_text_with_fallback()` only changed the paint color; it did **not** reset `PaintStyle` back to `Fill`.

Result: the first body text draw was rendered with `Stroke` style, visually appearing like “outlined / fat / smudged”.

### Fix

Force text draws to always use fill style:

- `crates/lumen-renderer-skia/src/windows_gpu.rs`
  - `WindowsGpuRenderer::draw_text_with_fallback()` now calls `self.paint.set_style(PaintStyle::Fill)`.
- `crates/lumen-renderer-skia/src/cpu.rs`
  - `CpuRenderer::draw_text_with_fallback()` does the same.

This makes text rendering independent of what previous primitives did.

## Secondary Factors (HiDPI): half-pixel baselines

On fractional DPI scales (e.g. 125%), some UI heights become non-integers in physical pixels.

Example:

- `TABSTRIP_HEIGHT = 34.0` logical
- at 125% => `34 * 1.25 = 42.5 px`

If layout stacks such values, text baselines can land on `*.5` pixels, and rasterization can look softer.

### Fix

Snap key UI heights/offsets to integer physical pixels:

- `crates/lumen-ui/src/titlebar.rs`: `titlebar_height()` returns `round()`.
- `crates/lumen-ui/src/tabstrip.rs`: `tabstrip_height()` returns `round()`; tab text baseline is rounded.
- `crates/lumen/src/main.rs`: major content offsets and demo text coordinates are rounded.

This reduces accidental half-pixel alignment artifacts.

## Secondary Factors (Compositor): swapchain scaling

If the swapchain buffer size and the window client area ever mismatch, and the swapchain is configured to scale, the compositor can resample the whole frame.

### Fix

Disable swapchain scaling:

- `crates/lumen-renderer-skia/src/windows_gpu.rs`: `DXGI_SWAP_CHAIN_DESC1.Scaling = DXGI_SCALING_NONE`.

This helps avoid global blur from stretch-scaling.

## Notes on Skia text quality knobs

We also enabled more explicit font settings where supported by `skia-safe 0.91.1`:

- `Font::set_edging(Edging::SubpixelAntiAlias)`
- `Font::set_hinting(FontHinting::Full)`

These can help with sharpness depending on font size and background opacity. (On transparent windows, LCD/subpixel techniques may be reduced by the compositor.)

## Debugging Checklist (if blur returns)

1. **Check for state leakage**

   - Any draw that sets `PaintStyle::Stroke`, `stroke_width`, `blend_mode`, etc. must not affect subsequent text.
   - Easiest: ensure each drawing entrypoint sets all relevant paint fields explicitly.

2. **Check coordinate space consistency**

   - Decide whether the renderer API is in logical units or physical pixels.
   - Avoid double-scaling (multiplying by scale in UI and also scaling the canvas).

3. **Check HiDPI alignment**

   - If text baselines look soft only at 125%/150%, round the baseline y.

4. **Check swapchain size and scaling**
   - Ensure `ResizeBuffers` uses the exact client size you render to.
   - Avoid `DXGI_SCALING_STRETCH` unless you truly want resampling.

## Quick Takeaway

The major regression was not “Skia GPU text is blurry”; it was a classic UI bug:

> A shared paint object stayed in `Stroke` mode after drawing the tabstrip close icon, so the next text draw was effectively outlined.
