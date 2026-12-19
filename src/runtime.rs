//! Pure diesel-engine rules (no `mod_api` types).
//!
//! Upstream numbers (Create Diesel Generators 1.21.1-1.3.16, `fuel_type/*.json`):
//! every engine tier burns every fuel at 0.05 mB/tick; each fuel has its own
//! speed/strength row per tier (diesel 96/6,144 normal, 96/8,192 modular,
//! 224/16,384 huge; biodiesel and gasoline 96/4,096, 96/6,144, 224/12,288;
//! ethanol 96/2,048, 96/3,072, 192/6,144; plant oil 74/2,048, 74/2,560,
//! 192/4,096 - all quoted in `notes.md`). Tank sizes are the upstream source
//! literals: 1,000 mB for the normal and modular engines, 100 mB for the huge one.
//!
//! The kinetic output is `blocked(parent-surface)` (Create's rotation network is
//! its own crate), so each engine runs the brief's gate-decided standalone FE
//! subset: the same tank and burn, converted to Forge Energy at
//! [`FE_BASE_PER_TICK`] for the 6,144-strength diesel row and scaled by each
//! (fuel, tier) row's upstream strength - a port-defined conversion, recorded as
//! a deviation in `notes.md`.

/// Base FE per burning tick at the 6,144-strength diesel row. Port-defined.
pub const FE_BASE_PER_TICK: i64 = 10;
/// The strength the FE conversion scales from (diesel, normal tier).
pub const STRENGTH_BASE: i64 = 6_144;
/// Upstream burn rate shared by every fuel, in thousandths of a millibucket per
/// tick (0.05 mB/tick).
pub const BURN_MILLI_MB_PER_TICK: i64 = 50;
/// One whole millibucket, in thousandths.
pub const MILLI_PER_MB: i64 = 1_000;
/// One bucket of fuel, in millibuckets.
pub const BUCKET_MB: i64 = 1_000;
/// The FE buffer capacity every tier shares (a port shape, not an upstream number).
pub const FE_CAPACITY: i64 = 100_000;

/// The three upstream engine tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineKind {
    Normal,
    Large,
    Huge,
}

impl EngineKind {
    /// This tier's tank capacity, mB (upstream source literals).
    pub const fn tank_mb(self) -> i64 {
        match self {
            Self::Normal | Self::Large => 1_000,
            Self::Huge => 100,
        }
    }
}

/// The five upstream fuel types (`fuel_type/*.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FuelKind {
    Diesel,
    Biodiesel,
    Gasoline,
    Ethanol,
    PlantOil,
}

impl FuelKind {
    /// Every fuel, in upstream jar order.
    pub const ALL: [Self; 5] = [
        Self::Diesel,
        Self::Biodiesel,
        Self::Gasoline,
        Self::Ethanol,
        Self::PlantOil,
    ];

    /// The readout name (the block's own spelling for plant oil).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Diesel => "diesel",
            Self::Biodiesel => "biodiesel",
            Self::Gasoline => "gasoline",
            Self::Ethanol => "ethanol",
            Self::PlantOil => "plant_oil",
        }
    }

    /// This port's fluid id for the fuel (the tank's saved `Fluid` string).
    pub const fn fluid_id(self) -> &'static str {
        match self {
            Self::Diesel => "createdieselgenerators:diesel",
            Self::Biodiesel => "createdieselgenerators:biodiesel",
            Self::Gasoline => "createdieselgenerators:gasoline",
            Self::Ethanol => "createdieselgenerators:ethanol",
            Self::PlantOil => "createdieselgenerators:plant_oil",
        }
    }

    /// The fuel's bucket item id.
    pub const fn bucket_id(self) -> &'static str {
        match self {
            Self::Diesel => "createdieselgenerators:diesel_bucket",
            Self::Biodiesel => "createdieselgenerators:biodiesel_bucket",
            Self::Gasoline => "createdieselgenerators:gasoline_bucket",
            Self::Ethanol => "createdieselgenerators:ethanol_bucket",
            Self::PlantOil => "createdieselgenerators:plant_oil_bucket",
        }
    }

    /// The fuel a bucket item id carries.
    pub fn from_bucket_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fuel| fuel.bucket_id() == id)
    }

    /// The fuel a tank fluid id carries (unknown fluids are not fuel).
    pub fn from_fluid_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fuel| fuel.fluid_id() == id)
    }

    /// The fuel named by a harness command word.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fuel| fuel.name() == name)
    }

    /// This fuel as the fluid a tank stores.
    pub const fn fluid(self) -> FluidKind {
        FluidKind::Fuel(self)
    }

    /// This fuel's upstream speed/strength row on one engine tier.
    pub const fn row(self, engine: EngineKind) -> FuelRow {
        use EngineKind::{Huge, Large, Normal};
        use FuelKind::{Biodiesel, Diesel, Ethanol, Gasoline, PlantOil};
        let (rpm, strength) = match (self, engine) {
            (Diesel, Normal) => (96, 6_144),
            (Diesel, Large) => (96, 8_192),
            (Diesel, Huge) => (224, 16_384),
            (Biodiesel, Normal) => (96, 4_096),
            (Biodiesel, Large) => (96, 6_144),
            (Biodiesel, Huge) => (224, 12_288),
            (Gasoline, Normal) => (96, 4_096),
            (Gasoline, Large) => (96, 6_144),
            (Gasoline, Huge) => (224, 12_288),
            (Ethanol, Normal) => (96, 2_048),
            (Ethanol, Large) => (96, 3_072),
            (Ethanol, Huge) => (192, 6_144),
            (PlantOil, Normal) => (74, 2_048),
            (PlantOil, Large) => (74, 2_560),
            (PlantOil, Huge) => (192, 4_096),
        };
        FuelRow { rpm, strength }
    }
}

/// One upstream speed/strength row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FuelRow {
    pub rpm: i64,
    pub strength: i64,
}

/// Every fluid this port registers: the five fuels, crude oil (a fluid with no
/// `fuel_type` row - it never burns) and the sixteen coloured cements (world
/// fluids that harden into concrete).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FluidKind {
    Fuel(FuelKind),
    CrudeOil,
    Cement(CementColour),
}

impl FluidKind {
    /// Every registered fluid, the fuels first in upstream jar order.
    pub const ALL: [Self; 22] = [
        Self::Fuel(FuelKind::Diesel),
        Self::Fuel(FuelKind::Biodiesel),
        Self::Fuel(FuelKind::Gasoline),
        Self::Fuel(FuelKind::Ethanol),
        Self::Fuel(FuelKind::PlantOil),
        Self::CrudeOil,
        Self::Cement(CementColour::White),
        Self::Cement(CementColour::Orange),
        Self::Cement(CementColour::Magenta),
        Self::Cement(CementColour::LightBlue),
        Self::Cement(CementColour::Yellow),
        Self::Cement(CementColour::Lime),
        Self::Cement(CementColour::Pink),
        Self::Cement(CementColour::Gray),
        Self::Cement(CementColour::LightGray),
        Self::Cement(CementColour::Cyan),
        Self::Cement(CementColour::Purple),
        Self::Cement(CementColour::Blue),
        Self::Cement(CementColour::Brown),
        Self::Cement(CementColour::Green),
        Self::Cement(CementColour::Red),
        Self::Cement(CementColour::Black),
    ];

    /// The readout name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Fuel(fuel) => fuel.name(),
            Self::CrudeOil => "crude_oil",
            Self::Cement(colour) => colour.name(),
        }
    }

    /// This port's fluid id for the fluid (the tank's saved `Fluid` string).
    pub fn fluid_id(self) -> &'static str {
        match self {
            Self::Fuel(fuel) => fuel.fluid_id(),
            Self::CrudeOil => "createdieselgenerators:crude_oil",
            Self::Cement(colour) => colour.fluid_id(),
        }
    }

    /// The fluid's bucket item id.
    pub fn bucket_id(self) -> &'static str {
        match self {
            Self::Fuel(fuel) => fuel.bucket_id(),
            Self::CrudeOil => "createdieselgenerators:crude_oil_bucket",
            Self::Cement(colour) => colour.bucket_id(),
        }
    }

    /// The fluid a bucket item id carries.
    pub fn from_bucket_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fluid| fluid.bucket_id() == id)
    }

    /// The fluid a tank fluid id carries (unknown fluids are not registered).
    pub fn from_fluid_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fluid| fluid.fluid_id() == id)
    }

    /// The fluid named by a harness command word.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|fluid| fluid.name() == name)
    }

    /// The fuel this fluid burns as, if it is one: crude oil and cement have no
    /// `fuel_type` row and are `None`.
    pub const fn fuel(self) -> Option<FuelKind> {
        match self {
            Self::Fuel(fuel) => Some(fuel),
            Self::CrudeOil | Self::Cement(_) => None,
        }
    }
}

/// One (tier, fuel) combination's constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineSpec {
    /// Tank capacity, mB (upstream source literals).
    pub tank_mb: i64,
    /// Upstream generated speed, RPM (recorded; kinetic output blocked).
    pub rpm: i64,
    /// Upstream stress capacity (recorded; kinetic output blocked).
    pub strength: i64,
    /// The slice's FE per burning tick, scaled from the upstream strength.
    pub fe_per_tick: i64,
}

/// One engine tier burning one fuel: its tank, upstream row and FE rate.
pub fn spec(engine: EngineKind, fuel: FuelKind) -> EngineSpec {
    let row = fuel.row(engine);
    EngineSpec {
        tank_mb: engine.tank_mb(),
        rpm: row.rpm,
        strength: row.strength,
        fe_per_tick: FE_BASE_PER_TICK * row.strength / STRENGTH_BASE,
    }
}

/// One engine's state: tank contents and identity, the sub-millibucket burn
/// debt (thousandths of a millibucket, as upstream's `fuelDebt`), and the FE buffer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineState {
    pub fuel: Option<FuelKind>,
    pub fuel_mb: i64,
    pub debt_milli_mb: i64,
    pub fe: i64,
}

