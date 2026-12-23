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

// --- chemical turret: upstream's fluid turret (the non-kinetic half) ---

/// The turret's upstream tank, mB (`SmartFluidTankBehaviour.single(this, 1000)`).
pub const TURRET_TANK_MB: i64 = 1_000;

/// The turret's tank: upstream's 1,000 mB single tank.
pub type TurretTank = TankState<TURRET_TANK_MB>;

/// What one turret shot costs, mB: upstream's `tank.drain(3)`.
pub const TURRET_DRAIN_MB: i64 = 3;

/// The turret's shot cycle, ticks: upstream's `t` counts 0..40 and the drain
/// happens at `t == 1`.
pub const TURRET_CYCLE_TICKS: i32 = 40;

/// Upstream `TurretBlockEntity.isWithinRange`: horizontal distance < 22.
pub const TURRET_RANGE: f64 = 22.0;

/// The barrel's pivot above the block centre and its tip length, blocks
/// (`Vec3.atCenterOf(pos).add(0, 0.625, 0).add(direction.scale(1.25))`).
pub const TURRET_BARREL_HEIGHT: f64 = 0.625;
pub const TURRET_BARREL_LENGTH: f64 = 1.25;

/// The controlling player's pitch clamp, degrees (`Mth.clamp(xRotO, -50, 1)`).
pub const TURRET_PITCH_MIN: f32 = -50.0;
pub const TURRET_PITCH_MAX: f32 = 1.0;

/// How far a player may stand from the turret while controlling it, blocks
/// (`Math.sqrt(controllingPlayer.distanceToSqr(getWorldPos())) > 3`).
pub const TURRET_CONTROL_RANGE: f64 = 3.0;

/// The next value of upstream's `t`, 0..40, wrapping after 40.
pub fn turret_cycle_next(t: i32) -> i32 {
    (t + 1).rem_euclid(TURRET_CYCLE_TICKS)
}

/// Whether this cycle value is upstream's drain tick (`if (t == 1)`).
pub fn turret_drain_due(t: i32) -> bool {
    t == 1
}

/// Upstream `TurretBlockEntity.getShootingForce`: `ln(|speed|) * 0.3 + 0.2`;
/// `None` for a stopped turret (upstream returns before shooting at speed 0).
pub fn shooting_force(speed: i32) -> Option<f32> {
    if speed == 0 {
        return None;
    }
    Some((speed.unsigned_abs() as f32).ln() * 0.3 + 0.2)
}

/// The barrel direction the two rotation angles give, degrees
/// (`ChemicalTurretBlockEntity.shootFluids`'s vector):
/// `x = -sin(h) * cos(-v)`, `y = sin(-v)`, `z = -cos(h) * cos(-v)`.
pub fn aim_direction(horizontal: f32, vertical: f32) -> [f64; 3] {
    let h = f64::from(horizontal).to_radians();
    let v = f64::from(-vertical).to_radians();
    [-h.sin() * v.cos(), v.sin(), -h.cos() * v.cos()]
}

/// The two targeted rotations a controlling player's look sets
/// (`TurretBlockEntity.tick`: pitch clamped to -50..1, horizontal `-yaw + 180`).
pub fn player_aim(yaw: f32, pitch: f32) -> (f32, f32) {
    (
        pitch.clamp(TURRET_PITCH_MIN, TURRET_PITCH_MAX),
        -yaw + 180.0,
    )
}

/// One turret shot the tick decided: the fluid, the barrel direction and
/// whether the fluid ignites (a fuel with the lighter upgrade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurretShot {
    pub fluid: FluidKind,
    pub direction: [f64; 3],
    pub fiery: bool,
}

/// The chemical turret's saved state: the tank, the lighter upgrade, the
/// kinetic stand-in speed, the redstone power, the cycle counter, the two
/// targeted aim angles and the controlling player's entity id.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TurretState {
    pub tank: TurretTank,
    pub lighter: bool,
    pub speed: i32,
    pub redstone: i32,
    pub cycle: i32,
    pub horizontal: f32,
    pub vertical: f32,
    pub controller: Option<i32>,
}

