//! How a hull's marks ([`HullMarks`], the visual layer of the game's damage model) reach the clients.
//!
//! The authority sends each new mark once to a client that holds the ones before it, and again until
//! the client has it. One without a record, a late joiner among them, or behind by more marks than a
//! record holds takes the whole record. Both ends keep the marks by the one rule
//! ([`HullMarks::record`]), so a client drops from a full record the mark the authority dropped.

use bevy::ecs::error::Result;
use bevy::prelude::*;
use bevy_replicon::prelude::{Diffable, EntityCommandsDiffExt};

use crate::ballistics::ShellStrike;
use crate::hull_marks::{HullMark, HullMarks, MARK_CAP, MarkBuilder};

impl Diffable for HullMarks {
    type Diff = HullMark;
    /// Resolution: more new marks than a record holds outweigh the record itself.
    ///
    /// A mark names no serial of its own. Replicon places a diff by a wrapping `u16`, so a message
    /// would have to arrive 32768 marks late to be mistaken for a newer one
    /// (`net::construction::Appended`), while netcode refuses one 256 packets late, about 4 s
    /// (DERIVED); no hull takes 8000 marks a second. Nor can a client that stops answering skip a whole
    /// cycle of 65536 marks: the link closes after 3 s, which would take 21,800 marks a second (DERIVED).
    const HISTORY_LEN: usize = MARK_CAP;

    fn apply_diff(&mut self, mark: &HullMark) -> Result<()> {
        self.record(*mark);
        Ok(())
    }
}

/// The recorder of an authority with clients; one without has [`crate::hull_marks::plugin`].
pub(super) fn install_server(app: &mut App) {
    crate::hull_marks::max_stretch();
    app.add_observer(record);
}

fn record(strike: On<ShellStrike>, builder: MarkBuilder, mut commands: Commands) {
    if let Some((root, mark)) = builder.mark(&strike) {
        commands.entity(root).apply_diff::<HullMarks>(mark);
    }
}

#[cfg(test)]
mod tests {
    use bevy_replicon::prelude::Replicated;
    use bevy_replicon::test_app::ServerTestAppExt;

    use super::*;
    use crate::ballistics::Verdict;
    use crate::hull_marks::tests::{Fixture, fixture_in, strike};
    use crate::net::ledger_wire::{deliver, held, link, lose, mutation_bytes};

    /// An authority as the server mounts it, with one tank to strike, and a client not yet joined.
    fn struck_tank() -> (App, App, Fixture) {
        let (mut server, client) = link::<HullMarks>();
        install_server(&mut server);
        let tank = fixture_in(server.world_mut());
        server.world_mut().entity_mut(tank.root).insert(Replicated);
        (server, client, tank)
    }

    /// Strike the tank for each `n`, every fifth time by a large round: fixture calibres whose marks
    /// a full record keeps and drops.
    fn hit(server: &mut App, tank: &Fixture, strikes: std::ops::Range<u32>) {
        for n in strikes {
            let caliber = if n % 5 == 0 { 0.088 } else { 0.0079 };
            server.world_mut().trigger(ShellStrike {
                sequence: n,
                contact_caliber: caliber,
                ..strike(
                    Some(tank.struck(Vec3::X * 0.001 * n as f32)),
                    Verdict::Through,
                )
            });
            server.world_mut().flush();
        }
    }

    fn assert_same(server: &mut App, client: &mut App, when: &str) {
        assert_eq!(held::<HullMarks>(client), held(server), "{when}");
    }

    /// The game's damage model, its visual layer: a client that holds a hull's marks is sent the next
    /// one alone, and a full record drops the same mark on both ends. Under sustained fire the marks
    /// were the most of what a client received, so their size a strike is what the wire's budget rests
    /// on. Mutants: a recorder that writes the record past the diff, which resends it whole; a client
    /// that drops its oldest mark.
    #[test]
    fn a_client_is_sent_each_new_mark_alone() {
        let (mut server, mut client, tank) = struck_tank();
        server.connect_client(&mut client);
        let full = MARK_CAP as u32;
        hit(&mut server, &tank, 0..full);
        deliver(&mut server, &mut client);
        assert_same(&mut server, &mut client, "a full record");
        let whole = postcard::to_allocvec(&held::<HullMarks>(&mut server))
            .expect("a record serializes")
            .len();
        for n in full..2 * full {
            deliver(&mut server, &mut client); // Its word of the last mark is heard.
            hit(&mut server, &tank, n..n + 1);
            server.update();
            let sent = mutation_bytes(&server);
            assert!(
                0 < sent && sent < whole / 10,
                "one mark of {MARK_CAP} sends {sent} B against the record's {whole} B"
            );
            server.exchange_with_client(&mut client);
            client.update();
            assert_same(&mut server, &mut client, "past a full record");
        }
    }

    /// The game's damage model, its visual layer: everybody sees the authority's marks on a hull
    /// (ADR-0039), whatever a client lost, whenever it joined, and after a record starts over.
    /// Mutants: lost marks not sent again; a history as long as the marks lost, sent as if it were the
    /// whole; marks of the old record carried into the new.
    #[test]
    fn a_client_ends_with_the_authoritys_marks_however_it_followed_them() {
        let full = MARK_CAP as u32;
        for lost in [1, full - 1, full, full + 1, 3 * full] {
            let (mut server, mut client, tank) = struck_tank();
            hit(&mut server, &tank, 0..full + 5);
            server.update();
            server.connect_client(&mut client);
            deliver(&mut server, &mut client);
            assert_same(&mut server, &mut client, "a late joiner");

            for n in 0..lost {
                hit(&mut server, &tank, n..n + 1);
                lose(&mut server, &mut client);
            }
            deliver(&mut server, &mut client);
            assert_same(&mut server, &mut client, &format!("{lost} marks lost"));

            *(server.world_mut())
                .get_mut::<HullMarks>(tank.root)
                .expect("the fixture's tank keeps a record") = HullMarks::default();
            hit(&mut server, &tank, 0..3);
            deliver(&mut server, &mut client);
            assert_eq!(held::<HullMarks>(&mut client).len(), 3);
            assert_same(&mut server, &mut client, "a record started over");
            hit(&mut server, &tank, 3..4);
            deliver(&mut server, &mut client);
            assert_same(&mut server, &mut client, "and its next mark");
        }
    }
}