impl EngineState {
    /// One server tick of burning on `engine`, upstream's debt rule: while a
    /// known fuel remains, accumulate the burn debt, drain whole millibuckets
    /// as the debt crosses them, and generate that row's FE for the tick.
    /// No fuel: nothing moves.
    pub fn tick(&mut self, engine: EngineKind) {
        let Some(fuel) = self.fuel else { return };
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
            self.fuel = None;
        }
        self.fe = (self.fe + spec(engine, fuel).fe_per_tick).min(FE_CAPACITY);
    }

    /// Fill the tank with `fuel` by up to `mb`, clamped exactly at `tank_mb`;
    /// returns the amount accepted. A tank holding a different fuel refuses.
    pub fn fill(&mut self, fuel: FuelKind, mb: i64, tank_mb: i64) -> i64 {
        if self.fuel_mb > 0 && self.fuel != Some(fuel) {
            return 0;
        }
        let accepted = mb.clamp(0, tank_mb - self.fuel_mb);
        if accepted > 0 {
            self.fuel = Some(fuel);
            self.fuel_mb += accepted;
        }
        accepted
    }

    /// Whether a whole bucket fits the tank right now (upstream's fluid
    /// handler moves a bucket only when the whole transfer fits).
    pub fn bucket_fits(&self, tank_mb: i64) -> bool {
        self.fuel_mb + BUCKET_MB <= tank_mb
    }

    /// Set the FE buffer (harness/readout writes), clamped to `[0, FE_CAPACITY]`.
    pub fn set_fe(&mut self, amount: i64) {
        self.fe = amount.clamp(0, FE_CAPACITY);
    }

    /// Set the tank contents (harness writes), clamped to `[0, tank_mb]`.
    /// A positive write on an empty tank keeps the diesel default; zero clears
    /// the identity.
    pub fn set_fuel(&mut self, amount: i64, tank_mb: i64) {
        if amount > 0 && self.fuel.is_none() {
            self.fuel = Some(FuelKind::Diesel);
        }
        self.fuel_mb = amount.clamp(0, tank_mb);
        if self.fuel_mb == 0 {
            self.fuel = None;
        }
    }

    /// Set the tank fluid identity and contents (harness writes), clamped.
    pub fn set_tank(&mut self, fuel: FuelKind, amount: i64, tank_mb: i64) {
        self.fuel = Some(fuel);
        self.fuel_mb = amount.clamp(0, tank_mb);
        if self.fuel_mb == 0 {
            self.fuel = None;
        }
    }
}

/// The burner's upstream heat level (`BlazeBurnerBlock.HeatLevel`), the block
/// state's `blaze` property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blaze {
    None,
    Smouldering,
    Fading,
    Kindled,
    Seething,
}

impl Blaze {
    /// The block-state spelling.
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Smouldering => "smouldering",
            Self::Fading => "fading",
            Self::Kindled => "kindled",
            Self::Seething => "seething",
        }
    }

    /// Upstream `calculateHeatLevel`: 1.8 seething, 1.4 kindled, 1.2 fading,
    /// 1.0 smouldering, all inclusive; anything lower is none.
    pub fn from_heat_milli(heat_milli: i64) -> Self {
        if heat_milli >= 1_800 {
            Self::Seething
        } else if heat_milli >= 1_400 {
            Self::Kindled
        } else if heat_milli >= 1_200 {
            Self::Fading
        } else if heat_milli >= 1_000 {
            Self::Smouldering
        } else {
            Self::None
        }
    }
}

impl FuelKind {
    /// Upstream `burner_multiplier` from `fuel_type/*.json`, in thousandths
    /// (the jar's floats: diesel 0.6, biodiesel 0.5, gasoline 1.1, ethanol 0.9,
    /// plant oil 0.5).
    pub const fn burner_multiplier_milli(self) -> i64 {
        match self {
            Self::Diesel => 600,
            Self::Biodiesel => 500,
            Self::Gasoline => 1_100,
            Self::Ethanol => 900,
            Self::PlantOil => 500,
        }
    }
}

/// The burner's state: its 100 mB tank, the sub-millibucket burn debt (in
/// tenths of a milli-mB), the kinetic valve (a harness write here: the kinetic
/// speed that drives it upstream is `blocked(parent-surface)`), the redstone
/// power read from the world, and the last computed heat (upstream saves it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BurnerState {
    pub fuel: Option<FuelKind>,
    pub fuel_mb: i64,
    pub debt: i64,
    pub valve_milli: i64,
    pub redstone: i32,
    pub heat_milli: i64,
}

impl BurnerState {
    /// The tank capacity, upstream's `new SmartFluidTank(100, …)`.
    pub const TANK_MB: i64 = 100;
    /// Upstream's `heat = -1` when the burner gives no heat, in milli-heat.
    pub const OFF_HEAT: i64 = -1_000;

    /// `max(valveState, redstonePower * 4)`, in thousandths.
    pub fn state_milli(&self) -> i64 {
        self.valve_milli
            .clamp(0, 1_000)
            .max(i64::from(self.redstone.clamp(0, 15)) * 4_000)
    }

    /// The multiplier of the tank's fuel, or 0 when it holds none.
    pub fn multiplier_milli(&self) -> i64 {
        self.fuel.map_or(0, FuelKind::burner_multiplier_milli)
    }

    /// The block-state heat level this state gives.
    pub fn blaze(&self) -> Blaze {
        Blaze::from_heat_milli(self.heat_milli)
    }

    /// Whether the burner is lit (`heat > 0`).
    pub fn lit(&self) -> bool {
        self.heat_milli > 0
    }

    /// The comparator strength, upstream's `clamp(heat * 6, 0, 15)`.
    pub fn analog_output(&self) -> i32 {
        (self.heat_milli * 6 / 1_000).clamp(0, 15) as i32
    }

    /// One server tick: recompute the heat and drain fuel. Upstream's float
    /// `tick % (10 / state)` only ever drains when `10 / state` is a whole
    /// number, so the port implements its evident rate instead - `state / 10`
    /// mB per tick, as an exact debt in tenths of a milli-mB (recorded as an
    /// upstream defect fixed).
    pub fn tick(&mut self) {
        let state = self.state_milli();
        if self.fuel.is_none() || self.fuel_mb <= 0 || state == 0 {
            self.heat_milli = Self::OFF_HEAT;
            self.debt = 0;
            return;
        }
        self.heat_milli = (state + 1_000) * self.multiplier_milli() / 1_000;
        self.debt += state;
        while self.debt >= 10_000 && self.fuel_mb > 0 {
            self.debt -= 10_000;
            self.fuel_mb -= 1;
        }
        if self.fuel_mb == 0 {
            self.fuel = None;
            self.debt = 0;
        }
    }

    /// Fill the tank with `fuel` by up to `mb`, clamped exactly at the tank
    /// size; returns the amount accepted. A tank holding a different fuel
    /// refuses.
    pub fn fill(&mut self, fuel: FuelKind, mb: i64) -> i64 {
        if self.fuel_mb > 0 && self.fuel != Some(fuel) {
            return 0;
        }
        let accepted = mb.clamp(0, Self::TANK_MB - self.fuel_mb);
        if accepted > 0 {
            self.fuel = Some(fuel);
            self.fuel_mb += accepted;
        }
        accepted
    }

    /// Whether a whole bucket fits (upstream's handler moves one whole bucket
    /// or nothing; the 100 mB tank never fits one).
    pub fn bucket_fits(&self) -> bool {
        self.fuel_mb + BUCKET_MB <= Self::TANK_MB
    }

    /// Harness write of the kinetic valve, clamped to `[0, 1000]`.
    pub fn set_valve(&mut self, milli: i64) {
        self.valve_milli = milli.clamp(0, 1_000);
    }

    /// Harness write of the tank amount, clamped to `[0, 100]`; a positive
    /// write on an empty tank keeps the diesel default identity.
    pub fn set_fuel(&mut self, amount: i64) {
        if amount > 0 && self.fuel.is_none() {
            self.fuel = Some(FuelKind::Diesel);
        }
        self.fuel_mb = amount.clamp(0, Self::TANK_MB);
        if self.fuel_mb == 0 {
            self.fuel = None;
        }
    }

    /// Harness write of the tank identity and amount, clamped.
    pub fn set_tank(&mut self, fuel: FuelKind, amount: i64) {
        self.fuel = Some(fuel);
        self.fuel_mb = amount.clamp(0, Self::TANK_MB);
        if self.fuel_mb == 0 {
            self.fuel = None;
        }
    }
}

// --- fluid tanks: one pure type for every block's tank, sized by its capacity ---

/// One fluid tank's contents: the fluid identity and the amount, always within
/// `[0, CAPACITY_MB]` after any method here. The capacity is the const
/// parameter, so the canister (4,000 mB) and the oil barrel (8,000 mB) share
/// one implementation; the identity is any port fluid, fuel or not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TankState<const CAPACITY_MB: i64> {
    pub fluid: Option<FluidKind>,
    pub amount: i64,
}

/// The canister's upstream tank capacity, mB (`CDGConfig.CANISTER_CAPACITY`,
/// default 4,000). The Capacity enchantment's +1,000 per level is not ported:
/// the pin's fluid capability has one fixed size per block (recorded in
/// `notes.md` as `blocked(no per-instance tank capacity)`).
pub const CANISTER_CAPACITY_MB: i64 = 4_000;

/// The oil barrel's per-block capacity, mB: Create's `fluidTankCapacity`
/// default 8 buckets x 1000 (`CFluids.fluidTankCapacity = i(8, ...)`), which
/// `OilBarrelBlockEntity.getCapacityMultiplier` multiplies by 1000.
pub const BARREL_CAPACITY_MB: i64 = 8_000;

/// The canister's tank (4,000 mB).
pub type CanisterState = TankState<CANISTER_CAPACITY_MB>;
/// The oil barrel's single-block tank (8,000 mB).
pub type BarrelState = TankState<BARREL_CAPACITY_MB>;

impl<const CAP: i64> TankState<CAP> {
    /// This tank's capacity, mB.
    pub const CAPACITY_MB: i64 = CAP;

    /// Whether the tank holds nothing.
    pub fn is_empty(&self) -> bool {
        self.amount <= 0
    }

    /// Whether a whole 1,000 mB bucket fits right now.
    pub fn bucket_fits(&self) -> bool {
        self.amount + BUCKET_MB <= CAP
    }

    /// Whether a whole 1,000 mB bucket can be drained out.
    pub fn bucket_drainable(&self) -> bool {
        self.amount >= BUCKET_MB
    }

    /// The amount [`Self::fill`] would accept of `fluid` (0 for a different
    /// fluid in a non-empty tank).
    pub fn acceptable(&self, fluid: FluidKind, mb: i64) -> i64 {
        if self.amount > 0 && self.fluid != Some(fluid) {
            return 0;
        }
        mb.clamp(0, CAP - self.amount)
    }

    /// Fill the tank with `fluid` by up to `mb`, clamped exactly at the
    /// capacity; returns the amount accepted. A tank holding a different
    /// fluid refuses.
    pub fn fill(&mut self, fluid: FluidKind, mb: i64) -> i64 {
        let accepted = self.acceptable(fluid, mb);
        if accepted > 0 {
            self.fluid = Some(fluid);
            self.amount += accepted;
        }
        accepted
    }

