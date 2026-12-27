//! Tick orders and impulse-weighted reporting around the one mechanical integrator.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DriveState {
    pub transmission: TransmissionState,
    pub speeds: [f32; 2],
    pub phases: [f64; 2],
}

/// Server-local orders retain the sampled law's reference speeds for the whole tick.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Orders {
    pub(super) controls: Controls,
    #[cfg(feature = "bitprobe")]
    candidates: usize,
}

pub(crate) fn prepare_orders(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    state: &mut TransmissionState,
    input: &TransmissionInput,
) -> Orders {
    #[cfg(feature = "bitprobe")]
    super::super::block::take_assignment_work();
    let controls = driver(fp, tp, state, input);
    Orders {
        controls,
        #[cfg(feature = "bitprobe")]
        candidates: super::super::block::take_assignment_work(),
    }
}

/// Each substep depends on this owner's preceding speeds. Reports average delivered impulses
/// over elapsed time; a tick is locked/held only if every substep was, and drives if any did.
pub(crate) struct DriveTick {
    pub state: DriveState,
    initial: DriveState,
    contacts_started: bool,
    pub(crate) orders: Orders,
    pub(crate) warm: super::super::block::WarmStart,
    last: Option<TransmissionReport>,
    steps: u32,
    elapsed: f64,
    impulse: [f64; 2],
    gear_impulse: [f64; 2],
    /// What the solver's contacts moved into each belt, N s.
    contact_impulse: [f64; 2],
    power_time: f64,
    burn_time: f64,
    held: [bool; 2],
    locked: bool,
    driving: bool,
    brakes_slide: bool,
    #[cfg(feature = "bitprobe")]
    assignments: usize,
    #[cfg(feature = "bitprobe")]
    rows: usize,
    #[cfg(feature = "bitprobe")]
    max_rows: usize,
    #[cfg(feature = "bitprobe")]
    max_assignments: usize,
    #[cfg(feature = "bitprobe")]
    pub(crate) belt_work: crate::bitprobe::BeltWorkProbe,
}

impl DriveTick {
    pub fn new(
        fp: &DriveConstruction,
        tp: &TransmissionParams,
        mut state: DriveState,
        input: &TransmissionInput,
    ) -> Self {
        let orders = prepare_orders(fp, tp, &mut state.transmission, input);
        Self::from_orders(state, orders)
    }

    fn from_orders(state: DriveState, orders: Orders) -> Self {
        Self {
            state,
            initial: state,
            contacts_started: false,
            orders,
            warm: super::super::block::WarmStart::default(),
            last: None,
            steps: 0,
            elapsed: 0.0,
            impulse: [0.0; 2],
            gear_impulse: [0.0; 2],
            contact_impulse: [0.0; 2],
            power_time: 0.0,
            burn_time: 0.0,
            held: [true; 2],
            locked: true,
            driving: false,
            brakes_slide: false,
            #[cfg(feature = "bitprobe")]
            assignments: 0,
            #[cfg(feature = "bitprobe")]
            rows: 0,
            #[cfg(feature = "bitprobe")]
            max_rows: 0,
            #[cfg(feature = "bitprobe")]
            max_assignments: 0,
            #[cfg(feature = "bitprobe")]
            belt_work: crate::bitprobe::BeltWorkProbe {
                start_speeds: state.speeds,
                ..Default::default()
            },
        }
    }

    /// One interval of `h` s with no solver, `faces` the solver's contacts' force on each belt (N).
    pub fn advance(
        &mut self,
        fp: &DriveConstruction,
        tp: &TransmissionParams,
        faces: [f64; 2],
        h: f32,
    ) {
        let contacts = faces.map(|force| force * f64::from(h));
        let report = super::advance(
            fp,
            tp,
            &mut self.state,
            &self.orders,
            contacts,
            &mut self.warm,
            h,
        );
        self.record(report, h);
    }

    /// The mean force the solver's contacts put on each belt over the intervals so far, N.
    pub(crate) fn faces(&self) -> [f64; 2] {
        self.contact_impulse.map(|moved| moved / self.elapsed)
    }

