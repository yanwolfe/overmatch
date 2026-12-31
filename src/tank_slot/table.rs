//! A table on the graphics card with a row for each [`Slot`], in one buffer that every material binds.
//! [`SlotTable::write`] is all its owner does.
//!
//! The rows written in a frame are sent in that frame, and no others: in a fight a mark comes nearly every
//! frame, and the marks of a hundred tanks are 1.8 MB.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::ShaderSize;
use bevy::render::render_resource::encase::{self, internal::WriteInto};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};

use super::{SLOTS, Slot, Slots};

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
            .add_systems(Startup, lay::<T>);
        // Absent from a world that draws nothing.
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(SlotTable::<T>(HashMap::new()))
                .add_systems(ExtractSchedule, take::<T>)
                .add_systems(Render, send::<T>.in_set(RenderSystems::PrepareResources));
        }
    }
}

/// Lay the buffer. A row never written is 0.
fn lay<T: SlotRow>(mut buffers: ResMut<Assets<ShaderBuffer>>) {
    let size = SLOTS as u64 * T::SHADER_SIZE.get();
    let table = ShaderBuffer::with_size(size, RenderAssetUsages::RENDER_WORLD);
    (buffers.insert(&T::TABLE, table)).expect("a fixed handle is of no generation");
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