    /// Drain up to `mb` whole millibuckets, returning the fluid and amount
    /// moved. The identity clears when the tank empties.
    pub fn drain(&mut self, mb: i64) -> (Option<FluidKind>, i64) {
        let moved = mb.clamp(0, self.amount);
        if moved == 0 {
            return (self.fluid, 0);
        }
        self.amount -= moved;
        let fluid = self.fluid;
        if self.amount == 0 {
            self.fluid = None;
        }
        (fluid, moved)
    }

    /// Drain exactly one bucket into an empty bucket; `None` (and no change)
    /// unless a whole bucket is present - the whole-transfer rule upstream's
    /// fluid handler applies.
    pub fn drain_bucket(&mut self) -> Option<FluidKind> {
        if !self.bucket_drainable() {
            return None;
        }
        let (fluid, moved) = self.drain(BUCKET_MB);
        debug_assert_eq!(moved, BUCKET_MB);
        fluid
    }

    /// Harness write of the amount, clamped; a positive write on an empty
    /// tank keeps the diesel default identity.
    pub fn set_amount(&mut self, mb: i64) {
        if mb > 0 && self.fluid.is_none() {
            self.fluid = Some(FuelKind::Diesel.fluid());
        }
        self.amount = mb.clamp(0, CAP);
        if self.amount == 0 {
            self.fluid = None;
        }
    }

    /// Harness write of the fluid identity and amount, clamped.
    pub fn set_tank(&mut self, fluid: FluidKind, mb: i64) {
        self.fluid = Some(fluid);
        self.amount = mb.clamp(0, CAP);
        if self.amount == 0 {
            self.fluid = None;
        }
    }
}

/// The block-state `color` value a dye item sets, or `None` for a non-dye item
/// (`OilBarrelBlock.OilBarrelColor.getForDyeColor`; the enum's spelling).
pub fn colour_for_dye(item_id: &str) -> Option<&'static str> {
    const DYE_COLOURS: [(&str, &str); 16] = [
        ("minecraft:white_dye", "white"),
        ("minecraft:orange_dye", "orange"),
        ("minecraft:magenta_dye", "magenta"),
        ("minecraft:light_blue_dye", "light_blue"),
        ("minecraft:yellow_dye", "yellow"),
        ("minecraft:lime_dye", "lime"),
        ("minecraft:pink_dye", "pink"),
        ("minecraft:gray_dye", "gray"),
        ("minecraft:light_gray_dye", "light_gray"),
        ("minecraft:cyan_dye", "cyan"),
        ("minecraft:purple_dye", "purple"),
        ("minecraft:blue_dye", "blue"),
        ("minecraft:brown_dye", "brown"),
        ("minecraft:green_dye", "green"),
        ("minecraft:red_dye", "red"),
        ("minecraft:black_dye", "black"),
    ];
    DYE_COLOURS
        .iter()
        .find(|(id, _)| *id == item_id)
        .map(|(_, colour)| *colour)
}

// --- lighter: upstream's fuel-carrying ignition tool (item family) ---

/// The lighter's base tank, mB: `CDGConfig.TOOL_CAPACITY` default 200. The
/// Capacity enchantment's +100 per level is not ported (the pin has one fixed
/// size per item tank).
pub const LIGHTER_CAPACITY_MB: i64 = 200;

/// Upstream `LighterState`, with its saved names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LighterMode {
    #[default]
    Closed,
    Open,
    OpenIgnited,
}

impl LighterMode {
    /// The saved name (`LighterState.getSerializedName`).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Open => "open",
            Self::OpenIgnited => "open_ignited",
        }
    }

    /// The mode a saved name carries.
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Closed, Self::Open, Self::OpenIgnited]
            .into_iter()
            .find(|mode| mode.name() == name)
    }
}

/// One lighter stack: its fluid tank and its open/ignited mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Lighter {
    pub mode: LighterMode,
    pub fluid: Option<FluidKind>,
    pub amount: i64,
}

impl Lighter {
    /// Whether the tank's fluid can burn: one of the five fuels with a
    /// `fuel_type` row (crude oil has none, and an empty tank has no fluid).
    pub fn is_flammable(&self) -> bool {
        self.fluid.and_then(FluidKind::fuel).is_some()
    }

    /// A saved read, clamped: the amount within the tank, and no fluid
    /// identity when the amount is zero.
    pub fn normalized(mode: LighterMode, fluid: Option<FluidKind>, amount: i64) -> Self {
        let amount = amount.clamp(0, LIGHTER_CAPACITY_MB);
        Self {
            mode,
            fluid: if amount == 0 { None } else { fluid },
            amount,
        }
    }

    /// Right-click (`LighterItem.use`): an open lighter closes; a closed one
    /// opens, igniting and spending 1 mB when its fluid can burn, unless the
    /// player sneaks (then it only opens).
    pub fn toggle(&mut self, sneaking: bool) {
        match self.mode {
            LighterMode::Closed => {
                if sneaking || !self.is_flammable() || self.amount <= 0 {
                    self.mode = LighterMode::Open;
                } else {
                    self.mode = LighterMode::OpenIgnited;
                    self.spend_one();
                }
            }
            LighterMode::Open | LighterMode::OpenIgnited => self.mode = LighterMode::Closed,
        }
    }

    /// A light action (campfire, candle, fire placement): only an ignited
    /// lighter does one; with fuel it spends 1 mB, and with none left it drops
    /// back to open (upstream lights the block, then answers `FAIL`).
    pub fn light(&mut self) -> bool {
        if self.mode != LighterMode::OpenIgnited {
            return false;
        }
        if self.amount > 0 {
            self.spend_one();
        } else {
            self.mode = LighterMode::Open;
        }
        true
    }

    /// Spend one millibucket; an empty tank loses its identity.
    pub fn spend_one(&mut self) {
        self.amount = (self.amount - 1).max(0);
        if self.amount == 0 {
            self.fluid = None;
        }
    }

    /// `LighterItem.inventoryTick`: an ignited lighter whose fluid cannot burn
    /// any more (spent, or never burnable) goes back to open.
    pub fn tick(&mut self) {
        if self.mode == LighterMode::OpenIgnited && !self.is_flammable() {
            self.mode = LighterMode::Open;
        }
    }

    /// Fill the tank, clamped at [`LIGHTER_CAPACITY_MB`]; a different fluid is
    /// refused while the tank is not empty. Returns the amount accepted.
    pub fn fill(&mut self, fluid: FluidKind, mb: i64) -> i64 {
        if self.amount > 0 && self.fluid != Some(fluid) {
            return 0;
        }
        let accepted = mb.clamp(0, LIGHTER_CAPACITY_MB - self.amount);
        if accepted > 0 {
            self.fluid = Some(fluid);
            self.amount += accepted;
        }
        accepted
    }

    /// A harness write of the tank identity and amount, clamped; zero clears.
    pub fn set_tank(&mut self, fluid: FluidKind, mb: i64) {
        self.fluid = Some(fluid);
        self.amount = mb.clamp(0, LIGHTER_CAPACITY_MB);
        if self.amount == 0 {
            self.fluid = None;
        }
    }
}

// --- chemical sprayer: upstream's fluid-spraying tool (item family) ---

/// The sprayer's base tank, mB: `CDGConfig.TOOL_CAPACITY` default 200, the same
/// `FueledToolItem` capacity as the lighter. The Capacity enchantment's +100
/// per level is not ported (the pin has one fixed size per item tank).
pub const SPRAYER_CAPACITY_MB: i64 = 200;
/// The plain hit's damage: upstream's projectile `hurt(generic(), 0.5f)`.
pub const SPRAY_HIT_DAMAGE: f32 = 0.5;
/// A fiery hit's damage: upstream's `hurt(inFire(), 2)`.
pub const SPRAY_FIRE_DAMAGE: f32 = 2.0;
/// The fire ticks a fiery hit adds: upstream's `setRemainingFireTicks(+100)`.
pub const SPRAY_FIRE_TICKS: i32 = 100;
/// How far a spray reaches, in blocks: port-defined (the upstream projectile
/// flies a few blocks before gravity; this port resolves the hit instantly).
pub const SPRAY_RANGE: f64 = 5.0;

/// What one spray's hit does, from `ChemicalSprayerProjectileEntity`'s
/// branches for the fluids this port registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprayEffect {
    /// Ignite the hit: 100 fire ticks and 2 in-fire damage (a fuel sprayed
    /// from the lighter variant - upstream's `fire` flag).
    Fire,
    /// A plain hit: 0.5 generic damage (the plain variant's fuel, crude oil,
    /// and every other fluid upstream has no special branch for).
    Damage,
}

/// One sprayer stack: its 200 mB tank.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sprayer {
    pub fluid: Option<FluidKind>,
    pub amount: i64,
}

impl Sprayer {
    /// Whether there is anything to spray.
    pub fn can_spray(&self) -> bool {
        self.amount > 0
    }

    /// A saved read, clamped: the amount within the tank, and no fluid
    /// identity when the amount is zero.
    pub fn normalized(fluid: Option<FluidKind>, amount: i64) -> Self {
        let amount = amount.clamp(0, SPRAYER_CAPACITY_MB);
        Self {
            fluid: if amount == 0 { None } else { fluid },
            amount,
        }
    }

    /// One spray: when the tank holds fluid, spends exactly one mB and answers
    /// what the hit does. The fiery branch is upstream's `fire` flag - a fuel
    /// (its `fuel_type` row's speed is non-zero) sprayed from the lighter
    /// variant; every other fluid is a plain hit.
    pub fn spray(&mut self, lighter: bool) -> Option<SprayEffect> {
        if self.amount <= 0 {
            return None;
        }
        let fluid = self.fluid?;
        let effect = if lighter && fluid.fuel().is_some() {
            SprayEffect::Fire
        } else {
            SprayEffect::Damage
        };
        self.amount -= 1;
        if self.amount == 0 {
            self.fluid = None;
        }
        Some(effect)
    }

    /// Fill the tank, clamped at [`SPRAYER_CAPACITY_MB`]; a different fluid is
    /// refused while the tank is not empty. Returns the amount accepted.
    pub fn fill(&mut self, fluid: FluidKind, mb: i64) -> i64 {
        if self.amount > 0 && self.fluid != Some(fluid) {
            return 0;
        }
        let accepted = mb.clamp(0, SPRAYER_CAPACITY_MB - self.amount);
        if accepted > 0 {
            self.fluid = Some(fluid);
            self.amount += accepted;
        }
        accepted
    }

