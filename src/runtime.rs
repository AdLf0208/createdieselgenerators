//! Pure diesel-engine rules for slice 1 (no `mod_api` types).
//!
//! Upstream numbers (Create Diesel Generators 1.21.1-1.3.16, normal engine,
//! diesel fuel — `fuel_type/diesel.json`): the tank holds 1,000 mB, the burn
//! rate is 0.05 mB/tick (one whole millibucket drained every 20 ticks), the
//! generated speed is 96 RPM and the stress capacity ("strength") is 6,144.
//! Slice 1 is the brief's gate-decided standalone subset: the same tank and
//! burn, converted to a Forge Energy buffer at [`FE_PER_TICK`] (a port-defined
//! slice-1 conversion, recorded as a deviation in `notes.md` — upstream
//! engines output Create rotation, not FE).

/// Upstream normal-tank capacity in millibuckets.
pub const TANK_CAPACITY_MB: i64 = 1_000;
/// Upstream diesel burn rate, in thousandths of a millibucket per tick
/// (0.05 mB/tick).
pub const BURN_MILLI_MB_PER_TICK: i64 = 50;
/// One whole millibucket, in thousandths.
pub const MILLI_PER_MB: i64 = 1_000;
/// Upstream normal-engine speed on diesel, RPM (recorded; the kinetic output
/// itself is `blocked(parent-surface)` in this slice).
pub const DIESEL_SPEED_RPM: i64 = 96;
/// Upstream normal-engine stress capacity on diesel (recorded, not ported).
pub const DIESEL_STRENGTH: i64 = 6_144;
/// Slice-1 standalone FE conversion: FE produced per burning tick. Port-defined
/// (20 burning ticks drain 1 mB, so one millibucket of diesel yields 200 FE).
pub const FE_PER_TICK: i64 = 10;
/// The slice-1 FE buffer capacity.
pub const FE_CAPACITY: i64 = 100_000;
/// One bucket of fuel, in millibuckets.
pub const BUCKET_MB: i64 = 1_000;

/// One engine's slice-1 state: tank contents, the sub-millibucket burn debt
/// (thousandths of a millibucket, as upstream's `fuelDebt`), and the FE buffer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineState {
    pub fuel_mb: i64,
    pub debt_milli_mb: i64,
    pub fe: i64,
}

impl EngineState {
    /// One server tick of burning, upstream's debt rule: while fuel remains,
    /// accumulate the burn debt, drain whole millibuckets as the debt crosses
    /// them, and generate FE for the tick. No fuel: nothing moves.
    pub fn tick(&mut self) {
        if self.fuel_mb <= 0 {
            return;
        }
        self.debt_milli_mb += BURN_MILLI_MB_PER_TICK;
        while self.debt_milli_mb >= MILLI_PER_MB && self.fuel_mb > 0 {
            self.debt_milli_mb -= MILLI_PER_MB;
            self.fuel_mb -= 1;
        }
        if self.fuel_mb == 0 {
            self.debt_milli_mb = 0;
        }
        self.fe = (self.fe + FE_PER_TICK).min(FE_CAPACITY);
    }

    /// Fill the tank by up to `mb`, clamped exactly at capacity; returns the
    /// amount actually accepted.
    pub fn fill(&mut self, mb: i64) -> i64 {
        let accepted = mb.clamp(0, TANK_CAPACITY_MB - self.fuel_mb);
        self.fuel_mb += accepted;
        accepted
    }

    /// Whether a whole bucket fits the tank right now (upstream's fluid
    /// handler moves a bucket only when the whole transfer fits).
    pub fn bucket_fits(&self) -> bool {
        self.fuel_mb + BUCKET_MB <= TANK_CAPACITY_MB
    }

    /// Set the FE buffer (harness/readout writes), clamped to `[0, FE_CAPACITY]`.
    pub fn set_fe(&mut self, amount: i64) {
        self.fe = amount.clamp(0, FE_CAPACITY);
    }

    /// Set the tank contents (harness writes), clamped to `[0, TANK_CAPACITY_MB]`.
    pub fn set_fuel(&mut self, amount: i64) {
        self.fuel_mb = amount.clamp(0, TANK_CAPACITY_MB);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fuel_produces_no_fe() {
        let mut s = EngineState::default();
        for _ in 0..40 {
            s.tick();
        }
        assert_eq!(s.fe, 0, "no fuel must generate no FE");
        assert_eq!(s.fuel_mb, 0);
    }

    #[test]
    fn diesel_burns_one_mb_per_twenty_ticks_and_makes_fe() {
        let mut s = EngineState {
            fuel_mb: 1_000,
            ..Default::default()
        };
        s.tick();
        assert_eq!(s.fuel_mb, 1_000, "0.05 mB debt alone drains nothing yet");
        assert_eq!(s.fe, FE_PER_TICK);
        for _ in 1..20 {
            s.tick();
        }
        assert_eq!(s.fuel_mb, 999, "20 ticks at 0.05 mB/t drain exactly 1 mB");
        assert_eq!(s.fe, 20 * FE_PER_TICK);
        assert_eq!(s.debt_milli_mb, 0);
    }

    #[test]
    fn fe_clamps_exactly_at_capacity() {
        let mut s = EngineState {
            fuel_mb: 10,
            fe: FE_CAPACITY - 5,
            ..Default::default()
        };
        s.tick();
        assert_eq!(s.fe, FE_CAPACITY);
        s.tick();
        assert_eq!(s.fe, FE_CAPACITY, "a full buffer stays exactly full");
    }

    #[test]
    fn bucket_fill_clamps_exactly_at_tank_capacity() {
        let mut s = EngineState::default();
        assert!(s.bucket_fits());
        assert_eq!(s.fill(BUCKET_MB), BUCKET_MB);
        assert_eq!(s.fuel_mb, TANK_CAPACITY_MB);
        assert!(!s.bucket_fits());
        assert_eq!(s.fill(BUCKET_MB), 0, "a full tank accepts nothing more");

        let mut partial = EngineState {
            fuel_mb: 400,
            ..Default::default()
        };
        assert_eq!(partial.fill(1_000), 600);
        assert_eq!(partial.fuel_mb, TANK_CAPACITY_MB);
    }

    #[test]
    fn last_mb_burns_out_cleanly_without_going_negative() {
        let mut s = EngineState {
            fuel_mb: 1,
            debt_milli_mb: 950,
            ..Default::default()
        };
        for _ in 0..25 {
            s.tick();
        }
        assert_eq!(s.fuel_mb, 0);
        assert_eq!(
            s.fe, FE_PER_TICK,
            "only the tick that still had fuel counts"
        );
    }

    #[test]
    fn set_fe_and_set_fuel_clamp() {
        let mut s = EngineState::default();
        s.set_fe(FE_CAPACITY + 1);
        assert_eq!(s.fe, FE_CAPACITY);
        s.set_fe(-1);
        assert_eq!(s.fe, 0);
        s.set_fuel(TANK_CAPACITY_MB + 1);
        assert_eq!(s.fuel_mb, TANK_CAPACITY_MB);
    }
}
