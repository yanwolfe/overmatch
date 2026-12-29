//! What a tank does with each of its components, read off its sheet: the game's damage model, game state only.

use crate::damage::{Capability, Part, Requirement, is_worse_without};
use crate::kind::Kind;
use crate::spec::Trigger;

/// What needs `part` in `kind`, as a player reads it: "Gun elevation, main gun fire".
pub(super) fn said(kind: &Kind, part: Part) -> String {
    let mut said = String::new();
    for (what, needed) in tasks(kind) {
        if !needed.iter().any(|needed| is_worse_without(needed, part)) {
            continue;
        }
        if said.is_empty() {
            said.push_str(what);
        } else {
            let (first, rest) = what.split_at(1);
            said += &format!(", {}{rest}", first.to_lowercase());
        }
    }
    said
}

/// All that the crew of `kind` does with it, each with what it needs.
fn tasks(kind: &Kind) -> Vec<(&'static str, Vec<&Requirement>)> {
    let sheet = kind.sheet();
    let mut tasks = vec![("Commander's view", vec![&sheet.commander.requires])];
    let mut aiming = Vec::new();
    if let Some(gunner) = &sheet.gunner {
        tasks.push(("Gunner's sight", vec![&gunner.requires]));
        for (what, node) in [
            ("Turret traverse", &gunner.yaw),
            ("Gun elevation", &gunner.pitch),
        ] {
            tasks.push((what, vec![&sheet.servos[node].requires]));
            aiming.push(node);
        }
    }
    let mut mounts: Vec<_> = sheet.weapons.iter().collect();
    mounts.sort_by_key(|&(mount, weapon)| (weapon.trigger != Trigger::Primary, mount));
    let geometry = kind.body().geometry();
    for (_, weapon) in mounts {
        if weapon.trigger == Trigger::Primary {
            tasks.push(("Main gun fire", vec![&weapon.fire]));
            tasks.push(("Main gun loading", vec![&weapon.load]));
            continue;
        }
        let muzzle = Some(geometry.by_name[&weapon.muzzle]);
        let hangs_from: Vec<_> = std::iter::successors(muzzle, |&at| geometry.nodes[at].parent)
            .map(|at| &geometry.nodes[at].name)
            .collect();
        // The sheet's gate feeds every `Secondary` from a belt, so each is a machine gun.
        let gun = match &sheet.gunner {
            Some(gunner) if hangs_from.contains(&&gunner.pitch) => "Coaxial machine gun",
            Some(gunner) if hangs_from.contains(&&gunner.yaw) => "Turret machine gun",
            _ => "Bow machine gun",
        };
        // What it is laid by, where that is not what lays the main gun.
        let own = (hangs_from.iter())
            .filter(|joint| !aiming.contains(joint))
            .filter_map(|&joint| sheet.servos.get(joint));
        let mut needed = vec![&weapon.fire, &weapon.load];
        needed.extend(own.map(|servo| &servo.requires));
        tasks.push((gun, needed));
    }
    for capability in Capability::ALL {
        let needed = &sheet.capabilities[&capability];
        tasks.push((capability.label(), vec![needed]));
    }
    tasks
}