    /// A harness write of the tank identity and amount, clamped; zero clears.
    pub fn set_tank(&mut self, fluid: FluidKind, mb: i64) {
        self.fluid = Some(fluid);
        self.amount = mb.clamp(0, SPRAYER_CAPACITY_MB);
        if self.amount == 0 {
            self.fluid = None;
        }
    }
}

// --- cement: the sixteen coloured world fluids that harden into concrete ---

/// One cement colour's registered names and its fluid look's tint.
struct CementRow {
    /// Upstream's `DyeColor.getName()`: the vanilla concrete block's stem.
    dye: &'static str,
    /// The registered fluid and world block id (`<dye>_cement`).
    fluid: &'static str,
    /// The bucket item id (`<dye>_cement_bucket`).
    bucket: &'static str,
    /// The vanilla concrete block the source hardens into.
    concrete: &'static str,
    /// The opaque ARGB tint its fluid look draws with.
    tint: u32,
}

/// The 16 cement colours in the jar's `DyeColor.values()` order (white first,
/// black last): `CDGFluids.CONCRETE` registers `<dye>_cement` fluids, their
/// `<dye>_cement_bucket` buckets and a `ConcreteFluid` source that random-ticks
/// into `minecraft:<dye>_concrete`.
const CEMENT_ROWS: [CementRow; 16] = [
    CementRow {
        dye: "white",
        fluid: "createdieselgenerators:white_cement",
        bucket: "createdieselgenerators:white_cement_bucket",
        concrete: "minecraft:white_concrete",
        tint: 0xFFFF_FFFF,
    },
    CementRow {
        dye: "orange",
        fluid: "createdieselgenerators:orange_cement",
        bucket: "createdieselgenerators:orange_cement_bucket",
        concrete: "minecraft:orange_concrete",
        tint: 0xFFF9_801D,
    },
    CementRow {
        dye: "magenta",
        fluid: "createdieselgenerators:magenta_cement",
        bucket: "createdieselgenerators:magenta_cement_bucket",
        concrete: "minecraft:magenta_concrete",
        tint: 0xFFC7_4EBD,
    },
    CementRow {
        dye: "light_blue",
        fluid: "createdieselgenerators:light_blue_cement",
        bucket: "createdieselgenerators:light_blue_cement_bucket",
        concrete: "minecraft:light_blue_concrete",
        tint: 0xFF3A_B3DA,
    },
    CementRow {
        dye: "yellow",
        fluid: "createdieselgenerators:yellow_cement",
        bucket: "createdieselgenerators:yellow_cement_bucket",
        concrete: "minecraft:yellow_concrete",
        tint: 0xFFFE_D83D,
    },
    CementRow {
        dye: "lime",
        fluid: "createdieselgenerators:lime_cement",
        bucket: "createdieselgenerators:lime_cement_bucket",
        concrete: "minecraft:lime_concrete",
        tint: 0xFF80_C71F,
    },
    CementRow {
        dye: "pink",
        fluid: "createdieselgenerators:pink_cement",
        bucket: "createdieselgenerators:pink_cement_bucket",
        concrete: "minecraft:pink_concrete",
        tint: 0xFFF3_8BAA,
    },
    CementRow {
        dye: "gray",
        fluid: "createdieselgenerators:gray_cement",
        bucket: "createdieselgenerators:gray_cement_bucket",
        concrete: "minecraft:gray_concrete",
        tint: 0xFF47_4F52,
    },
    CementRow {
        dye: "light_gray",
        fluid: "createdieselgenerators:light_gray_cement",
        bucket: "createdieselgenerators:light_gray_cement_bucket",
        concrete: "minecraft:light_gray_concrete",
        tint: 0xFF9D_9D97,
    },
    CementRow {
        dye: "cyan",
        fluid: "createdieselgenerators:cyan_cement",
        bucket: "createdieselgenerators:cyan_cement_bucket",
        concrete: "minecraft:cyan_concrete",
        tint: 0xFF16_9C9C,
    },
    CementRow {
        dye: "purple",
        fluid: "createdieselgenerators:purple_cement",
        bucket: "createdieselgenerators:purple_cement_bucket",
        concrete: "minecraft:purple_concrete",
        tint: 0xFF89_32B8,
    },
    CementRow {
        dye: "blue",
        fluid: "createdieselgenerators:blue_cement",
        bucket: "createdieselgenerators:blue_cement_bucket",
        concrete: "minecraft:blue_concrete",
        tint: 0xFF3C_44AA,
    },
    CementRow {
        dye: "brown",
        fluid: "createdieselgenerators:brown_cement",
        bucket: "createdieselgenerators:brown_cement_bucket",
        concrete: "minecraft:brown_concrete",
        tint: 0xFF83_5432,
    },
    CementRow {
        dye: "green",
        fluid: "createdieselgenerators:green_cement",
        bucket: "createdieselgenerators:green_cement_bucket",
        concrete: "minecraft:green_concrete",
        tint: 0xFF5E_7C16,
    },
    CementRow {
        dye: "red",
        fluid: "createdieselgenerators:red_cement",
        bucket: "createdieselgenerators:red_cement_bucket",
        concrete: "minecraft:red_concrete",
        tint: 0xFFB0_2E26,
    },
    CementRow {
        dye: "black",
        fluid: "createdieselgenerators:black_cement",
        bucket: "createdieselgenerators:black_cement_bucket",
        concrete: "minecraft:black_concrete",
        tint: 0xFF1D_1D21,
    },
];

/// The 16 dye-coloured cements, in the jar's `DyeColor.values()` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CementColour {
    White,
    Orange,
    Magenta,
    LightBlue,
    Yellow,
    Lime,
    Pink,
    Gray,
    LightGray,
    Cyan,
    Purple,
    Blue,
    Brown,
    Green,
    Red,
    Black,
}

impl CementColour {
    /// Every cement colour, in the jar's order.
    pub const ALL: [Self; 16] = [
        Self::White,
        Self::Orange,
        Self::Magenta,
        Self::LightBlue,
        Self::Yellow,
        Self::Lime,
        Self::Pink,
        Self::Gray,
        Self::LightGray,
        Self::Cyan,
        Self::Purple,
        Self::Blue,
        Self::Brown,
        Self::Green,
        Self::Red,
        Self::Black,
    ];

    /// This colour's row.
    fn row(self) -> &'static CementRow {
        &CEMENT_ROWS[self as usize]
    }

    /// The readout name: the fluid id's path (`white_cement`).
    pub fn name(self) -> &'static str {
        let id = self.row().fluid;
        id.strip_prefix("createdieselgenerators:").unwrap_or(id)
    }

    /// Upstream's `DyeColor.getName()` (`white`, `light_blue`): the concrete stem.
    pub fn dye_name(self) -> &'static str {
        self.row().dye
    }

    /// The registered fluid and world block id.
    pub fn fluid_id(self) -> &'static str {
        self.row().fluid
    }

    /// The bucket item id.
    pub fn bucket_id(self) -> &'static str {
        self.row().bucket
    }

    /// The vanilla concrete block the source hardens into.
    pub fn concrete_id(self) -> &'static str {
        self.row().concrete
    }

    /// The fluid look's opaque ARGB tint.
    pub fn tint(self) -> u32 {
        self.row().tint
    }

    /// The colour whose fluid (or world block) is `id`.
    pub fn from_fluid_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|colour| colour.fluid_id() == id)
    }

    /// The colour whose bucket is `id`.
    pub fn from_bucket_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|colour| colour.bucket_id() == id)
    }

    /// The colour named by a harness command word.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|colour| colour.name() == name)
    }
}

/// Upstream `CDGFluids.CONCRETE` fluid properties: `tickRate(12)`.
pub const CEMENT_TICK_DELAY: i32 = 12;
/// Upstream `levelDecreasePerBlock(8)`.
pub const CEMENT_DROP_OFF_UPSTREAM: i32 = 8;
/// The pin's `WorldFluid::check` accepts drop-off 1..=7, so the declaration
/// carries the maximum 7 instead of upstream's 8 (recorded deviation: one
/// block of spread either way at these levels).
pub const CEMENT_DROP_OFF: i32 = 7;
/// Upstream `slopeFindDistance(1)`.
pub const CEMENT_SLOPE_FIND_DISTANCE: i32 = 1;

/// Upstream `ConcreteFluid.randomTick`: `random.nextInt(30) == 0`.
pub const HARDEN_BOUND: i32 = 30;

/// Whether one roll of [`HARDEN_BOUND`] hardens the cement.
pub fn hardens(draw: i32) -> bool {
    draw == 0
}

/// What one scheduled cement tick decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CementTick {
    /// A cement source: roll [`hardens`] and either set the concrete or tick again.
    Roll,
    /// Gone, or not a source: stop (upstream overrides `randomTick` only on its
    /// `Source` subclass, so flowing cement never hardens).
    Stop,
}

/// The tick decision: only a source of the cement block hardens.
pub fn cement_tick(is_cement: bool, source: bool) -> CementTick {
    if is_cement && source {
        CementTick::Roll
    } else {
        CementTick::Stop
    }
}

// --- the decorative content set: template-backed blocks ---

/// The asphalt family's upstream speed factor: `CDGBlocks` sets
/// `speedFactor(1.25f)` on `asphalt_block`, `asphalt_slab` and
/// `asphalt_stairs` (`SharedProperties::stone`). The pin's block file has no
/// speed-factor field, so a block part answers `block_speed_factor` instead.
pub const ASPHALT_SPEED_FACTOR: f32 = 1.25;

/// Whether yaw looks along the x axis (west or east), in Minecraft's angle
/// convention: 0 south, 90 west, 180 north, 270 east (the same quadrant rule
/// the burner's axis placement uses).
pub fn horizontal_axis_x(yaw: f32) -> bool {
    let yaw = yaw.rem_euclid(360.0);
    matches!(yaw as i32, 45..=134 | 225..=314)
}

/// Whether pitch looks more up or down than sideways: vanilla's nearest-view
/// direction is vertical at 45 degrees and beyond (the tie at exactly 45 goes
/// vertical, as vanilla's direction order does).
pub fn looks_vertical(pitch: f32) -> bool {
    pitch.abs() >= 45.0
}

/// `SheetMetalPanelBlock.getStateForPlacement`'s `roll`:
/// `nearestLookingDirection.getAxis().isVertical()
/// && getHorizontalDirection().getAxis() == Direction.Axis.X`.
pub fn panel_roll(yaw: f32, pitch: f32) -> bool {
    looks_vertical(pitch) && horizontal_axis_x(yaw)
}

