//! A table on the graphics card with a row for each [`Slot`], in one buffer that every material binds.
//! [`SlotTable::write`] is all its owner does.
//!
//! The rows written in a frame are sent in that frame, and no others: in a fight a mark comes nearly every
//! frame, and the marks of a hundred tanks are 1.8 MB.
//!
//! # As it grows
//!
//! In the frame the slots double, [`fit`] lays a buffer twice as long under the same handle. Before that
//! frame is drawn:
//!
//! 1. Bevy 0.20.1 copies the old one into it (`copy_on_resize`, in `GpuShaderBuffer::prepare_asset`).
//! 2. [`send`] writes the frame's rows over that.
//! 3. Bevy rebuilds the bind group of every material that binds it (`RenderChangedShaderBuffers`, in
//!    `prepare_material_bind_groups`).
//!
//! The test below holds the first two, on a card. The third is READ in Bevy's source and no test holds it;
//! were it to fail, the materials would go on reading the old buffer. No pipeline is built anew, for no
//! layout says how long a buffer is (READ). The card holds both buffers until it has drawn the frames that
//! read the old one.

use std::collections::HashMap;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::ShaderSize;
use bevy::render::render_resource::encase::{self, internal::WriteInto};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};

use super::{Slot, Slots};

/// What a table says of one tank.
pub(crate) trait SlotRow: ShaderSize + WriteInto + Clone + Send + Sync + 'static {
    /// The buffer, fixed so that a material made before it is laid may bind it.
    const TABLE: Handle<ShaderBuffer>;
}

/// The rows the card has not been sent, by slot: a later one takes the earlier one's place. A world that
/// draws nothing keeps the last of each.
#[derive(Resource)]
pub(crate) struct SlotTable<T>(HashMap<usize, T>);

impl<T: SlotRow> SlotTable<T> {
    /// Say `row` of the tank in `slot`, from this frame on.
    pub(crate) fn write(&mut self, slot: &Slot, row: T) {
        self.0.insert(slot.index(), row);
    }

    /// What is said of slot `slot`, in a world that draws nothing.
    #[cfg(test)]
    pub(crate) fn said(&self, slot: usize) -> &T {
        self.0.get(&slot).expect("a held slot has its row")
    }

    /// The slots written since the last call, in a world that draws nothing.
    #[cfg(test)]
    pub(crate) fn take_written(&mut self) -> Vec<usize> {
        let mut written: Vec<usize> = std::mem::take(&mut self.0).into_keys().collect();
        written.sort_unstable();
        written
    }
}

/// Mounts the table of `T`, which says the row it is given of slot 0, no tank's.
pub(crate) struct SlotTablePlugin<T>(pub(crate) T);

impl<T: SlotRow> Plugin for SlotTablePlugin<T> {
    fn build(&self, app: &mut App) {
        app.init_resource::<Slots>()
            .insert_resource(SlotTable(HashMap::from([(0, self.0.clone())])))
            .add_systems(PostUpdate, fit::<T>.before(AssetEventSystems));
        // Absent from a world that draws nothing.
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(SlotTable::<T>(HashMap::new()))
                .add_systems(ExtractSchedule, take::<T>)
                .add_systems(Render, send::<T>.in_set(RenderSystems::PrepareResources));
        }
    }
}

/// Lay the buffer as long as there is room for slots, which are taken before `PostUpdate`. A row never
/// written is 0.
fn fit<T: SlotRow>(slots: Res<Slots>, mut buffers: ResMut<Assets<ShaderBuffer>>) {
    let size = slots.room() as u64 * T::SHADER_SIZE.get();
    if (buffers.get(&T::TABLE)).is_some_and(|laid| laid.buffer_size() == size) {
        return;
    }
    let mut longer = ShaderBuffer::with_size(size, RenderAssetUsages::RENDER_WORLD);
    longer.copy_on_resize = true;
    (buffers.insert(&T::TABLE, longer)).expect("a fixed handle is of no generation");
}

