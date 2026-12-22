# rvulk

A Vulkan 1.3 rendering library for Rust, built with [`ash`](https://github.com/ash-rs/ash).

rvulk is built in layers, and you choose how many of them to use. Use the `gpu` crate on its own as a thin, safe Vulkan layer and write everything above it yourself. Or add only the parts of `render` you want, such as the frame graph, the descriptor allocators or the draw queue, and keep your own code for the rest. Or use the whole stack, from window to frame loop. Each layer is built from the public API of the one below it, so you can drop down a level wherever rvulk's choice doesn't fit yours.

At every level rvulk stays close to the Vulkan model. You still describe barriers, layouts and sync points, but rvulk handles resource lifetimes, allocation and swapchain recreation.

## Big options

### 1. `gpu` only

`gpu` is the core Vulkan layer and has no dependency on `render`. It provides:
- context creation, aka device selection and opt-in device features
- buffers, images, image views and samplers, allocated through VMA
- raster and compute pipelines, shader objects, pipeline caches and shader compilation
- command recording, submission, fences, and semaphores
- windowing and input using GLFW
- presenters (see [Presenters](#presenters))

Depend on `gpu` alone when you want your own frame and asset management.

### 2. `gpu` plus selected `render` modules

The `render` modules are loosely coupled, so you can use one without adopting the rest. The "Depends on" column lists the other modules each one needs in order to compile:

| Module | What it provides | Depends on |
|---|---|---|
| `descriptors` | `BumpAllocator` and `HeapAllocator` descriptor set allocators. | none |
| `draw` | `DrawCall`, `RenderObject` and `RenderQueue`, which batch draws into a render pass. | `ResourceManager` |
| `frame_graph` | `FrameGraphLayout` and `FrameGraph`: passes, automatic barriers and transient images and buffers. | `descriptors` |
| `frame` | `Renderer` (a frame loop for a `ScreenPresenter`), plus `FrameSync` and `PerFrame` for frames in flight. | `frame_graph`, `ResourceManager` |
| `ResourceManager` | Staged buffer and image uploads, a pipeline cache and a shader compiler. | `descriptors`, `assets` |
| `buffers` | `TypedBuffer` and the per-frame `DynamicBuffer`. | `ResourceManager`, `frame` |
| `bindings` | `BindGroupLayout` and `BindGroup`, typed descriptor sets backed by uniform buffers. | `ResourceManager`, `buffers`, `frame` |
| `assets` | `AssetStore`, `Mesh` and `Material`. | `ResourceManager`, `draw` |

All modules are compiled as part of the `render` crate. Delete them in a fork if you care.

### 3. The full stack

Depend on the root `rvulk` umbrella crate, which re-exports `gpu`, `render`, and any future crates like `audio`.

## Crates

| Crate | Description |
|---|---|
| `rvulk` | Umbrella crate
| `gpu` | Core Vulkan layer
| `render` | Higher-level rendering modules

### Presenters

Every presenter implements the `Presenter` trait and hands out the same `AcquiredImage`, so render code doesn't change with the destination:
- `ScreenPresenter` presents to the screen via swapchain.
- `FilePresenter` writes each frame to an image file.
- `BufferPresenter` writes frames into CPU memory.
- `GoldenImageTester` compares frames against reference images, for headless rendering tests.

## Requirements

- **Rust** 1.85 or newer (edition 2024).
- **A Vulkan 1.3+ driver** supporting `dynamicRendering`, `sync2` and `timelineSemaphore`. More features are opt-in.
- **The Vulkan validation layers** (optional) for `ContextCreateInfo::validation`.
- **Build tools:** CMake and a C/C++ compiler. GLFW is built from source.
- **shaderc:** a system `libshaderc` is used if one is found. Otherwise it is built from source, which needs Python 3 and takes a bit.

### Linux

On Arch:
```sh
sudo pacman -S cmake vulkan-icd-loader vulkan-validation-layers shaderc \
    libx11 libxrandr libxinerama libxcursor libxi wayland wayland-protocols libxkbcommon libdecor
```

### Windows

**To cross-compile from Linux:**
- **The `x86_64-pc-windows-msvc` Rust target.**
- **`cargo-xwin`.**
- **LLVM tools:** `clang`, `lld` and `llvm`. `cargo-xwin` compiles C and C++ with `clang-cl`, links with `lld-link` and archives with `llvm-lib` and `llvm-ar`.
- **CMake and Ninja.** GLFW and shaderc are built through CMake, which `cargo-xwin` configures to use Ninja.
- **Python 3.** shaderc can't use a system library for a Windows target, so it is built from source, and that build runs Python.

On Arch Linux:
```sh
sudo pacman -S clang lld llvm cmake ninja python
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin
cargo xwin build --target x86_64-pc-windows-msvc
```

**To run the binaries on Windows:**
- **A Vulkan 1.3+ driver.**
- **The Microsoft Visual C++ Redistributable** (x64). Rust and the bundled C and C++ libraries link the runtime dynamically (`/MD`), so binaries import `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll` and `MSVCP140.dll`. Most Windows machines already have it. Installers can bundle it, or you can ship those DLLs next to the exe.
- **The [Vulkan SDK](https://vulkan.lunarg.com/)** (optional), which provides the validation layers.

### Platform support

| Platform | Status |
|---|---|
| Linux | Works
| Windows (`x86_64-pc-windows-msvc`) | Works when cross-compiled (probably works when build on windows but idk)

## Usage

Full stack:

```toml
[dependencies]
rvulk = { git = "https://github.com/liamlb663/rvulk", branch = "main" }
```

Only the core Vulkan layer:

```toml
[dependencies]
gpu = { git = "https://github.com/liamlb663/rvulk", branch = "main" }
```

The core layer plus the render modules:

```toml
[dependencies]
gpu = { git = "https://github.com/liamlb663/rvulk", branch = "main" }
render = { git = "https://github.com/liamlb663/rvulk", branch = "main" }
```

### Features

| Feature | Default | Description |
|---|---|---|
| `imgui` | yes on `rvulk`, no on `gpu` and `render` | Dear ImGui integration (`gpu::imgui::Imgui`, `Renderer::render_with_imgui`). |

To build `rvulk` without ImGui, set `default-features = false`.

### Example

Open a window and clear it every frame using a one-pass frame graph:

```rust
use std::sync::Arc;

use rvulk::gpu::{
    context::{Context, ContextCreateInfo},
    core::device::features::Features,
    prelude::*,
    presenters::screen_presenter::{ScreenPresenter, ScreenPresenterCreateInfo},
    window::{Window, WindowCreateInfo},
};
use rvulk::render::{
    frame::{FrameOutcome, Renderer},
    frame_graph::{FrameGraphLayout, PassKind},
};
use smallvec::smallvec;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let size = [1280, 720];
    let mut window = Window::new(&WindowCreateInfo { title: "rvulk".into(), size })?;

    let ctx = Arc::new(Context::new(
        Some(&window),
        &ContextCreateInfo { features: Features::SWAPCHAIN, validation: true },
    )?);

    let presenter = ScreenPresenter::new(Arc::clone(&ctx), ScreenPresenterCreateInfo {
        color_mode: PresenterColorMode::Sdr8,
        desired_image_count: None,
        extent: size,
        present_mode: SwapchainPresentMode::Fifo,
        image_usage: ImageUsage::COLOR_TARGET,
    })?;
    let mut renderer = Renderer::new(Arc::clone(&ctx), presenter, 2)?;

    // A one-pass frame graph that clears the swapchain image.
    let mut layout = FrameGraphLayout::new();
    layout.add_pass(
        "Clear",
        PassKind::Raster,
        |builder| builder.write_to_output(SyncPoint::COLOR_ATTACHMENT_WRITE, ImageLayout::Attachment),
        |cmd, res| {
            let out = res.output()?;
            let config = RenderConfig::empty(RenderParams::single_layer(RenderArea::from_extent(out.extent)))
                .with_color(ColorAttachmentConfig::clear_store(ImageFormat::B8G8R8A8Srgb, SampleCount::X1, None));
            let target = ColorTargetBinding::from_view(out.view, ImageLayout::Attachment)
                .with_clear(ClearColor::ColorFloat([0.39, 0.58, 0.93, 1.0]));
            cmd.begin_rendering(&RenderTargets::colors_only(config, smallvec![target]))?;
            Ok(())
        },
    );
    let mut graph = layout.compile(Arc::clone(&ctx), size)?;

    while !window.should_close() {
        window.poll_events();
        match renderer.render(&window, &mut graph)? {
            FrameOutcome::Presented | FrameOutcome::Skipped => {}
            FrameOutcome::Recreated { new_extent } => graph.recreate(new_extent)?,
        }
    }
    Ok(())
}
```

`Renderer` recreates the swapchain when the window is resized and reports it through `FrameOutcome::Recreated`, so size-dependent resources such as the frame graph can follow.

rvulk logs through [`tracing`](https://github.com/tokio-rs/tracing), including validation layer messages. Install a subscriber (for example `tracing-subscriber`) to see them.

## License

Licensed under either of
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

