# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.3.0] - 2026-12-22

First public release. All crates now share one version and one `vX.Y.Z` tag. The older `gpu-v*` tags cover earlier versions.

### Added

- Native Wayland support, alongside X11.
- `ScreenPresenter::set_target_extent`, for platforms that don't report an out-of-date swapchain after a resize.
- README, and MIT and Apache-2.0 license files.

### Changed

- `ScreenPresenter` asks for 3 swapchain images by default, instead of the surface's minimum.
- `Renderer` follows the window's framebuffer size and reports the extent the swapchain was actually created with.
- Updated `glfw` to 0.63, which needs Rust 1.95 or newer.

### Fixed

- `Window` tracks its real logical size instead of assuming the requested one.

[Unreleased]: https://github.com/liamlb663/rvulk/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/liamlb663/rvulk/releases/tag/v0.3.0
