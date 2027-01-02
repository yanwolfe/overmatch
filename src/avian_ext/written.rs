//! [`Written`]: who was written since a system last ran, without asking those nobody touches.
//!
//! Bevy's `Changed` asks every row. These columns carry a summary tick (the fork's "Summary ticks"
//! section), the last write anywhere in one table's column, so a table nobody wrote answers once:
//! a map's tens of thousands of standing colliders cost a system what one of them does.
//!
//! The scan is serial. MEASURED on two hosted CPUs beside 30 tanks and 20,000 standing colliders, the
//! game's five readers together: 0.1 ms of CPU a tick at rest and 0.3 driving, and 0.6 and 0.8 where each
//! asks every row, two of them in parallel. A collapse, which writes the most, is unmeasured.

use bevy::ecs::change_detection::{ContiguousComponentTicksRef, ContiguousRef};
use bevy::ecs::query::{ArchetypeFilter, ContiguousQueryData, ReadOnlyQueryData};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The entities `F` admits of which any column of `C` was written since this parameter last ran:
/// those `Query<Entity, (F, Or<(Changed<A>, …)>)>` yields, in its order.
#[derive(SystemParam)]
pub struct Written<'w, 's, C: Columns, F: ArchetypeFilter + 'static> {
    rows: Query<'w, 's, (Entity, <C as Columns>::Refs), F>,
}

impl<C: Columns, F: ArchetypeFilter + 'static> Written<'_, '_, C, F> {
    pub fn iter(&self) -> impl Iterator<Item = Entity> {
        self.rows
            .contiguous_iter_inner()
            .expect("the columns and every disabling component are stored in tables")
            .flat_map(|(entities, columns)| {
                let ticks = C::ticks(columns);
                let written = (ticks.as_ref().iter().flatten())
                    .any(|column| column.summary_tick_is_changed() != Some(false));
                let asked = if written { entities } else { &[] };
                (asked.iter().enumerate())
                    .filter(move |&(row, _)| {
                        (ticks.as_ref().iter().flatten()).any(|column| {
                            column.changed()[row]
                                .is_newer_than(column.last_run(), column.this_run())
                        })
                    })
                    .map(|(_, &entity)| entity)
            })
    }
}

/// Components whose writes [`Written`] reads, each with a summary tick. An entity may lack one.
pub trait Columns: 'static {
    type Refs: ContiguousQueryData + ReadOnlyQueryData + 'static;

    /// The ticks of one table's columns.
    fn ticks<'w>(
        columns: <Self::Refs as ContiguousQueryData>::Contiguous<'w, '_>,
    ) -> impl AsRef<[Option<ContiguousComponentTicksRef<'w>>]>;
}

macro_rules! columns {
    ($($component:ident $column:ident),+) => {
        impl<$($component: Component),+> Columns for ($($component,)+) {
            type Refs = ($(Option<Ref<'static, $component>>,)+);

            fn ticks<'w>(
                ($($column,)+): <Self::Refs as ContiguousQueryData>::Contiguous<'w, '_>,
            ) -> impl AsRef<[Option<ContiguousComponentTicksRef<'w>>]> {
                const { assert!($($component::HAS_SUMMARY_TICK)&&+, "a column has no summary tick") };
                [$($column.map(|column| ContiguousRef::split(column).1)),+]
            }
        }
    };
}
columns!(A a);
columns!(A a, B b);
columns!(A a, B b, C c);
columns!(A a, B b, C c, D d);
columns!(A a, B b, C c, D d, E e);

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component)]
    #[component(summary_tick)]
    struct Pose;

    #[derive(Component)]
    #[component(summary_tick)]
    struct Shape;

    #[derive(Component)]
    struct Standing;

    #[derive(Resource, Default)]
    struct Told([Vec<Entity>; 2]);

    fn tell(
        written: Written<(Pose, Shape), Without<Standing>>,
        changed: Query<Entity, (Without<Standing>, Or<(Changed<Pose>, Changed<Shape>)>)>,
        mut told: ResMut<Told>,
    ) {
        told.0 = [written.iter().collect(), changed.iter().collect()];
    }

    fn write<C: Component<Mutability = bevy::ecs::component::Mutable>>(
        world: &mut World,
        entity: Entity,
    ) {
        world
            .get_mut::<C>(entity)
            .expect("it has one")
            .set_changed();
    }

    /// Whatever brings a write, [`Written`] yields whom `Changed` yields, in its order: physics'
    /// child placement stands on it. Mutants: a table asked by its first column alone loses a write
    /// to the second, and a written table taken whole names its standing rows.
    #[test]
    fn written_yields_whom_changed_yields_however_the_write_came() {
        let mut app = App::new();
        app.init_resource::<Told>().add_systems(Update, tell);
        let world = app.world_mut();
        let both: [Entity; 3] = std::array::from_fn(|_| world.spawn((Pose, Shape)).id());
        let posed: [Entity; 3] = std::array::from_fn(|_| world.spawn(Pose).id());
        world.spawn((Pose, Shape, Standing));
        type Change = Box<dyn FnOnce(&mut World)>;
        let changes: [(&str, Change, Vec<Entity>); 7] = [
            ("birth", Box::new(|_| {}), [both, posed].concat()),
            ("nothing", Box::new(|_| {}), vec![]),
            (
                "a pose",
                Box::new(move |world| write::<Pose>(world, posed[1])),
                vec![posed[1]],
            ),
            (
                "a shape",
                Box::new(move |world| write::<Shape>(world, both[2])),
                vec![both[2]],
            ),
            (
                "a first shape",
                Box::new(move |world| {
                    world.entity_mut(posed[0]).insert(Shape);
                }),
                vec![posed[0]],
            ),
            (
                "a pose, before it moved to another table",
                Box::new(move |world| {
                    write::<Pose>(world, both[0]);
                    world.entity_mut(both[0]).remove::<Shape>();
                }),
                vec![both[0]],
            ),
            (
                "a move to another table alone",
                Box::new(move |world| {
                    world.entity_mut(both[1]).remove::<Shape>();
                }),
                vec![],
            ),
        ];
        for (change, apply, whom) in changes {
            apply(app.world_mut());
            app.update();
            let Told([written, changed]) = app.world().resource::<Told>();
            assert_eq!(written, changed, "after {change}");
            assert_eq!(written, &whom, "after {change}");
        }
    }
}
