//! What a tank does with each of its components, read off its sheet: the game's damage model, game state only.

use crate::damage::{Capability, GradedGroup, Group, Part, Requirement};
use crate::kind::Kind;
use crate::spec::{Trigger, WeaponSpec};

/// What needs `part` in `kind`, as a player reads it: "Gun elevation, main gun fire".
pub(super) fn said(kind: &Kind, part: Part) -> String {
    let mut said = String::new();
    for (what, needed) in tasks(kind) {
        if !needed.iter().any(|needed| needs(needed, part)) {
            continue;
        }
        if said.is_empty() {
            said = what;
        } else {
            let (first, rest) = what.split_at(1);
            said += &format!(", {}{rest}", first.to_lowercase());
        }
    }
    said
}

/// Whether it cannot be done as well without `part`: one of two ways to do it is no need.
fn needs(needed: &Requirement, part: Part) -> bool {
    needed.iter().any(|group| match group {
        Group::Single(one) => *one == part,
        Group::Graded(GradedGroup::Pool(members)) => {
            (members.iter()).any(|(_, parts)| parts.contains(&part))
        }
        Group::Graded(GradedGroup::Backup(ways)) => {
            ways.iter().all(|(_, parts)| parts.contains(&part))
        }
    })
}

/// All that the crew of `kind` does with it, each with what it needs.
fn tasks(kind: &Kind) -> Vec<(String, Vec<&Requirement>)> {
    let sheet = kind.sheet();
    let mut tasks = vec![(
        "Commander's view".to_owned(),
        vec![&sheet.commander.requires],
    )];
    let mut aiming = Vec::new();
    if let Some(gunner) = &sheet.gunner {
        tasks.push(("Gunner's sight".to_owned(), vec![&gunner.requires]));
        for (what, node) in [
            ("Turret traverse", &gunner.yaw),
            ("Gun elevation", &gunner.pitch),
        ] {
            tasks.push((what.to_owned(), vec![&sheet.servos[node].requires]));
            aiming.push(node);
        }
    }
    let mut mounts: Vec<_> = sheet.weapons.iter().collect();
    mounts.sort_by_key(|&(mount, weapon)| (weapon.trigger != Trigger::Primary, mount));
    let geometry = kind.body().geometry();
    for (mount, weapon) in mounts {
        let gun = gun(weapon).unwrap_or_else(|| {
            let file = kind.file();
            panic!("{file}: weapons[{mount:?}].fire: name its barrel, which the gun is told by")
        });
        if weapon.trigger == Trigger::Primary {
            tasks.push((format!("{gun} fire"), vec![&weapon.fire]));
            tasks.push((format!("{gun} loading"), vec![&weapon.load]));
            continue;
        }
        let mut needed = vec![&weapon.fire, &weapon.load];
        // What it is laid by, where that is not what lays the main gun.
        let mut node = geometry.by_name.get(&weapon.muzzle).copied();
        while let Some(at) = node {
            let name = &geometry.nodes[at].name;
            let servo = sheet.servos.get(name);
            needed.extend(
                servo
                    .filter(|_| !aiming.contains(&name))
                    .map(|it| &it.requires),
            );
            node = geometry.nodes[at].parent;
        }
        tasks.push((gun.to_owned(), needed));
    }
    for capability in Capability::ALL {
        let needed = &sheet.capabilities[&capability];
        tasks.push((capability.label().to_owned(), vec![needed]));
    }
    tasks
}

/// What a player calls `weapon`, by the barrel its fire needs.
fn gun(weapon: &WeaponSpec) -> Option<&'static str> {
    let barrels = [
        (Part::GunBarrel, "Main gun"),
        (Part::CoaxMgBarrel, "Coaxial machine gun"),
        (Part::BowMgBarrel, "Bow machine gun"),
    ];
    let of = barrels
        .iter()
        .find(|(barrel, _)| needs(&weapon.fire, *barrel));
    of.map(|&(_, gun)| gun)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player reads what they lose with a component: all that cannot do without it, and nothing that has another
    /// way. Fixture: a task of a part, two that share it, and two ways. Mutants: a way of two taken for a need, a
    /// member of a pool forgotten, a part in every way that is none.
    #[test]
    fn a_task_needs_what_it_cannot_do_as_well_without() {
        let pool = GradedGroup::Pool(vec![
            (0.5, vec![Part::Loader]),
            (0.5, vec![Part::Commander]),
        ]);
        let ways = GradedGroup::Backup(vec![
            (1.0, vec![Part::Gunner, Part::Breech]),
            (0.5, vec![Part::BowGunner, Part::Breech]),
        ]);
        let task = vec![
            Group::Single(Part::Engine),
            Group::Graded(pool),
            Group::Graded(ways),
        ];
        let is_needed = |part| needs(&task, part);
        for part in [Part::Engine, Part::Loader, Part::Commander, Part::Breech] {
            assert!(is_needed(part), "{part:?}");
        }
        for part in [Part::Gunner, Part::BowGunner, Part::Driver] {
            assert!(!is_needed(part), "{part:?}");
        }
    }
}