/// The count a slab drops: the jar's double-slab loot gives two. The pin does
/// not evaluate the jar's gated `set_count` (measured in game: one dropped),
/// so a double slab whose roll gave exactly one is lifted to two; anything
/// else (a single slab, an already-correct pin, an explosion-decayed zero)
/// keeps the rolled count.
pub fn slab_drop_count(type_: Option<&str>, rolled: u32) -> u32 {
    if type_ == Some("double") && rolled == 1 {
        2
    } else {
        rolled
    }
}

impl Default for BurnerState {
    fn default() -> Self {
        Self {
            fuel: None,
            fuel_mb: 0,
            debt: 0,
            valve_milli: 0,
            redstone: 0,
            heat_milli: Self::OFF_HEAT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fuel_produces_no_fe() {
        let mut s = EngineState::default();
        for _ in 0..40 {
            s.tick(EngineKind::Normal);
        }
        assert_eq!(s.fe, 0, "no fuel must generate no FE");
        assert_eq!(s.fuel_mb, 0);
    }

    #[test]
    fn diesel_burns_one_mb_per_twenty_ticks_and_makes_fe() {
        let mut s = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 1_000,
            ..Default::default()
        };
        s.tick(EngineKind::Normal);
        assert_eq!(s.fuel_mb, 1_000, "0.05 mB debt alone drains nothing yet");
        assert_eq!(s.fe, FE_BASE_PER_TICK);
        for _ in 1..20 {
            s.tick(EngineKind::Normal);
        }
        assert_eq!(s.fuel_mb, 999, "20 ticks at 0.05 mB/t drain exactly 1 mB");
        assert_eq!(s.fe, 20 * FE_BASE_PER_TICK);
        assert_eq!(s.debt_milli_mb, 0);
    }

    #[test]
    fn fe_clamps_exactly_at_capacity() {
        let mut s = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 10,
            fe: FE_CAPACITY - 5,
            ..Default::default()
        };
        s.tick(EngineKind::Normal);
        assert_eq!(s.fe, FE_CAPACITY);
        s.tick(EngineKind::Normal);
        assert_eq!(s.fe, FE_CAPACITY, "a full buffer stays exactly full");
    }