fn take<T: SlotRow>(mut main: ResMut<MainWorld>, mut unsent: ResMut<SlotTable<T>>) {
    let written = std::mem::take(&mut main.resource_mut::<SlotTable<T>>().0);
    unsent.0.extend(written);
}

/// Send the card what it lacks, once it has the buffer.
fn send<T: SlotRow>(
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
    mut unsent: ResMut<SlotTable<T>>,
) {
    let Some(table) = buffers.get(&T::TABLE) else {
        return;
    };
    for (slot, row) in unsent.0.drain() {
        let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
        (bytes.write(&row)).expect("a vector grows to what is written");
        let at = slot as u64 * T::SHADER_SIZE.get();
        queue.write_buffer(&table.buffer, at, &bytes.into_inner());
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::uuid_handle;
    use bevy::render::gpu_readback::{Readback, ReadbackComplete};

    use super::*;
    use crate::headless_test::finish_plugins;
    use crate::tests::gpu::Gpu;

    impl SlotRow for Vec4 {
        const TABLE: Handle<ShaderBuffer> = uuid_handle!("2c5de0a4-7b19-4f63-9a0e-d18c64f3b752");
    }

    /// Every table of twice the first room that the card has read out, in the order of its frames.
    #[derive(Resource, Default)]
    struct Doubled(Vec<Vec<f32>>);

    /// A TABLE THAT DOUBLES STILL SAYS OF EACH TANK WHAT IT SAID, on the card, in the very frame it doubles,
    /// and what that frame says besides: a row is written when something changes, so one lost here leaves a
    /// tank without its paint or its marks until it is next struck. Mutants: the old buffer not copied; a
    /// frame's rows sent before the longer buffer is there; the buffer left as long as it was.
    #[test]
    fn a_table_that_doubles_keeps_every_row() {
        let gpu = Gpu::take();
        let mut app = gpu.app();
        app.add_plugins(SlotTablePlugin(Vec4::splat(-1.0)))
            .init_resource::<Doubled>();
        finish_plugins(&mut app);
        let first = app.world().resource::<Slots>().room();
        app.world_mut()
            .spawn(Readback::buffer(Vec4::TABLE))
            .observe(
                move |read: On<ReadbackComplete>, mut doubled: ResMut<Doubled>| {
                    let lanes = read.data.as_chunks::<4>().0.iter();
                    let lanes: Vec<f32> = lanes.map(|&lane| f32::from_le_bytes(lane)).collect();
                    if lanes.len() == first * 2 * 4 {
                        doubled.0.push(lanes);
                    }
                },
            );
        let say = |app: &mut App, slot: &Slot, row: f32| {
            let mut table = app.world_mut().resource_mut::<SlotTable<Vec4>>();
            table.write(slot, Vec4::splat(row));
        };
        let shown: Vec<Slot> = (1..first)
            .map(|_| app.world_mut().resource_mut::<Slots>().take())
            .collect();
        for slot in &shown {
            say(&mut app, slot, slot.index() as f32);
        }
        app.update();

        let next = app.world_mut().resource_mut::<Slots>().take();
        assert_eq!(next.index(), first);
        say(&mut app, &next, 0.5);
        say(&mut app, &shown[0], 0.25);
        // Resolution: the frames a card takes to answer.
        for _ in 0..100 {
            app.update();
        }
        let mut says = vec![0.0; first * 2];
        says[0] = -1.0;
        for slot in &shown {
            says[slot.index()] = slot.index() as f32;
        }
        (says[shown[0].index()], says[next.index()]) = (0.25, 0.5);
        let says: Vec<f32> = says.into_iter().flat_map(|row| [row; 4]).collect();
        let doubled = &app.world().resource::<Doubled>().0;
        assert_eq!(doubled.first(), Some(&says));
    }
}