impl TurretState {
    /// One server tick of upstream's `ChemicalTurretBlockEntity.tick` plus
    /// `shootFluids`: advance the cycle and, on the drain tick with redstone
    /// power, wheel speed and fluid, fire once and spend [`TURRET_DRAIN_MB`].
    ///
    /// Upstream spawns a projectile every powered tick but drains only at
    /// `t == 1`; the port fires at that same drain tick so every shot is paid
    /// for (recorded as an upstream defect fix in `notes.md`).
    pub fn tick(&mut self) -> Option<TurretShot> {
        let due = turret_drain_due(self.cycle);
        self.cycle = turret_cycle_next(self.cycle);
        if !due || self.redstone == 0 || self.tank.is_empty() || self.speed == 0 {
            return None;
        }
        let (fluid, moved) = self.tank.drain(TURRET_DRAIN_MB);
        if moved == 0 {
            return None;
        }
        let fluid = fluid?;
        Some(TurretShot {
            fluid,
            direction: aim_direction(self.horizontal, self.vertical),
            fiery: self.lighter && fluid.fuel().is_some(),
        })
    }
}

// --- oil scanner: upstream's oil chunk map and the Perlin noise under it ---

/// The oil map's scale (upstream `OIL_CHUNK_SCALE` default 1.0).
pub const OIL_CHUNK_SCALE: f64 = 1.0;
/// A chunk below this many mB reads as empty (upstream `OIL_CHUNK_THRESHOLD`
/// default 4,000,000).
pub const OIL_CHUNK_THRESHOLD: i32 = 4_000_000;
/// A chunk above this many mB is a bottomless supply (upstream
/// `OIL_CHUNK_INFINITE_THRESHOLD` default 10,000,000).
pub const OIL_CHUNK_INFINITE_THRESHOLD: i32 = 10_000_000;
/// The normal chunk's multiplier on [`OIL_BASE_AMOUNT`] (upstream
/// `OIL_MULTIPLIER` default 1.3).
pub const OIL_MULTIPLIER: f64 = 1.3;
/// A high-oil biome's multiplier on [`OIL_BASE_AMOUNT`] (upstream
/// `HIGH_OIL_MULTIPLIER` default 2.0).
pub const HIGH_OIL_MULTIPLIER: f64 = 2.0;
/// The base per-chunk amount the multiplier scales (upstream's `7_000_000`
/// literal in `getBaseOilAmount`).
pub const OIL_BASE_AMOUNT: i32 = 7_000_000;
/// The octave list upstream passes to `PerlinNoise.create` (`OCTAVES`).
pub const OIL_OCTAVES: [i32; 4] = [-2, -1, 0, 1];
/// The highest Y a scanner answers at (upstream `MAX_OIL_SCANNER_LEVEL`
/// default 10,000).
pub const MAX_OIL_SCANNER_LEVEL: i32 = 10_000;
/// The scanner's search length in ticks (upstream writes 20 into
/// `OIL_SCANNER_PROGRESS`).
pub const OIL_SCANNER_SEARCH_TICKS: i32 = 20;

/// Java's `LegacyRandomSource`: the 48-bit linear congruential generator
/// (`RandomSource.create(seed)`) every vanilla noise is seeded from.
#[derive(Debug, Clone)]
struct LegacyRandom {
    state: u64,
}

impl LegacyRandom {
    /// Java's multiplier (25214903917) and 48-bit state mask.
    const MULTIPLIER: u64 = 0x5_deec_e66d;
    const MASK: u64 = (1 << 48) - 1;

    /// A generator from a world seed, as `RandomSource.create(seed)` builds one.
    fn new(seed: i64) -> Self {
        Self {
            state: (seed as u64 ^ Self::MULTIPLIER) & Self::MASK,
        }
    }

    /// A generator from an already-masked 48-bit state (a positional fork).
    fn from_state(state: u64) -> Self {
        Self {
            state: state & Self::MASK,
        }
    }

    /// The next `bits` high bits of the state, Java's `next(int)`.
    fn next(&mut self, bits: u32) -> i32 {
        self.state = self.state.wrapping_mul(Self::MULTIPLIER).wrapping_add(11) & Self::MASK;
        (self.state >> (48 - bits)) as i32
    }

    /// `RandomSource.nextLong`: two 32-bit draws, the low one sign-extended.
    fn next_long(&mut self) -> i64 {
        let high = i64::from(self.next(32)) << 32;
        high.wrapping_add(i64::from(self.next(32)))
    }