    #[test]
    fn bucket_fill_clamps_exactly_at_tank_capacity() {
        let tank = EngineKind::Normal.tank_mb();
        let mut s = EngineState::default();
        assert!(s.bucket_fits(tank));
        assert_eq!(s.fill(FuelKind::Diesel, BUCKET_MB, tank), BUCKET_MB);
        assert_eq!(s.fuel_mb, tank);
        assert!(!s.bucket_fits(tank));
        assert_eq!(
            s.fill(FuelKind::Diesel, BUCKET_MB, tank),
            0,
            "a full tank accepts nothing more"
        );

        let mut partial = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 400,
            ..Default::default()
        };
        assert_eq!(partial.fill(FuelKind::Diesel, 1_000, tank), 600);
        assert_eq!(partial.fuel_mb, tank);
    }

    #[test]
    fn last_mb_burns_out_cleanly_without_going_negative() {
        let mut s = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 1,
            debt_milli_mb: 950,
            ..Default::default()
        };
        for _ in 0..25 {
            s.tick(EngineKind::Normal);
        }
        assert_eq!(s.fuel_mb, 0);
        assert_eq!(
            s.fe, FE_BASE_PER_TICK,
            "only the tick that still had fuel counts"
        );
    }

    #[test]
    fn set_fe_and_set_fuel_clamp() {
        let tank = EngineKind::Normal.tank_mb();
        let mut s = EngineState::default();
        s.set_fe(FE_CAPACITY + 1);
        assert_eq!(s.fe, FE_CAPACITY);
        s.set_fe(-1);
        assert_eq!(s.fe, 0);
        s.set_fuel(tank + 1, tank);
        assert_eq!(s.fuel_mb, tank);
        assert_eq!(
            s.fuel,
            Some(FuelKind::Diesel),
            "an empty tank defaults to diesel on a positive write"
        );
        s.set_fuel(0, tank);
        assert_eq!(s.fuel, None);
    }

    // --- topup: the modular and huge tiers on the same tank/burn/FE shape ---

    #[test]
    fn engine_tiers_carry_their_upstream_fe_rates() {
        let mut large = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 1_000,
            ..Default::default()
        };
        let mut huge = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            ..Default::default()
        };
        for _ in 0..20 {
            large.tick(EngineKind::Large);
            huge.tick(EngineKind::Huge);
        }
        assert_eq!(large.fe, 20 * 13, "modular row 8192 strength -> 13 FE/tick");
        assert_eq!(huge.fe, 20 * 26, "huge row 16384 strength -> 26 FE/tick");
        assert_eq!(large.fuel_mb, 999, "modular burns 0.05 mB/tick like normal");
        assert_eq!(huge.fuel_mb, 99, "huge burns 0.05 mB/tick too");
    }

    #[test]
    fn huge_tank_holds_one_hundred_millibuckets_and_refuses_a_bucket() {
        let tank = EngineKind::Huge.tank_mb();
        let mut s = EngineState::default();
        assert!(!s.bucket_fits(tank), "a 1,000 mB bucket never fits 100 mB");
        assert_eq!(
            s.fill(FuelKind::Diesel, BUCKET_MB, tank),
            100,
            "fill takes what fits, clamped"
        );
        assert_eq!(s.fuel_mb, 100);
        assert_eq!(
            s.fill(FuelKind::Diesel, BUCKET_MB, tank),
            0,
            "a full huge tank accepts nothing"
        );
    }

    #[test]
    fn modular_tank_matches_the_normal_one() {
        let tank = EngineKind::Large.tank_mb();
        let mut s = EngineState::default();
        assert!(s.bucket_fits(tank));
        assert_eq!(s.fill(FuelKind::Diesel, BUCKET_MB, tank), BUCKET_MB);
        assert!(
            !s.bucket_fits(tank),
            "one bucket fills the 1,000 mB modular tank"
        );
    }

    // --- fuel family: every upstream fuel_type row, exact ---

    #[test]
    fn every_fuel_row_matches_the_jar_table() {
        // Quoted from the jar's data/createdieselgenerators/createdieselgenerators/
        // fuel_type/*.json (gate-fuel.log): (rpm, strength) per (fuel, engine).
        use EngineKind::{Huge, Large, Normal};
        use FuelKind::{Biodiesel, Diesel, Ethanol, Gasoline, PlantOil};
        let rows = [
            (Diesel, Normal, 96, 6_144),
            (Diesel, Large, 96, 8_192),
            (Diesel, Huge, 224, 16_384),
            (Biodiesel, Normal, 96, 4_096),
            (Biodiesel, Large, 96, 6_144),
            (Biodiesel, Huge, 224, 12_288),
            (Gasoline, Normal, 96, 4_096),
            (Gasoline, Large, 96, 6_144),
            (Gasoline, Huge, 224, 12_288),
            (Ethanol, Normal, 96, 2_048),
            (Ethanol, Large, 96, 3_072),
            (Ethanol, Huge, 192, 6_144),
            (PlantOil, Normal, 74, 2_048),
            (PlantOil, Large, 74, 2_560),
            (PlantOil, Huge, 192, 4_096),
        ];
        for (fuel, engine, rpm, strength) in rows {
            let row = fuel.row(engine);
            assert_eq!(
                (row.rpm, row.strength),
                (rpm, strength),
                "{fuel:?} on {engine:?}"
            );
        }
    }

    #[test]
    fn fe_rates_scale_from_each_fuels_strength() {
        use EngineKind::{Huge, Large, Normal};
        use FuelKind::{Biodiesel, Diesel, Ethanol, Gasoline, PlantOil};
        // floor(10 * strength / 6144) - the port-defined conversion.
        let rates = [
            (Diesel, Normal, 10),
            (Diesel, Large, 13),
            (Diesel, Huge, 26),
            (Biodiesel, Normal, 6),
            (Biodiesel, Large, 10),
            (Biodiesel, Huge, 20),
            (Gasoline, Normal, 6),
            (Gasoline, Large, 10),
            (Gasoline, Huge, 20),
            (Ethanol, Normal, 3),
            (Ethanol, Large, 5),
            (Ethanol, Huge, 10),
            (PlantOil, Normal, 3),
            (PlantOil, Large, 4),
            (PlantOil, Huge, 6),
        ];
        for (fuel, engine, rate) in rates {
            assert_eq!(
                spec(engine, fuel).fe_per_tick,
                rate,
                "{fuel:?} on {engine:?}"
            );
        }
    }

    #[test]
    fn bucket_and_fluid_ids_map_to_every_fuel() {
        for fuel in FuelKind::ALL {
            assert_eq!(FuelKind::from_bucket_id(fuel.bucket_id()), Some(fuel));
            assert_eq!(FuelKind::from_fluid_id(fuel.fluid_id()), Some(fuel));
            assert_eq!(FuelKind::from_name(fuel.name()), Some(fuel));
        }
        assert_eq!(FuelKind::from_bucket_id("minecraft:bucket"), None);
        assert_eq!(FuelKind::from_fluid_id("minecraft:water"), None);
        assert_eq!(FuelKind::from_name("nope"), None);
    }

    #[test]
    fn tank_refuses_a_different_fuel_and_accepts_the_same_one() {
        let tank = EngineKind::Normal.tank_mb();
        let mut s = EngineState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 500,
            ..Default::default()
        };
        assert_eq!(
            s.fill(FuelKind::Biodiesel, BUCKET_MB, tank),
            0,
            "a tank holding diesel refuses biodiesel"
        );
        assert_eq!(s.fuel_mb, 500);
        assert_eq!(s.fill(FuelKind::Diesel, 200, tank), 200);
        // Once drained empty, another fuel is accepted.
        s.set_fuel(0, tank);
        assert_eq!(s.fill(FuelKind::Biodiesel, BUCKET_MB, tank), BUCKET_MB);
        assert_eq!(s.fuel, Some(FuelKind::Biodiesel));
    }

    #[test]
    fn biodiesel_burns_at_the_upstream_rate_with_its_own_fe() {
        let mut s = EngineState {
            fuel: Some(FuelKind::Biodiesel),
            fuel_mb: 1_000,
            ..Default::default()
        };
        for _ in 0..20 {
            s.tick(EngineKind::Normal);
        }
        assert_eq!(
            s.fuel_mb, 999,
            "0.05 mB/tick drains exactly 1 mB in 20 ticks"
        );
        assert_eq!(s.fe, 20 * 6, "biodiesel normal row 4096 -> 6 FE/tick");
        assert_eq!(s.fuel, Some(FuelKind::Biodiesel));
    }

    #[test]
    fn burning_out_clears_the_tank_identity() {
        let mut s = EngineState {
            fuel: Some(FuelKind::PlantOil),
            fuel_mb: 1,
            ..Default::default()
        };
        s.tick(EngineKind::Normal);
        assert_eq!(s.fuel_mb, 1, "0.05 mB debt alone drains nothing yet");
        for _ in 0..20 {
            s.tick(EngineKind::Normal);
        }
        assert_eq!(s.fuel_mb, 0);
        assert_eq!(s.fuel, None, "an empty tank has no fuel identity");
        assert_eq!(s.debt_milli_mb, 0);
    }

    #[test]
    fn set_tank_sets_the_identity_and_clamps() {
        let tank = EngineKind::Huge.tank_mb();
        let mut s = EngineState::default();
        s.set_tank(FuelKind::Ethanol, 500, tank);
        assert_eq!(s.fuel, Some(FuelKind::Ethanol));
        assert_eq!(s.fuel_mb, 100, "huge tank clamps to its 100 mB");
        s.set_tank(FuelKind::Gasoline, 0, tank);
        assert_eq!(s.fuel, None, "an empty harness write leaves no identity");
    }

    // --- burner: the second block family, driven by redstone (kinetic valve
    // stays blocked(parent-surface)) ---

    #[test]
    fn burner_multiplier_rows_match_the_jar() {
        // data/createdieselgenerators/createdieselgenerators/fuel_type/*.json
        // `burner_multiplier`, in thousandths (diesel 0.6, biodiesel 0.5,
        // gasoline 1.1, ethanol 0.9, plant oil 0.5).
        let rows = [
            (FuelKind::Diesel, 600),
            (FuelKind::Biodiesel, 500),
            (FuelKind::Gasoline, 1_100),
            (FuelKind::Ethanol, 900),
            (FuelKind::PlantOil, 500),
        ];
        for (fuel, milli) in rows {
            assert_eq!(fuel.burner_multiplier_milli(), milli, "{fuel:?}");
        }
    }

    #[test]
    fn burner_heat_scales_the_valve_by_the_fuel_multiplier() {
        // heat = (valveOrRedstone + 1) * multiplier (upstream BurnerBlockEntity.tick).
        let heat = |fuel, valve| {
            let mut s = BurnerState {
                fuel: Some(fuel),
                fuel_mb: 100,
                valve_milli: valve,
                ..Default::default()
            };
            s.tick();
            s.heat_milli
        };
        assert_eq!(heat(FuelKind::Diesel, 1_000), 1_200);
        assert_eq!(heat(FuelKind::Biodiesel, 1_000), 1_000);
        assert_eq!(heat(FuelKind::Gasoline, 1_000), 2_200);
        assert_eq!(heat(FuelKind::Ethanol, 1_000), 1_800);
        assert_eq!(heat(FuelKind::PlantOil, 1_000), 1_000);
        assert_eq!(heat(FuelKind::Diesel, 500), 900);
        assert_eq!(heat(FuelKind::Gasoline, 500), 1_650);
        assert_eq!(heat(FuelKind::Diesel, 0), BurnerState::OFF_HEAT);
    }

    #[test]
    fn burner_redstone_power_is_four_per_level_and_wins_over_the_valve() {
        // valveOrRedstone = max(valve, redstone * 4).
        let mut s = BurnerState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            valve_milli: 1_000,
            redstone: 15,
            ..Default::default()
        };
        s.tick();
        assert_eq!(s.state_milli(), 60_000);
        assert_eq!(s.heat_milli, 36_600, "(60 + 1) * 0.6");
        s.redstone = 0;
        s.tick();
        assert_eq!(s.heat_milli, 1_200, "the valve drives it again");
    }

    #[test]
    fn burner_blaze_follows_the_upstream_heat_thresholds() {
        // 1.8 seething, 1.4 kindled, 1.2 fading, 1.0 smouldering (inclusive).
        let cases = [
            (999, Blaze::None),
            (1_000, Blaze::Smouldering),
            (1_199, Blaze::Smouldering),
            (1_200, Blaze::Fading),
            (1_399, Blaze::Fading),
            (1_400, Blaze::Kindled),
            (1_799, Blaze::Kindled),
            (1_800, Blaze::Seething),
            (36_600, Blaze::Seething),
        ];
        for (heat, want) in cases {
            assert_eq!(Blaze::from_heat_milli(heat), want, "heat {heat}");
        }
        assert_eq!(Blaze::from_heat_milli(BurnerState::OFF_HEAT), Blaze::None);
    }

    #[test]
    fn burner_lit_and_analog_output_follow_the_heat() {
        // redstoneOutput = clamp(heat * 6, 0, 15).
        let cases = [
            (FuelKind::Diesel, 1_000, 1_200, true, 7),
            (FuelKind::Gasoline, 1_000, 2_200, true, 13),
            (FuelKind::Ethanol, 1_000, 1_800, true, 10),
            (FuelKind::Biodiesel, 1_000, 1_000, true, 6),
        ];
        for (fuel, valve, heat, lit, analog) in cases {
            let mut s = BurnerState {
                fuel: Some(fuel),
                fuel_mb: 100,
                valve_milli: valve,
                ..Default::default()
            };
            s.tick();
            assert_eq!(s.heat_milli, heat, "{fuel:?}");
            assert_eq!(s.lit(), lit, "{fuel:?}");
            assert_eq!(s.analog_output(), analog, "{fuel:?}");
        }
        let mut cold = BurnerState::default();
        cold.tick();
        assert!(!cold.lit());
        assert_eq!(cold.analog_output(), 0);
    }

    #[test]
    fn burner_drains_at_the_state_proportional_rate() {
        // The intent of upstream's `tick % (10 / state) == 0`: state/10 mB/tick
        // (its float modulo only fires for whole divisors - fixed, see notes).
        let mut s = BurnerState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            valve_milli: 1_000,
            ..Default::default()
        };
        for _ in 0..20 {
            s.tick();
        }
        assert_eq!(s.fuel_mb, 98, "state 1.0 burns 0.1 mB/t: 2 mB in 20 ticks");
        assert_eq!(s.debt, 0);

        let mut half = BurnerState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            valve_milli: 500,
            ..Default::default()
        };
        for _ in 0..20 {
            half.tick();
        }
        assert_eq!(
            half.fuel_mb, 99,
            "state 0.5 burns 0.05 mB/t: 1 mB in 20 ticks"
        );
        assert_eq!(half.debt, 0);

        let mut powered = BurnerState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            redstone: 15,
            ..Default::default()
        };
        for _ in 0..2 {
            powered.tick();
        }
        assert_eq!(powered.fuel_mb, 88, "state 60 burns 6 mB/tick");
    }

    #[test]
    fn burner_tank_is_one_hundred_millibuckets_and_refuses_a_bucket() {
        let mut s = BurnerState::default();
        assert!(!s.bucket_fits());
        assert_eq!(s.fill(FuelKind::Diesel, BUCKET_MB), 100, "clamped to 100");
        assert_eq!(s.fuel_mb, 100);
        assert_eq!(
            s.fill(FuelKind::Diesel, 1),
            0,
            "a full tank accepts nothing"
        );
        s.set_fuel(0);
        assert_eq!(s.fuel, None);
        s.set_tank(FuelKind::Gasoline, 500);
        assert_eq!(s.fuel, Some(FuelKind::Gasoline));
        assert_eq!(s.fuel_mb, 100, "harness writes clamp to the tank");
    }

    // --- canister: the portable fluid tank (third block family) ---

    #[test]
    fn canister_fill_clamps_exactly_at_four_thousand() {
        let mut s = CanisterState::default();
        for _ in 0..4 {
            assert_eq!(s.fill(FuelKind::Diesel.fluid(), BUCKET_MB), BUCKET_MB);
        }
        assert_eq!(s.amount, CANISTER_CAPACITY_MB);
        assert!(!s.bucket_fits(), "a full canister fits no bucket");
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "a full canister accepts nothing"
        );
        // A partial write fills the remainder exactly.
        let mut half = CanisterState {
            fluid: Some(FuelKind::Diesel.fluid()),
            amount: 3_500,
        };
        assert_eq!(half.fill(FuelKind::Diesel.fluid(), BUCKET_MB), 500);
        assert_eq!(half.amount, CANISTER_CAPACITY_MB);
    }

    #[test]
    fn canister_refuses_a_different_fluid_until_drained() {
        let mut s = CanisterState::default();
        s.fill(FuelKind::Biodiesel.fluid(), 2_000);
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "a canister holding biodiesel refuses diesel"
        );
        assert_eq!(s.fluid, Some(FuelKind::Biodiesel.fluid()));
        assert_eq!(s.amount, 2_000);
        assert_eq!(s.drain(2_000), (Some(FuelKind::Biodiesel.fluid()), 2_000));
        assert_eq!(s.fluid, None, "an empty canister has no identity");
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), BUCKET_MB), BUCKET_MB);
        assert_eq!(s.fluid, Some(FuelKind::Diesel.fluid()));
    }

    #[test]
    fn canister_drains_only_whole_buckets_into_a_bucket() {
        let mut s = CanisterState {
            fluid: Some(FuelKind::Ethanol.fluid()),
            amount: 1_500,
        };
        assert_eq!(s.drain_bucket(), Some(FuelKind::Ethanol.fluid()));
        assert_eq!(s.amount, 500);
        assert!(!s.bucket_drainable(), "500 mB is not a whole bucket");
        assert_eq!(s.drain_bucket(), None, "a partial tank refuses the bucket");
        assert_eq!(s.amount, 500, "a refused drain moves nothing");
        assert_eq!(s.drain(500), (Some(FuelKind::Ethanol.fluid()), 500));
        assert_eq!(s.fluid, None);
    }

    #[test]
    fn canister_harness_writes_clamp_and_keep_the_identity_rules() {
        let mut s = CanisterState::default();
        s.set_amount(CANISTER_CAPACITY_MB + 1);
        assert_eq!(s.amount, CANISTER_CAPACITY_MB);
        assert_eq!(
            s.fluid,
            Some(FuelKind::Diesel.fluid()),
            "a positive write on an empty canister defaults to diesel"
        );
        s.set_amount(-5);
        assert_eq!(s.amount, 0);
        assert_eq!(s.fluid, None);
        s.set_tank(FuelKind::Gasoline.fluid(), 9_999);
        assert_eq!(s.fluid, Some(FuelKind::Gasoline.fluid()));
        assert_eq!(s.amount, CANISTER_CAPACITY_MB);
        s.set_tank(FuelKind::Gasoline.fluid(), 0);
        assert_eq!(s.fluid, None);
    }

    // --- oil barrel: the shared tank at the per-block 8,000 mB ---

    #[test]
    fn barrel_tank_clamps_at_eight_thousand() {
        let mut s = BarrelState::default();
        for _ in 0..8 {
            assert_eq!(s.fill(FuelKind::Diesel.fluid(), BUCKET_MB), BUCKET_MB);
        }
        assert_eq!(s.amount, BARREL_CAPACITY_MB);
        assert!(!s.bucket_fits(), "a full barrel fits no bucket");
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "a full barrel accepts nothing"
        );
    }

    #[test]
    fn barrel_refuses_a_different_fluid_and_drains_whole_buckets() {
        let mut s = BarrelState::default();
        s.fill(FuelKind::Biodiesel.fluid(), 2_000);
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "a barrel holding biodiesel refuses diesel"
        );
        assert_eq!(s.drain_bucket(), Some(FuelKind::Biodiesel.fluid()));
        assert_eq!(s.amount, 1_000);
        assert_eq!(s.drain_bucket(), Some(FuelKind::Biodiesel.fluid()));
        assert_eq!(s.fluid, None, "an empty barrel has no identity");
        assert_eq!(s.drain_bucket(), None, "an empty barrel gives no bucket");
    }

    #[test]
    fn barrel_harness_writes_clamp() {
        let mut s = BarrelState::default();
        s.set_amount(BARREL_CAPACITY_MB + 1);
        assert_eq!(s.amount, BARREL_CAPACITY_MB);
        assert_eq!(
            s.fluid,
            Some(FuelKind::Diesel.fluid()),
            "a positive write on an empty barrel defaults to diesel"
        );
        s.set_tank(FuelKind::Gasoline.fluid(), 9_999);
        assert_eq!(s.fluid, Some(FuelKind::Gasoline.fluid()));
        assert_eq!(s.amount, BARREL_CAPACITY_MB);
        s.set_tank(FuelKind::Gasoline.fluid(), 0);
        assert_eq!(s.fluid, None);
    }

    #[test]
    fn dye_colours_map_every_dye_item() {
        let rows = [
            ("minecraft:white_dye", "white"),
            ("minecraft:orange_dye", "orange"),
            ("minecraft:magenta_dye", "magenta"),
            ("minecraft:light_blue_dye", "light_blue"),
            ("minecraft:yellow_dye", "yellow"),
            ("minecraft:lime_dye", "lime"),
            ("minecraft:pink_dye", "pink"),
            ("minecraft:gray_dye", "gray"),
            ("minecraft:light_gray_dye", "light_gray"),
            ("minecraft:cyan_dye", "cyan"),
            ("minecraft:purple_dye", "purple"),
            ("minecraft:blue_dye", "blue"),
            ("minecraft:brown_dye", "brown"),
            ("minecraft:green_dye", "green"),
            ("minecraft:red_dye", "red"),
            ("minecraft:black_dye", "black"),
        ];
        for (item, colour) in rows {
            assert_eq!(colour_for_dye(item), Some(colour), "{item}");
        }
        assert_eq!(colour_for_dye("minecraft:bucket"), None);
        assert_eq!(colour_for_dye("createdieselgenerators:diesel"), None);
    }

    #[test]
    fn canister_and_barrel_are_one_tank_type_at_their_own_capacities() {
        assert_eq!(CanisterState::CAPACITY_MB, CANISTER_CAPACITY_MB);
        assert_eq!(BarrelState::CAPACITY_MB, BARREL_CAPACITY_MB);
        assert_eq!(BARREL_CAPACITY_MB, 8_000, "Create's 8 buckets per block");
    }

    // --- crude oil: a non-fuel fluid on the shared tank type ---

    #[test]
    fn crude_oil_is_a_fluid_but_not_a_fuel() {
        assert_eq!(FluidKind::CrudeOil.name(), "crude_oil");
        assert_eq!(
            FluidKind::CrudeOil.fluid_id(),
            "createdieselgenerators:crude_oil"
        );
        assert_eq!(
            FluidKind::CrudeOil.bucket_id(),
            "createdieselgenerators:crude_oil_bucket"
        );
        assert_eq!(
            FluidKind::CrudeOil.fuel(),
            None,
            "crude oil has no fuel row"
        );
        for fuel in FuelKind::ALL {
            assert_eq!(FluidKind::Fuel(fuel).fuel(), Some(fuel), "{fuel:?}");
        }
    }

    #[test]
    fn every_registered_fluid_maps_its_ids_and_names() {
        assert_eq!(
            FluidKind::ALL.len(),
            22,
            "five fuels + crude oil + 16 cements"
        );
        for fluid in FluidKind::ALL {
            assert_eq!(FluidKind::from_fluid_id(fluid.fluid_id()), Some(fluid));
            assert_eq!(FluidKind::from_bucket_id(fluid.bucket_id()), Some(fluid));
            assert_eq!(FluidKind::from_name(fluid.name()), Some(fluid));
        }
        assert_eq!(FluidKind::from_bucket_id("minecraft:bucket"), None);
        assert_eq!(FluidKind::from_fluid_id("minecraft:water"), None);
        assert_eq!(FluidKind::from_name("nope"), None);
    }

    #[test]
    fn barrel_takes_crude_oil_and_refuses_a_fuel_until_drained() {
        let mut s = BarrelState::default();
        assert_eq!(s.fill(FluidKind::CrudeOil, BUCKET_MB), BUCKET_MB);
        assert_eq!(s.fluid, Some(FluidKind::CrudeOil));
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "a barrel holding crude oil refuses diesel"
        );
        assert_eq!(s.amount, BUCKET_MB);
        assert_eq!(s.drain_bucket(), Some(FluidKind::CrudeOil));
        assert_eq!(s.fluid, None, "an empty barrel has no identity");
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), BUCKET_MB), BUCKET_MB);
    }

    #[test]
    fn canister_takes_crude_oil_too() {
        let mut s = CanisterState::default();
        assert_eq!(s.fill(FluidKind::CrudeOil, BUCKET_MB), BUCKET_MB);
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), BUCKET_MB),
            0,
            "the canister refuses a different fluid while it holds crude oil"
        );
        assert_eq!(s.drain_bucket(), Some(FluidKind::CrudeOil));
        assert_eq!(s.fluid, None);
    }

    #[test]
    fn burner_valve_write_clamps_and_drives_the_heat() {
        let mut s = BurnerState {
            fuel: Some(FuelKind::Diesel),
            fuel_mb: 100,
            ..Default::default()
        };
        s.set_valve(5_000);
        assert_eq!(s.valve_milli, 1_000);
        s.set_valve(-3);
        assert_eq!(s.valve_milli, 0);
        s.set_valve(750);
        s.tick();
        assert_eq!(s.heat_milli, 1_050, "(0.75 + 1) * 0.6");
    }

    // --- lighter: the fuel-carrying ignition tool (item family) ---

    #[test]
    fn lighter_starts_closed_and_empty() {
        let s = Lighter::default();
        assert_eq!(s.mode, LighterMode::Closed);
        assert_eq!(s.fluid, None);
        assert_eq!(s.amount, 0);
        assert!(!s.is_flammable());
    }

    #[test]
    fn lighter_toggles_open_and_closed_without_fuel() {
        let mut s = Lighter::default();
        s.toggle(false);
        assert_eq!(
            s.mode,
            LighterMode::Open,
            "an empty lighter opens but cannot ignite"
        );
        s.toggle(false);
        assert_eq!(s.mode, LighterMode::Closed);
    }

    #[test]
    fn lighter_ignites_on_a_burnable_fluid_and_spends_one_mb() {
        let mut s = Lighter::default();
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), 100), 100);
        s.toggle(false);
        assert_eq!(s.mode, LighterMode::OpenIgnited);
        assert_eq!(s.amount, 99, "opening and igniting spends 1 mB");
        s.toggle(false);
        assert_eq!(s.mode, LighterMode::Closed);
        assert_eq!(s.amount, 99, "closing spends nothing");
    }

    #[test]
    fn lighter_sneaking_open_does_not_ignite() {
        let mut s = Lighter::default();
        s.fill(FuelKind::Diesel.fluid(), 100);
        s.toggle(true);
        assert_eq!(s.mode, LighterMode::Open);
        assert_eq!(s.amount, 100);
    }

    #[test]
    fn lighter_crude_oil_does_not_ignite() {
        let mut s = Lighter::default();
        s.fill(FluidKind::CrudeOil, 50);
        assert!(!s.is_flammable(), "crude oil has no fuel_type row");
        s.toggle(false);
        assert_eq!(s.mode, LighterMode::Open);
        assert_eq!(s.amount, 50);
    }

    #[test]
    fn lighter_lighting_spends_one_mb_and_the_last_one_returns_to_open() {
        let mut s = Lighter {
            mode: LighterMode::OpenIgnited,
            fluid: Some(FuelKind::Gasoline.fluid()),
            amount: 1,
        };
        assert!(s.light(), "an ignited lighter allows the action");
        assert_eq!(s.amount, 0);
        assert_eq!(s.fluid, None, "an empty tank has no identity");
        s.tick();
        assert_eq!(
            s.mode,
            LighterMode::Open,
            "upstream's inventory tick resets an unfuelled flame"
        );
    }

    #[test]
    fn lighter_tick_keeps_a_burning_ignited_state() {
        let mut s = Lighter {
            mode: LighterMode::OpenIgnited,
            fluid: Some(FuelKind::Ethanol.fluid()),
            amount: 5,
        };
        s.tick();
        assert_eq!(s.mode, LighterMode::OpenIgnited);
    }

    #[test]
    fn lighter_fill_clamps_at_its_capacity_and_refuses_a_different_fluid() {
        let mut s = Lighter::default();
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), 500), LIGHTER_CAPACITY_MB);
        assert_eq!(s.amount, LIGHTER_CAPACITY_MB);
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), 1),
            0,
            "a full lighter accepts nothing"
        );
        s.amount = 100;
        assert_eq!(
            s.fill(FuelKind::Biodiesel.fluid(), 500),
            0,
            "a lighter holding diesel refuses biodiesel"
        );
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), 500), 100);
        assert_eq!(s.amount, LIGHTER_CAPACITY_MB);
        s.set_tank(FuelKind::Gasoline.fluid(), 5_000);
        assert_eq!(s.amount, LIGHTER_CAPACITY_MB, "a harness write clamps");
        assert_eq!(s.fluid, Some(FuelKind::Gasoline.fluid()));
        s.set_tank(FuelKind::Gasoline.fluid(), 0);
        assert_eq!(s.amount, 0);
        assert_eq!(s.fluid, None, "a zero harness write clears the identity");
    }

    #[test]
    fn lighter_mode_names_round_trip() {
        for mode in [
            LighterMode::Closed,
            LighterMode::Open,
            LighterMode::OpenIgnited,
        ] {
            assert_eq!(LighterMode::from_name(mode.name()), Some(mode));
        }
        assert_eq!(LighterMode::from_name("nope"), None);
    }

    // --- chemical sprayer: the fluid-spraying tool (item family) ---

    #[test]
    fn sprayer_starts_empty_and_sprays_nothing() {
        let mut s = Sprayer::default();
        assert_eq!(s.fluid, None);
        assert_eq!(s.amount, 0);
        assert!(!s.can_spray());
        assert_eq!(
            s.spray(false),
            None,
            "an empty sprayer has nothing to spray"
        );
        assert_eq!(s.spray(true), None);
        assert_eq!(
            SPRAYER_CAPACITY_MB, LIGHTER_CAPACITY_MB,
            "one TOOL_CAPACITY"
        );
    }

    #[test]
    fn sprayer_spends_one_mb_per_spray_and_drops_its_identity_at_zero() {
        let mut s = Sprayer::default();
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), 2), 2);
        assert_eq!(s.spray(false), Some(SprayEffect::Damage));
        assert_eq!(s.amount, 1);
        assert_eq!(s.fluid, Some(FuelKind::Diesel.fluid()));
        assert_eq!(s.spray(false), Some(SprayEffect::Damage));
        assert_eq!(s.amount, 0);
        assert_eq!(s.fluid, None, "the last mB clears the identity");
        assert_eq!(s.spray(false), None);
    }

    #[test]
    fn sprayer_plain_hits_for_damage_on_every_fluid() {
        for fluid in FluidKind::ALL {
            let mut s = Sprayer::default();
            s.fill(fluid, 5);
            assert_eq!(
                s.spray(false),
                Some(SprayEffect::Damage),
                "the plain sprayer never ignites: {fluid:?}"
            );
        }
    }

    #[test]
    fn sprayer_lighter_is_fire_for_every_fuel_and_damage_for_crude_oil() {
        for fuel in FuelKind::ALL {
            let mut s = Sprayer::default();
            s.fill(fuel.fluid(), 5);
            assert_eq!(s.spray(true), Some(SprayEffect::Fire), "{fuel:?}");
        }
        let mut s = Sprayer::default();
        s.fill(FluidKind::CrudeOil, 5);
        assert_eq!(
            s.spray(true),
            Some(SprayEffect::Damage),
            "crude oil has no fuel_type row, so even the lighter sprayer only hits"
        );
    }

    #[test]
    fn sprayer_fill_clamps_at_its_capacity_and_refuses_a_different_fluid() {
        let mut s = Sprayer::default();
        assert_eq!(s.fill(FuelKind::Diesel.fluid(), 500), SPRAYER_CAPACITY_MB);
        assert_eq!(s.amount, SPRAYER_CAPACITY_MB);
        assert_eq!(
            s.fill(FuelKind::Diesel.fluid(), 1),
            0,
            "a full sprayer accepts nothing"
        );
        s.amount = 100;
        assert_eq!(
            s.fill(FuelKind::Biodiesel.fluid(), 500),
            0,
            "a sprayer holding diesel refuses biodiesel"
        );
        s.set_tank(FuelKind::Gasoline.fluid(), 5_000);
        assert_eq!(s.amount, SPRAYER_CAPACITY_MB, "a harness write clamps");
        assert_eq!(s.fluid, Some(FuelKind::Gasoline.fluid()));
        s.set_tank(FuelKind::Gasoline.fluid(), 0);
        assert_eq!(s.amount, 0);
        assert_eq!(s.fluid, None, "a zero harness write clears the identity");
    }

    // --- cement: the sixteen coloured world fluids that harden into concrete ---

    #[test]
    fn cement_colours_are_the_sixteen_dye_colours() {
        assert_eq!(CementColour::ALL.len(), 16);
        assert_eq!(CementColour::ALL[0], CementColour::White);
        assert_eq!(CementColour::ALL[15], CementColour::Black);
        let mut tints = std::collections::HashSet::new();
        for colour in CementColour::ALL {
            assert_eq!(CementColour::from_name(colour.name()), Some(colour));
            assert_eq!(CementColour::from_fluid_id(colour.fluid_id()), Some(colour));
            assert_eq!(
                CementColour::from_bucket_id(colour.bucket_id()),
                Some(colour)
            );
            assert!(colour.fluid_id().ends_with("_cement"), "{colour:?}");
            assert_eq!(
                colour.bucket_id(),
                format!("{}_bucket", colour.fluid_id()),
                "{colour:?}"
            );
            assert_eq!(
                colour.concrete_id(),
                format!("minecraft:{}_concrete", colour.dye_name()),
                "{colour:?}"
            );
            assert_eq!(colour.tint() >> 24, 0xFF, "every tint is opaque");
            assert!(tints.insert(colour.tint()), "each colour tints differently");
        }
        // The jar's DyeColor spellings: light_blue and light_gray, not lightblue.
        assert_eq!(CementColour::LightBlue.name(), "light_blue_cement");
        assert_eq!(CementColour::LightBlue.dye_name(), "light_blue");
        assert_eq!(CementColour::LightGray.dye_name(), "light_gray");
        assert_eq!(CementColour::from_name("nope"), None);
        assert_eq!(CementColour::from_fluid_id("minecraft:water"), None);
    }

    #[test]
    fn cement_flow_quotes_upstream_and_the_pin_clamp() {
        // CDGFluids.CONCRETE: tickRate(12), levelDecreasePerBlock(8), slopeFindDistance(1).
        assert_eq!(CEMENT_TICK_DELAY, 12);
        assert_eq!(CEMENT_DROP_OFF_UPSTREAM, 8);
        // The pin's WorldFluid::check accepts drop-off 1..=7, so 8 is declared as 7.
        assert_eq!(CEMENT_DROP_OFF, 7);
        assert_eq!(CEMENT_SLOPE_FIND_DISTANCE, 1);
    }

    #[test]
    fn cement_hardens_on_a_zero_roll_of_thirty() {
        // ConcreteFluid.randomTick: random.nextInt(30) == 0.
        assert_eq!(HARDEN_BOUND, 30);
        assert!(hardens(0));
        for draw in 1..HARDEN_BOUND {
            assert!(!hardens(draw), "draw {draw} must not harden");
        }
        assert!(!hardens(HARDEN_BOUND), "the next roll restarts");
    }

    #[test]
    fn cement_ticks_only_a_source_of_the_cement_block() {
        assert_eq!(cement_tick(true, true), CementTick::Roll);
        assert_eq!(
            cement_tick(true, false),
            CementTick::Stop,
            "only upstream's Source subclass hardens; flowing cement never does"
        );
        assert_eq!(
            cement_tick(false, true),
            CementTick::Stop,
            "no longer cement"
        );
        assert_eq!(cement_tick(false, false), CementTick::Stop);
    }

    #[test]
    fn cement_joins_the_tank_fluids_without_a_fuel_row() {
        assert_eq!(
            FluidKind::ALL.len(),
            22,
            "five fuels + crude oil + 16 cements"
        );
        for colour in CementColour::ALL {
            let fluid = FluidKind::Cement(colour);
            assert_eq!(FluidKind::from_fluid_id(fluid.fluid_id()), Some(fluid));
            assert_eq!(FluidKind::from_bucket_id(fluid.bucket_id()), Some(fluid));
            assert_eq!(FluidKind::from_name(fluid.name()), Some(fluid));
            assert_eq!(fluid.fuel(), None, "cement has no fuel_type row");
            assert_eq!(fluid.name(), colour.name());
        }
        // The shared tank type stores cement like any other port fluid.
        let mut barrel = BarrelState::default();
        let white = FluidKind::Cement(CementColour::White);
        assert_eq!(barrel.fill(white, BUCKET_MB), BUCKET_MB);
        assert_eq!(barrel.fluid, Some(white));
        assert_eq!(barrel.drain_bucket(), Some(white));
        // The engines and the burner keep FuelKind: a cement bucket is never fuel.
        assert_eq!(
            FuelKind::from_bucket_id(CementColour::White.bucket_id()),
            None
        );
        assert_eq!(
            FuelKind::from_fluid_id(CementColour::White.fluid_id()),
            None
        );
    }

    // --- the decorative content set: the sheet metal panel's roll placement ---

    #[test]
    fn panel_roll_follows_upstreams_vertical_look_and_x_axis_rule() {
        // SheetMetalPanelBlock.getStateForPlacement:
        //   ROLL = nearestLookingDirection.getAxis().isVertical()
        //          && getHorizontalDirection().getAxis() == Axis.X
        assert!(
            panel_roll(90.0, -90.0),
            "looking up while facing west rolls"
        );
        assert!(
            panel_roll(270.0, 90.0),
            "looking down while facing east rolls"
        );
        assert!(
            panel_roll(90.0, 45.0),
            "the vertical threshold itself counts as vertical"
        );
        assert!(
            !panel_roll(0.0, -90.0),
            "looking up while facing south does not roll"
        );
        assert!(
            !panel_roll(180.0, 90.0),
            "looking down while facing north does not roll"
        );
        assert!(!panel_roll(90.0, 0.0), "a horizontal look never rolls");
        assert!(!panel_roll(90.0, 44.0), "just under the vertical threshold");
        assert!(!panel_roll(90.0, -44.0), "just under, looking up");
    }

    #[test]
    fn horizontal_axis_quadrants_match_the_burner_rule() {
        // The same yaw convention as the burner's axis rule and Minecraft's:
        // 0 south, 90 west, 180 north, 270 east; x is west/east.
        for (yaw, x_axis) in [
            (0.0, false),
            (44.9, false),
            (45.0, true),
            (90.0, true),
            (134.9, true),
            (135.0, false),
            (180.0, false),
            (225.0, true),
            (270.0, true),
            (315.0, false),
            (359.9, false),
            (-90.0, true),
        ] {
            assert_eq!(horizontal_axis_x(yaw), x_axis, "yaw {yaw}");
        }
    }

    #[test]
    fn slab_drop_count_lifts_only_a_double_slab_rolled_once() {
        // The jar's slab loot: set_count(2) when type=double. The pin rolls it
        // as one, so the port lifts exactly that case and stays idempotent.
        assert_eq!(slab_drop_count(Some("double"), 1), 2);
        assert_eq!(slab_drop_count(Some("double"), 2), 2); // a fixed pin
        assert_eq!(slab_drop_count(Some("double"), 0), 0); // decayed away
        assert_eq!(slab_drop_count(Some("bottom"), 1), 1);
        assert_eq!(slab_drop_count(Some("top"), 1), 1);
        assert_eq!(slab_drop_count(None, 1), 1);
    }
}
