//! The GPU a test computes or draws on: the machine's own, or Mesa's software Vulkan driver where
//! there is none, as on CI. It opens no window. A test that finds neither fails.

use std::sync::{Mutex, MutexGuard, PoisonError};

use bevy::tasks::block_on;

/// One test at a time. Linux's Vulkan loader can crash the whole process when one thread makes or
/// drops an instance while another calls into its own (KhronosGroup/Vulkan-Loader#1863; the loader
/// of Ubuntu 24.04 is older than the fix).
static TURN: Mutex<()> = Mutex::new(());

/// A test's turn on the GPU. All it made there is dropped before this is, and nothing it started
/// still runs then.
pub(crate) struct Gpu {
    adapter: wgpu::Adapter,
    _turn: MutexGuard<'static, ()>,
}

impl Gpu {
    /// Waits for the turn. A test that fails during its own does not fail the next one.
    pub(crate) fn take() -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            // Not OpenGL, which could stand in unseen for a missing driver.
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap_or_else(|error| {
                panic!(
                    "this test needs a GPU: {error}. On a Linux machine without one, install \
                     Mesa's software Vulkan driver, the package mesa-vulkan-drivers"
                )
            });
        Self {
            adapter,
            _turn: turn,
        }
    }

    pub(crate) fn device(&self) -> (wgpu::Device, wgpu::Queue) {
        block_on(
            self.adapter
                .request_device(&wgpu::DeviceDescriptor::default()),
        )
        .expect("the adapter gives a device with wgpu's default limits")
    }
}
