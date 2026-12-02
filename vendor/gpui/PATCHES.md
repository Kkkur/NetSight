# gpui 0.2.2, patched for claude tools

Copied from crates.io `gpui-0.2.2` (Apache-2.0, see `LICENSE-APACHE`) and used through
`[patch.crates-io]` in the workspace `Cargo.toml`. The workspace excludes this folder,
so it gets no tests or clippy of its own.

Every change is marked `ct patch` in the source. To move to a newer gpui: copy the new
crate here, then redo the changes below by hand.

## Dither backdrop (2026-11-30)

ct's classic backdrop (`ct/src/components/reactbits/ClassicDither.tsx`: a wave shader
plus a dither pass) drawn on the GPU. Only the DirectX 11 renderer draws it; other
platforms ignore it.

| File | Change | Why |
|---|---|---|
| `src/scene.rs` | `pub struct DitherParams` (the uniforms), `pub(crate) struct DitherBackdrop` (bounds, content mask, params, `repr(C)` for the shader), field `Scene::dither_backdrop: Option<DitherBackdrop>`, reset in `Scene::clear` | One backdrop per frame. A scene slot, not a sorted primitive, keeps the patch out of the batching code. |
| `src/window.rs` | `Window::paint_dither(bounds, params)`, and `DitherBackdrop, DitherParams` in the `use crate::{..}` list | Public paint API. Scales bounds and `pixel_size` by the scale factor, multiplies `opacity` by the element opacity. |
| `src/platform/windows/directx_renderer.rs` | `dither_pipeline: PipelineState<DitherBackdrop>` in `DirectXRenderPipelines` and its `new`; `draw_dither`; `draw` calls it right after `pre_draw`; `ShaderModule::Dither` with its bytes, name and `dither.hlsl` file | Drawn before every batch, so it sits under all other primitives whatever the paint order. |
| `src/platform/windows/dither.hlsl` | new file | The shader: ct's wave GLSL and dither GLSL ported line by line, f16 rounding of the wave (ct renders it into a HalfFloat target), three.js sRGB encode, then opacity over `background_color` with alpha 1. |
| `build.rs` | release builds also compile `dither.hlsl` with fxc | Debug builds compile shaders at runtime from the file, release builds embed them. |

Limits:

- Cached views (`AnyView::cached`) do not replay the backdrop; paint it every frame.
- The backdrop paints alpha 1 over its bounds and everything else in the frame is
  drawn on top of it, so an opaque background on the app's root would hide it.
