//! The running gear's contact with the world, in the game's tank driving physics (game state only):
//! the belt's sampled support and grip (`forces`), the solids it reads (`rubble`, `world_contact`),
//! the rigid stop and side plates (`bump_stop`) and their faces' hook (`stop_contacts`), the soft
//! run against loose pieces (`soft_run`), and the support law's calibration (`envelope`).

pub(crate) mod bump_stop;
pub(crate) mod envelope;
pub mod forces;
pub(crate) mod rubble;
pub(crate) mod soft_run;
pub(crate) mod stop_contacts;
pub(crate) mod world_contact;