    /// `RandomSource.nextDouble`: a 26-bit and a 27-bit draw.
    fn next_double(&mut self) -> f64 {
        let value = (i64::from(self.next(26)) << 27) + i64::from(self.next(27));
        value as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    /// `RandomSource.nextInt(bound)`, Java's rejection loop included.
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive: {bound}");
        if bound & (bound - 1) == 0 {
            return ((i64::from(bound) * i64::from(self.next(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            // Java's signed overflow is part of the rejection rule.
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }
}

/// Java's `LegacyPositionalRandomFactory`: the per-feature fork of a level
/// random (`random.forkPositional()`).
#[derive(Debug, Clone, Copy)]
struct PositionalRandom {
    base: u64,
}

impl PositionalRandom {
    /// The factory the next long of a level random seeds.
    fn new(seed: i64) -> Self {
        Self {
            base: (seed as u64 ^ LegacyRandom::MULTIPLIER) & LegacyRandom::MASK,
        }
    }

    /// The random named `name` (`fromHashOf`): Java's string hash mixed into
    /// the base state.
    fn named(&self, name: &str) -> LegacyRandom {
        let hash = (java_string_hash(name) as i64 as u64) & LegacyRandom::MASK;
        LegacyRandom::from_state(hash ^ self.base)
    }
}

/// Java's `String.hashCode` over UTF-16 code units.
fn java_string_hash(name: &str) -> i32 {
    let mut hash = 0i32;
    for unit in name.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    hash
}

/// The 16 gradient directions of Perlin's improved noise, as vanilla's
/// `SimplexNoise.GRADIENT` table (four directions repeat).
const PERLIN_GRADIENTS: [[f32; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, -1.0],
];

/// A double's floor as an int: Rust's `as` cast saturates out of range, and
/// vanilla floors into an int too.
fn floor_i32(value: f64) -> i32 {
    value.floor() as i32
}

/// Vanilla's coordinate reduction (`Mth.maintainPrecision`), with the fast
/// path for values whose magnitude is below 2^24.
fn wrap(value: f64) -> f64 {
    let half = f64::from_bits(16_777_216.0_f64.to_bits() - 1);
    if value >= -half && value < half {
        value
    } else {
        value - (value / 33_554_432.0 + 0.5).floor() * 33_554_432.0
    }
}

/// Perlin's fade curve: `x^3 (x (6x - 15) + 10)`, in the order the pin keeps.
fn smoothstep(value: f32) -> f32 {
    value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
}

/// Vanilla's interpolation: `start + delta (end - start)`.
fn lerp(delta: f32, start: f32, end: f32) -> f32 {
    start + delta * (end - start)
}

fn lerp2(alpha: f32, beta: f32, values: [f32; 4]) -> f32 {
    lerp(
        beta,
        lerp(alpha, values[0], values[1]),
        lerp(alpha, values[2], values[3]),
    )
}

fn lerp3(fade: [f32; 3], values: [f32; 8]) -> f32 {
    lerp(
        fade[2],
        lerp2(
            fade[0],
            fade[1],
            [values[0], values[1], values[2], values[3]],
        ),
        lerp2(
            fade[0],
            fade[1],
            [values[4], values[5], values[6], values[7]],
        ),
    )
}

/// One gradient dot product: `gradient[hash & 15] . (x, y, z)`.
fn grad_dot(hash: u8, x: f32, y: f32, z: f32) -> f32 {
    let gradient = PERLIN_GRADIENTS[usize::from(hash & 15)];
    gradient[0] * x + gradient[1] * y + gradient[2] * z
}

/// One octave of Perlin noise: vanilla's `ImprovedNoise` (the 26.3 pin keeps
/// the same algorithm in its single-octave `PerlinNoise`).
#[derive(Debug, Clone)]
struct ImprovedNoise {
    permutation: [u8; 256],
    offsets: [f64; 3],
}

impl ImprovedNoise {
    /// The noise a random seeds: three coordinate offsets, then the shuffled
    /// permutation table (a swap of the identity with `nextInt(256 - i)`).
    fn new(random: &mut LegacyRandom) -> Self {
        let offsets = [
            random.next_double() * 256.0,
            random.next_double() * 256.0,
            random.next_double() * 256.0,
        ];
        let mut permutation = [0u8; 256];
        for (index, value) in permutation.iter_mut().enumerate() {
            *value = index as u8;
        }
        for index in 0..256 {
            let other = index + random.next_int_bound((256 - index) as i32) as usize;
            permutation.swap(index, other);
        }
        Self {
            permutation,
            offsets,
        }
    }

    /// The noise at `(x, y, z)`: improved-noise interpolation of the eight
    /// corner gradient dots.
    fn noise(&self, x: f64, y: f64, z: f64) -> f32 {
        let shifted_x = x + self.offsets[0];
        let shifted_y = y + self.offsets[1];
        let shifted_z = z + self.offsets[2];
        let cell_x = floor_i32(shifted_x);
        let cell_y = floor_i32(shifted_y);
        let cell_z = floor_i32(shifted_z);
        let dx = (shifted_x - f64::from(cell_x)) as f32;
        let dy = (shifted_y - f64::from(cell_y)) as f32;
        let dz = (shifted_z - f64::from(cell_z)) as f32;
        let dx1 = dx - 1.0;
        let dy1 = dy - 1.0;
        let dz1 = dz - 1.0;
        let p = &self.permutation;
        let x0 = (cell_x & 255) as usize;
        let x1 = ((cell_x + 1) & 255) as usize;
        let y0 = i32::from(p[x0]).wrapping_add(cell_y);
        let y1 = i32::from(p[x1]).wrapping_add(cell_y);
        let corner = |corner_y: i32, corner_z: i32| -> usize {
            let base = i32::from(p[(corner_y & 255) as usize]).wrapping_add(corner_z);
            (base & 255) as usize
        };
        // The corners, in the order (x, y, z) = 000, 100, 010, 110, 001, ...
        let c000 = corner(y0, cell_z);
        let c100 = corner(y1, cell_z);
        let c010 = corner(y0.wrapping_add(1), cell_z);
        let c110 = corner(y1.wrapping_add(1), cell_z);
        let c001 = corner(y0, cell_z.wrapping_add(1));
        let c101 = corner(y1, cell_z.wrapping_add(1));
        let c011 = corner(y0.wrapping_add(1), cell_z.wrapping_add(1));
        let c111 = corner(y1.wrapping_add(1), cell_z.wrapping_add(1));
        let values = [
            grad_dot(p[c000], dx, dy, dz),
            grad_dot(p[c100], dx1, dy, dz),
            grad_dot(p[c010], dx, dy1, dz),
            grad_dot(p[c110], dx1, dy1, dz),
            grad_dot(p[c001], dx, dy, dz1),
            grad_dot(p[c101], dx1, dy, dz1),
            grad_dot(p[c011], dx, dy1, dz1),
            grad_dot(p[c111], dx1, dy1, dz1),
        ];
        lerp3([smoothstep(dx), smoothstep(dy), smoothstep(dz)], values)
    }
}

/// Vanilla's octave-summing `PerlinNoise` (the 1.21.1 class upstream calls):
/// one [`ImprovedNoise`] per octave, each at twice the previous frequency and
/// half the previous weight, scaled by the two constructor factors.
#[derive(Debug, Clone)]
struct OctaveNoise {
    levels: Vec<ImprovedNoise>,
    amplitudes: Vec<f64>,
    input_factor: f64,
    value_factor: f64,
}

impl OctaveNoise {
    /// The noise over `octaves` (sorted and deduplicated like vanilla's
    /// `IntRBTreeSet`), seeded as `PerlinNoise.create(random, octaves)` seeds
    /// it: the level random forks a positional factory and each octave hashes
    /// its name `octave_<n>` into it.
    fn new(seed: i64, octaves: &[i32]) -> Self {
        let mut sorted = octaves.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert!(!sorted.is_empty(), "octave noise needs at least one octave");
        let first_octave = sorted[0];
        let last_octave = sorted[sorted.len() - 1];
        let span = (-first_octave + last_octave + 1) as usize;
        assert_eq!(span, sorted.len(), "octaves must be contiguous");
        let mut amplitudes = vec![0.0; span];
        for octave in &sorted {
            amplitudes[(octave - first_octave) as usize] = 1.0;
        }
        let mut random = LegacyRandom::new(seed);
        let factory = PositionalRandom::new(random.next_long());
        let levels = sorted
            .iter()
            .map(|octave| {
                let mut octave_random = factory.named(&format!("octave_{octave}"));
                ImprovedNoise::new(&mut octave_random)
            })
            .collect();
        let count = span as i32;
        Self {
            levels,
            amplitudes,
            input_factor: 2f64.powi(first_octave),
            value_factor: 2f64.powi(count - 1) / (2f64.powi(count) - 1.0),
        }
    }

    /// `PerlinNoise.getValue(x, y, z)`.
    fn get_value(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut total = 0.0;
        let mut input = self.input_factor;
        let mut value_factor = self.value_factor;
        for (index, level) in self.levels.iter().enumerate() {
            let value = level.noise(wrap(x * input), wrap(y * input), wrap(z * input));
            total += self.amplitudes[index] * f64::from(value) * value_factor;
            input *= 2.0;
            value_factor /= 2.0;
        }
        total
    }
}

/// The base oil noise at a chunk (`OilChunksSavedData.getBaseOilAmount` before
/// its threshold math): vanilla Perlin noise sampled at the chunk's scaled
/// corner.
pub fn oil_noise_value(seed: i64, chunk_x: i32, chunk_z: i32) -> f64 {
    OctaveNoise::new(seed, &OIL_OCTAVES).get_value(
        f64::from(chunk_x) * OIL_CHUNK_SCALE,
        0.0,
        f64::from(chunk_z) * OIL_CHUNK_SCALE,
    )
}

/// A chunk's oil in mB from its noise value, with upstream's default config:
/// a denied biome has none, a high-oil biome raises the cap, anything under
/// 4,000,000 reads as 0 and anything over 10,000,000 as [`i32::MAX`] (a
/// bottomless supply). The two "disable" switches default to false and are not
/// expressible (no config system at the pin).
pub fn oil_amount(value: f64, high_oil_biome: bool, denied_biome: bool) -> i32 {
    if denied_biome {
        return 0;
    }
    let multiplier = if high_oil_biome {
        HIGH_OIL_MULTIPLIER
    } else {
        OIL_MULTIPLIER
    };
    let maximum = (f64::from(OIL_BASE_AMOUNT) * multiplier) as i32;
    let mut amount = ((value + 1.0) as f32) / 1.6_f32;
    // Math.pow(amount, 2) in double, cast back to float.
    amount = (f64::from(amount) * f64::from(amount)) as f32;
    amount *= maximum as f32;
    if amount < OIL_CHUNK_THRESHOLD as f32 {
        0
    } else if amount > OIL_CHUNK_INFINITE_THRESHOLD as f32 {
        i32::MAX
    } else {
        amount as i32
    }
}

/// The scanner's model state for an amount: 1 none, 2 a bit, 3 loads or
/// bottomless (upstream's `OIL_SCANNER_STATE`).
pub fn scanner_state(amount: i32) -> i32 {
    if amount <= 0 {
        1
    } else if amount >= (OIL_CHUNK_THRESHOLD + OIL_CHUNK_INFINITE_THRESHOLD) / 2 {
        3
    } else {
        2
    }
}

/// The item definition's `range_dispatch` rows for the scanner's stored
/// state, in upstream's override order: threshold -> model name. Upstream's
/// 1.21.1 model lists predicates 0.0 (the rotating base), 1.0 none, 2.0
/// medium, 3.0 high; 26.3's `range_dispatch` picks the highest threshold at
/// or below the answered number, which is the same row for every state.
pub const SCANNER_MODEL_ROWS: [(f32, &str); 4] = [
    (0.0, "rotating"),
    (1.0, "none"),
    (2.0, "medium"),
    (3.0, "high"),
];

/// The number the `createdieselgenerators:oil_scanner_state` item model
/// property answers for a stored state: the jar's override predicate value.
/// A state with no row (searching is 0, but any unknown value too) answers
/// the base 0, and the jar's list then draws the rotating model.
pub fn scanner_model_value(state: i32) -> f32 {
    match state {
        1 => 1.0,
        2 => 2.0,
        3 => 3.0,
        _ => 0.0,
    }
}

/// The model 26.3's `range_dispatch` draws for an answered number: the row
/// with the highest threshold at or below it. The caller's item definition
/// carries the same rows ([`SCANNER_MODEL_ROWS`]) as its entries.
pub fn scanner_model_branch(value: f32) -> &'static str {
    let mut model = SCANNER_MODEL_ROWS[0].1;
    for (threshold, name) in SCANNER_MODEL_ROWS {
        if value >= threshold {
            model = name;
        }
    }
    model
}

/// The jar's model name for a stored state (the `/cdg` readout's word).
pub fn scanner_model_name(state: i32) -> &'static str {
    scanner_model_branch(scanner_model_value(state))
}

/// Create's `TooltipHelper.makeProgressBar`: a leading space, `filled` full
/// blocks, the rest light-shade blocks, a trailing space.
pub fn progress_bar(length: i32, filled: i32) -> String {
    let filled = filled.clamp(0, length);
    let mut bar = String::from(" ");
    for _ in 0..filled {
        bar.push('█');
    }
    for _ in filled..length {
        bar.push('▒');
    }
    bar.push(' ');
    bar
}

/// The scanner's action bar line for an amount: the jar's `en_us` strings with
/// Create's progress bar as the `%1$s` argument.
pub fn scanner_message(amount: i32) -> String {
    let (filled, line) = if amount <= 0 {
        (0, "No Oil")
    } else if amount == i32::MAX {
        (3, "Bottomless Supply")
    } else if amount >= (OIL_CHUNK_THRESHOLD + OIL_CHUNK_INFINITE_THRESHOLD) / 2 {
        (2, "Loads of Oil")
    } else {
        (1, "A bit of Oil")
    };
    format!("{} {line}", progress_bar(3, filled))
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

    // --- chemical turret: upstream's fluid turret (the non-kinetic half) ---

    #[test]
    fn turret_tank_is_one_thousand_and_holds_one_fluid() {
        // ChemicalTurretBlockEntity.addBehaviours: SmartFluidTankBehaviour.single(this, 1000).
        assert_eq!(TurretTank::CAPACITY_MB, 1_000);
        let mut tank = TurretTank::default();
        assert_eq!(tank.fill(FuelKind::Diesel.fluid(), 1_200), 1_000);
        assert_eq!(tank.amount, 1_000, "clamped exactly at 1,000 mB");
        assert_eq!(
            tank.fill(FuelKind::Biodiesel.fluid(), 1),
            0,
            "a second fluid is refused while the tank holds one"
        );
        assert_eq!(tank.fluid, Some(FuelKind::Diesel.fluid()));
    }

    #[test]
    fn turret_cycle_fires_on_the_upstream_drain_tick() {
        // Upstream tick order: shoot while `t` is the old value, then `t++`;
        // the drain is `if (t == 1)`. So from a fresh `t = 0` the first drain is
        // the second tick, then every 40 ticks.
        assert_eq!(turret_cycle_next(0), 1);
        assert_eq!(turret_cycle_next(1), 2);
        assert_eq!(turret_cycle_next(39), 0);
        assert!(turret_drain_due(1));
        for t in [0, 2, 3, 20, 39] {
            assert!(!turret_drain_due(t), "no drain at t = {t}");
        }
        let mut state = TurretState::default();
        state.tank.set_tank(FuelKind::Diesel.fluid(), 10);
        state.speed = 64;
        state.redstone = 15;
        let mut shot_ticks = Vec::new();
        for tick in 1..=80 {
            if state.tick().is_some() {
                shot_ticks.push(tick);
            }
        }
        assert_eq!(shot_ticks, vec![2, 42], "one shot per 40-tick cycle");
        assert_eq!(state.tank.amount, 10 - 2 * TURRET_DRAIN_MB);
    }

    #[test]
    fn turret_shoots_only_when_powered_spinning_and_fuelled() {
        // Upstream shootFluids: no shot at speed 0; the tank must hold fluid.
        let armed = |speed, redstone, amount| {
            let mut state = TurretState::default();
            if amount > 0 {
                state.tank.set_tank(FuelKind::Diesel.fluid(), amount);
            }
            state.speed = speed;
            state.redstone = redstone;
            state
        };
        // Drive each state two ticks (the drain tick is the second one).
        let mut unpowered = armed(64, 0, 10);
        assert!(
            unpowered.tick().is_none(),
            "first tick only advances the cycle"
        );
        assert!(unpowered.tick().is_none(), "no redstone, no shot");
        assert_eq!(unpowered.tank.amount, 10, "and no drain");
        let mut stopped = armed(0, 15, 10);
        assert!(stopped.tick().is_none());
        assert!(stopped.tick().is_none(), "no speed, no shot");
        assert_eq!(stopped.tank.amount, 10);
        let mut empty = armed(64, 15, 0);
        assert!(empty.tick().is_none());
        assert!(empty.tick().is_none(), "no fuel, no shot");
        assert_eq!(empty.tank.amount, 0);
        let mut firing = armed(64, 15, 10);
        assert!(firing.tick().is_none());
        assert!(
            firing.tick().is_some(),
            "powered, spinning, fuelled: a shot"
        );
    }

    #[test]
    fn turret_shooting_force_matches_upstream() {
        // TurretBlockEntity.getShootingForce: ln(|speed|) * 0.3 + 0.2.
        let want = 64f32.ln() * 0.3 + 0.2;
        let got = shooting_force(64).expect("64 RPM gives a force");
        assert!((got - want).abs() < 1e-6, "got {got}, want {want}");
        assert_eq!(shooting_force(-64), shooting_force(64), "speed sign drops");
        assert_eq!(shooting_force(1), Some(0.2), "ln(1) = 0");
        assert_eq!(shooting_force(0), None, "a stopped turret has no force");
    }

    #[test]
    fn turret_aim_direction_matches_the_upstream_barrel_vector() {
        // ChemicalTurretBlockEntity.shootFluids:
        //   x = -sin(h) * cos(-v), y = sin(-v), z = -cos(h) * cos(-v)
        let close = |got: [f64; 3], want: [f64; 3]| {
            for i in 0..3 {
                assert!(
                    (got[i] - want[i]).abs() < 1e-9,
                    "component {i}: got {got:?}, want {want:?}"
                );
            }
        };
        close(aim_direction(0.0, 0.0), [0.0, 0.0, -1.0]);
        close(aim_direction(90.0, 0.0), [-1.0, 0.0, 0.0]);
        close(aim_direction(180.0, 0.0), [0.0, 0.0, 1.0]);
        close(
            aim_direction(0.0, -45.0),
            [0.0, 45f64.to_radians().sin(), -45f64.to_radians().cos()],
        );
        close(
            aim_direction(0.0, 30.0),
            [0.0, -0.5, -30f64.to_radians().cos()],
        );
    }

    #[test]
    fn turret_player_aim_clamps_pitch_and_mirrors_yaw() {
        // TurretBlockEntity.tick while controlled:
        //   targetedVerticalRotation = clamp(xRotO, -50, 1)
        //   targetedHorizontalRotation = -yHeadRotO + 180
        assert_eq!(player_aim(0.0, 0.0), (0.0, 180.0));
        assert_eq!(player_aim(90.0, -80.0), (-50.0, 90.0));
        assert_eq!(player_aim(270.0, 10.0), (1.0, -90.0));
        assert_eq!(player_aim(180.0, -45.0), (-45.0, 0.0));
    }

    #[test]
    fn turret_shot_drains_the_tank_and_clears_its_identity() {
        let mut state = TurretState::default();
        state.tank.set_tank(FuelKind::Diesel.fluid(), 5);
        state.speed = 32;
        state.redstone = 15;
        assert!(state.tick().is_none(), "first tick only advances the cycle");
        let shot = state.tick().expect("second tick is the drain tick");
        assert_eq!(shot.fluid, FuelKind::Diesel.fluid());
        assert_eq!(state.tank.amount, 2);
        for _ in 0..39 {
            assert!(state.tick().is_none(), "one shot per 40-tick cycle");
        }
        assert!(
            state.tick().is_some(),
            "2 mB still fires (the drain takes what is left)"
        );
        assert_eq!(state.tank.amount, 0);
        assert_eq!(
            state.tank.fluid, None,
            "an emptied tank clears its identity"
        );
    }

    #[test]
    fn turret_shot_is_fiery_only_for_a_fuel_with_the_lighter() {
        // Upstream: (flammable && lighterUpgrade) || lava; only the port's
        // registered fluids exist here, so lava is not expressible.
        let shot = |fluid: FluidKind, lighter: bool| {
            let mut state = TurretState::default();
            state.tank.set_tank(fluid, 10);
            state.speed = 64;
            state.redstone = 15;
            state.lighter = lighter;
            assert!(state.tick().is_none(), "first tick only advances the cycle");
            state.tick().expect("drain tick").fiery
        };
        assert!(
            shot(FuelKind::Diesel.fluid(), true),
            "fuel + lighter ignites"
        );
        assert!(
            !shot(FuelKind::Diesel.fluid(), false),
            "fuel alone is a plain hit"
        );
        assert!(
            !shot(FluidKind::CrudeOil, true),
            "crude oil is not flammable"
        );
    }

    #[test]
    fn legacy_random_matches_vanilla() {
        // The pinned server JAR's LegacyRandomSource(0) first long.
        let mut random = LegacyRandom::new(0);
        assert_eq!(random.next_long(), -4_962_768_465_676_381_896);
    }

    #[test]
    fn improved_noise_matches_the_pinned_vanilla_sample() {
        // horizon-core's captured server-JAR parity value: improved noise
        // seeded by LegacyRandomSource(0) at (0, 0, 0), as its float bits.
        let noise = ImprovedNoise::new(&mut LegacyRandom::new(0));
        assert_eq!(noise.noise(0.0, 0.0, 0.0).to_bits(), 3_183_733_582);
    }

    #[test]
    fn oil_chunk_amounts_match_the_vanilla_oracle() {
        // OilOracle: the vanilla 26.3 noise classes in the 1.21.1 octave
        // wrapper, upstream's default config, world seed 20261216.
        let rows = [
            (0, 0, 0),
            (0, 3, 4_793_691),
            (0, 4, 5_789_013),
            (1, 2, 4_164_485),
            (10, -8, 8_659_527),
            (34, 12, i32::MAX),
        ];
        for (chunk_x, chunk_z, expected) in rows {
            let value = oil_noise_value(20261216, chunk_x, chunk_z);
            assert_eq!(
                oil_amount(value, false, false),
                expected,
                "chunk {chunk_x},{chunk_z} value {value}"
            );
        }
    }

    #[test]
    fn oil_amount_uses_the_upstream_thresholds_and_multipliers() {
        // (value + 1) / 1.6, squared, times 9,100,000 for a normal chunk.
        assert_eq!(oil_amount(0.0, false, false), 0);
        assert_eq!(oil_amount(0.07, false, false), 4_069_762);
        assert_eq!(oil_amount(0.5, false, false), 7_998_047);
        assert_eq!(
            oil_amount(0.68, false, false),
            i32::MAX,
            "above the bottomless threshold"
        );
        // A high-oil biome scales by 2.0 instead of 1.3.
        assert_eq!(oil_amount(0.0, true, false), 5_468_750);
        // A denied biome has no oil at all.
        assert_eq!(oil_amount(0.5, false, true), 0);
        assert_eq!(oil_amount(0.5, true, true), 0);
    }

    #[test]
    fn scanner_state_and_message_follow_the_amount() {
        let rows = [
            (0, 1, " ▒▒▒  No Oil"),
            (4_793_691, 2, " █▒▒  A bit of Oil"),
            (6_999_999, 2, " █▒▒  A bit of Oil"),
            (7_000_000, 3, " ██▒  Loads of Oil"),
            (i32::MAX, 3, " ███  Bottomless Supply"),
        ];
        for (amount, state, message) in rows {
            assert_eq!(scanner_state(amount), state, "amount {amount}");
            assert_eq!(scanner_message(amount), message, "amount {amount}");
        }
        assert_eq!(progress_bar(3, 0), " ▒▒▒ ");
        assert_eq!(progress_bar(3, 1), " █▒▒ ");
        assert_eq!(progress_bar(3, 2), " ██▒ ");
        assert_eq!(progress_bar(3, 3), " ███ ");
    }

    #[test]
    fn scanner_model_rows_follow_the_stored_state() {
        // The jar's item overrides: predicate 0 draws the rotating base model,
        // 1 none, 2 medium, 3 high; any other stored state matches no override
        // and falls back to the base model, exactly like the jar's list.
        let rows = [
            (0, 0.0_f32, "rotating"),
            (1, 1.0, "none"),
            (2, 2.0, "medium"),
            (3, 3.0, "high"),
            (-1, 0.0, "rotating"),
            (7, 0.0, "rotating"),
        ];
        for (state, value, name) in rows {
            assert_eq!(scanner_model_value(state), value, "state {state}");
            assert_eq!(scanner_model_name(state), name, "state {state}");
        }
        // The 26.3 range_dispatch picks the highest threshold at or below the
        // answered number; the item definition's thresholds are 0/1/2/3, so the
        // branch of every state is the jar's override row.
        for (state, _, name) in rows {
            assert_eq!(scanner_model_branch(scanner_model_value(state)), name);
        }
    }
}
