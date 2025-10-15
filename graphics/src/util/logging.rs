#![allow(unused_macros)]
#![allow(unused_imports)]

macro_rules! gfx_trace { ($($t:tt)*) => { tracing::trace!(target: "gfx",    $($t)*); } }
macro_rules! gfx_debug { ($($t:tt)*) => { tracing::debug!(target: "gfx",    $($t)*); } }
macro_rules! gfx_info  { ($($t:tt)*) => { tracing::info!( target: "gfx",    $($t)*); } }
macro_rules! gfx_warn  { ($($t:tt)*) => { tracing::warn!( target: "gfx",    $($t)*); } }
macro_rules! gfx_error { ($($t:tt)*) => { tracing::error!(target: "gfx",    $($t)*); } }

macro_rules! vk_trace  { ($($t:tt)*) => { tracing::trace!(target: "vulkan", $($t)*); } }
macro_rules! vk_debug  { ($($t:tt)*) => { tracing::debug!(target: "vulkan", $($t)*); } }
macro_rules! vk_info   { ($($t:tt)*) => { tracing::info!( target: "vulkan", $($t)*); } }
macro_rules! vk_warn   { ($($t:tt)*) => { tracing::warn!( target: "vulkan", $($t)*); } }
macro_rules! vk_error  { ($($t:tt)*) => { tracing::error!(target: "vulkan", $($t)*); } }

pub(crate) use {
    gfx_trace, gfx_debug, gfx_info, gfx_warn, gfx_error,
    vk_trace,  vk_debug,  vk_info,  vk_warn,  vk_error,
};