    fn record(&mut self, report: TransmissionReport, h: f32) {
        let dt = f64::from(h);
        self.elapsed += dt;
        self.steps += 1;
        for i in 0..2 {
            self.impulse[i] += f64::from(report.forces[i]) * dt;
            self.gear_impulse[i] += f64::from(report.gear_forces[i]) * dt;
            self.held[i] &= report.held[i];
        }
        self.power_time += f64::from(report.power_available) * dt;
        self.burn_time += f64::from(report.burn) * dt;
        self.locked &= report.locked;
        self.driving |= report.driving;
        self.brakes_slide |= report.brakes_slide;
        #[cfg(feature = "bitprobe")]
        {
            self.assignments += report.assignments_tried;
            self.rows += report.rows;
            self.max_assignments = self.max_assignments.max(report.assignments_tried);
            self.max_rows = self.max_rows.max(report.rows);
            for i in 0..2 {
                // Work uses the mean speed of this interval: integral of a linear speed ramp.
                let travel = (f64::from(report.bitprobe.speeds[i])
                    + f64::from(report.next_speeds[i]))
                    * 0.5
                    * dt;
                self.belt_work.sprocket_work_j[i] += f64::from(report.forces[i]) * travel;
            }
        }
        self.last = Some(report);
    }

    pub(crate) fn prepare_contact(
        &mut self,
        fp: &DriveConstruction,
        tp: &TransmissionParams,
        h: f32,
        resting: bool,
    ) -> super::super::surface_motion::Coordinates {
        if !self.contacts_started {
            if resting {
                // The sleeping trial is a prediction. A real wake replays that interval once.
                let warm = std::mem::take(&mut self.warm);
                *self = Self::from_orders(self.initial, self.orders);
                self.warm = warm;
            }
            self.contacts_started = true;
        }
        super::super::surface_motion::Coordinates::drivetrain(
            super::prepare_advance(fp, tp, &self.state, &self.orders, h),
            self.warm.clone(),
        )
    }

    pub(crate) fn finish_contact(
        &mut self,
        tp: &TransmissionParams,
        coordinates: &super::super::surface_motion::Coordinates,
        h: f32,
    ) {
        let report = coordinates.finish(tp, &mut self.state, &mut self.warm, h);
        self.record(report, h);
        for (sum, moved) in (self.contact_impulse.iter_mut()).zip(coordinates.contact_impulses()) {
            *sum += moved;
        }
        #[cfg(feature = "bitprobe")]
        {
            self.belt_work.solver_work_j += coordinates.work();
        }
    }

    #[cfg(test)]
    pub(crate) fn input(&self) -> &TransmissionInput {
        &self.orders.controls.input
    }

    /// The intervals advanced so far, s, and how many.
    #[cfg(test)]
    pub(crate) fn advanced(&self) -> (f64, u32) {
        (self.elapsed, self.steps)
    }

    /// The latest interval's own report.
    #[cfg(test)]
    pub(crate) fn last(&self) -> &TransmissionReport {
        self.last
            .as_ref()
            .expect("an advanced drivetrain has a latest interval")
    }

    pub fn report(&self, substeps: u32) -> TransmissionReport {
        assert_eq!(
            self.steps, substeps,
            "a prepared drivetrain advances exactly once per physics substep"
        );
        let mut report = self.last.expect("a physics tick has at least one substep");
        let mean = |impulse: f64| (impulse / self.elapsed) as f32;
        report.forces = self.impulse.map(mean);
        report.gear_forces = self.gear_impulse.map(mean);
        report.power_available = (self.power_time / self.elapsed) as f32;
        report.burn = (self.burn_time / self.elapsed) as f32;
        report.held = self.held;
        report.locked = self.locked;
        report.driving = self.driving;
        report.brakes_slide = self.brakes_slide;
        #[cfg(feature = "bitprobe")]
        {
            report.assignments_tried = self.assignments;
            report.rows = self.rows;
            report.bitprobe.assignments_tried = self.assignments + self.orders.candidates;
            report.bitprobe.mechanical_assignments = self.assignments;
            report.bitprobe.mechanical_rows = self.rows;
            report.bitprobe.mechanical_advances = self.steps as usize;
            report.bitprobe.max_substep_assignments = self.max_assignments;
            report.bitprobe.max_substep_rows = self.max_rows;
            report.bitprobe.belt_work = self.belt_work;
            report.bitprobe.driving = self.driving;
            report.bitprobe.brakes_slide = self.brakes_slide;
        }
        report
    }
}
