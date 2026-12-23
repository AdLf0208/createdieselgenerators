//! Create Diesel Generators for Horizon: the three engine tiers as standalone
//! fuel-burning generators, the burner, and the canister.
//!
//! Each engine block carries a block entity with a fluid tank and an FE buffer.
//! A fuel bucket used on it fills the tank; each server tick burns the fuel at
//! the upstream 0.05 mB/tick (the pure rules in [`runtime`]) into the buffer.
//! `/cdg engine x y z` reads the exact saved state back; `/cdg set x y z
//! fe|fuel n` and `/cdg fill x y z <fuel> n` are the harness writes. Upstream's
//! Create rotation output is `blocked(parent-surface)` - see `notes.md` for the
//! gate verdicts and the FE-conversion deviation.
//!
//! The canister is upstream's portable fluid tank: a 4,000 mB tank block whose
//! item form keeps its contents (vanilla `minecraft:block_entity_data` carried
//! on the drop and applied on placement), filled and drained with buckets.
//!
//! The oil barrel is upstream's fluid storage block: an 8,000 mB tank (Create's
//! 8-bucket per-block default) with `axis` and dyed `color` states, filled and
//! drained with buckets, dyed with dye items, and its contents carried on the
//! item across break -> place.
//!
//! The decorative set is template-backed content: asphalt block/slab/stairs
//! (with upstream's 1.25 speed factor answered through the `block_speed_factor`
//! part), chip wood block/beam/slab/stairs, the sheet metal panel (its `roll`
//! state set at placement from the placer's view) and the andesite girder.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use mod_api::{
    self, AnalogOutputEvent, AttachmentCodec, AttachmentError, AttachmentType, BlockEntityPart,
    BlockEntityTickEvent, BlockEntityTicksEvent, BlockKey, BlockSpeedFactorEvent, BlockState,
    BlockUpdateFlags, ClientHost, ClipBlock, ClipFluid, Command, Compound, EntityInsideEvent,
    EntityWrite, Flow, Hand, HasAnalogOutputEvent, Holder, Hooks, HostBlockStates, HostSide,
    HostTransaction, InsideEffect, InteractionResult, InventoryTickEvent, ItemKey,
    ItemModelRangePropertyEvent, ItemPart, ItemPlace, LevelHost, LevelRandomHost, LevelRef,
    LevelWriteHost, LoopContext, ModEnergyBuffer, ModFluidTanks, NeighborChangedEvent,
    NeighbourUpdate, PlayerCommandEvent, RandomSource, RegisterCommandsEvent,
    RegisterRangeSelectItemModelPropertyEvent, Registrar, RegistrationContext, ServerHost,
    StateForPlacementEvent, Tag, Text, TickBlockEvent, UseItemEvent, UseItemOnBlockEvent,
    UseItemOnEvent, UseOnEvent, WorldFluid,
};

pub mod runtime;

use runtime::{
    BarrelState, BurnerState, CanisterState, CementColour, CementTick, EngineKind, EngineState,
    FluidKind, FuelKind, Lighter, LighterMode, SprayEffect, Sprayer, TurretShot, TurretState,
};

/// The chemical sprayer item, the sixth family (upstream's fluid-spraying tool).
const CHEMICAL_SPRAYER: &str = "createdieselgenerators:chemical_sprayer";
/// Its lighter variant: the same tool with the fiery branch enabled.
const CHEMICAL_SPRAYER_LIGHTER: &str = "createdieselgenerators:chemical_sprayer_lighter";

/// The oil barrel block, the fourth block family (a fluid storage block).
const OIL_BARREL: &str = "createdieselgenerators:oil_barrel";

/// The lighter item, the fifth family (upstream's fuel-carrying ignition tool).
const LIGHTER: &str = "createdieselgenerators:lighter";

/// The canister block, the third block family (a portable fluid tank).
const CANISTER: &str = "createdieselgenerators:canister";

/// The burner block, the second block family (redstone-driven in this slice).
const BURNER: &str = "createdieselgenerators:burner";

/// Every engine tier and its block id, in upstream tier order.
const ENGINES: [(EngineKind, &str); 3] = [
    (EngineKind::Normal, "createdieselgenerators:diesel_engine"),
    (
        EngineKind::Large,
        "createdieselgenerators:large_diesel_engine",
    ),
    (
        EngineKind::Huge,
        "createdieselgenerators:huge_diesel_engine",
    ),
];

/// The asphalt family (the decorative set): the block, its slab and its stairs.
const ASPHALT_SLAB: &str = "createdieselgenerators:asphalt_slab";

/// The chip wood slab: the other jar slab whose double form drops two.
const CHIP_WOOD_SLAB: &str = "createdieselgenerators:chip_wood_slab";

const ASPHALT_BLOCKS: [&str; 3] = [
    "createdieselgenerators:asphalt_block",
    ASPHALT_SLAB,
    "createdieselgenerators:asphalt_stairs",
];

/// The sheet metal panel block (its `roll` state is set at placement).
const SHEET_METAL_PANEL: &str = "createdieselgenerators:sheet_metal_panel";

const CHEMICAL_TURRET: &str = "createdieselgenerators:chemical_turret";

const VANILLA_BUCKET: &str = "minecraft:bucket";

const KEY_ENERGY: &str = "energy";
const KEY_FUEL_DEBT: &str = "fuel_debt";
const KEY_FLUIDS: &str = "fluids";

#[derive(Default)]
struct Mod;

/// The kind of engine `block_id` names, if it is one of ours.
fn engine_kind(block_id: &str) -> Option<EngineKind> {
    ENGINES
        .iter()
        .find(|(_, id)| *id == block_id)
        .map(|(kind, _)| *kind)
}

fn engine_id(kind: EngineKind) -> &'static str {
    ENGINES
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, id)| *id)
        .expect("every EngineKind has a block id")
}

/// Item keys remembered at registration (the empty bucket and each engine's
/// own drop).
fn item_keys() -> &'static Mutex<HashMap<&'static str, ItemKey>> {
    static KEYS: OnceLock<Mutex<HashMap<&'static str, ItemKey>>> = OnceLock::new();
    KEYS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remember_item(id: &'static str, key: ItemKey) {
    item_keys()
        .lock()
        .expect("createdieselgenerators item table lock poisoned")
        .insert(id, key);
}

fn item_key(id: &str) -> Option<ItemKey> {
    item_keys()
        .lock()
        .expect("createdieselgenerators item table lock poisoned")
        .get(id)
        .copied()
}

/// The engine's saved state, read from its block-entity compound in the
/// game's own shapes: `energy` int, `fluids` list of `{Fluid, Amount}`,
/// plus this port's `fuel_debt` int (thousandths of a millibucket).
fn read_state(saved: &Compound) -> EngineState {
    let (fluid, amount) = read_tank(saved);
    EngineState {
        fuel: fluid.as_deref().and_then(FuelKind::from_fluid_id),
        fuel_mb: amount,
        debt_milli_mb: int_of(saved, KEY_FUEL_DEBT),
        fe: int_of(saved, KEY_ENERGY),
    }
}

fn int_of(saved: &Compound, key: &str) -> i64 {
    match saved.get(&key.into()) {
        Some(Tag::Int(value)) => i64::from(*value),
        _ => 0,
    }
}

/// Tank 0 as `(fluid id, whole millibuckets)`, unclamped beyond non-negative.
fn read_tank(saved: &Compound) -> (Option<String>, i64) {
    let Some(Tag::List(entries)) = saved.get(&KEY_FLUIDS.into()) else {
        return (None, 0);
    };
    let Some(Tag::Compound(entry)) = entries.first() else {
        return (None, 0);
    };
    let fluid = match entry.get(&"Fluid".into()) {
        Some(Tag::String(text)) => {
            let text = text.to_string_lossy();
            (!text.is_empty() && text != "minecraft:empty").then_some(text)
        }
        _ => None,
    };
    (fluid, int_of(entry, "Amount").max(0))
}

/// The `fluids` list in the game's shape: one tank entry of `fluid` at `amount`.
fn tank_tag(fluid: Option<FluidKind>, amount: i64) -> Tag {
    let mut entry = Compound::new();
    let fluid = match fluid {
        Some(fluid) if amount > 0 => fluid.fluid_id(),
        _ => "minecraft:empty",
    };
    entry.insert("Fluid".into(), Tag::String(fluid.into()));
    entry.insert("Amount".into(), Tag::Int(amount as i32));
    Tag::List(vec![Tag::Compound(entry)])
}

/// Write the whole state back as one saved patch in the game's shapes.
fn state_patch(state: &EngineState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(KEY_ENERGY.into(), Tag::Int(state.fe as i32));
    patch.insert(KEY_FUEL_DEBT.into(), Tag::Int(state.debt_milli_mb as i32));
    patch.insert(
        KEY_FLUIDS.into(),
        tank_tag(state.fuel.map(FuelKind::fluid), state.fuel_mb),
    );
    patch
}

/// One engine tier's Part: ticks on the server, burns at that tier's rate,
/// writes the saved compound.
struct EnginePart {
    kind: EngineKind,
}

#[mod_api::horizon_part]
impl mod_api::BlockPart for EnginePart {}

#[mod_api::horizon_part]
impl BlockEntityPart for EnginePart {
    fn block_entity_ticks(&self, _host: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, _host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let mut state = read_state(&event.entity.nbt);
        if state.fuel.is_none() && state.fuel_mb == 0 && state.fe == 0 {
            *event.reply = mod_api::BlockEntityTickReply::Unchanged;
            return;
        }
        let before = state;
        state.tick(self.kind);
        if state == before {
            *event.reply = mod_api::BlockEntityTickReply::Unchanged;
            return;
        }
        event.entity.nbt = state_patch(&state);
    }
}

/// The burner's saved state: its 100 mB tank, burn debt, harness valve,
/// redstone power read from the world, and last heat (upstream saves Heat).
fn read_burner(saved: &Compound) -> BurnerState {
    let (fluid, amount) = read_tank(saved);
    BurnerState {
        fuel: fluid.as_deref().and_then(FuelKind::from_fluid_id),
        fuel_mb: amount,
        debt: int_of(saved, KEY_BURNER_DEBT),
        valve_milli: int_of(saved, KEY_VALVE).clamp(0, 1_000),
        redstone: i32::try_from(int_of(saved, KEY_REDSTONE).clamp(0, 15)).unwrap_or(0),
        heat_milli: int_of(saved, KEY_HEAT),
    }
}

fn burner_patch(state: &BurnerState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(KEY_HEAT.into(), Tag::Int(state.heat_milli as i32));
    patch.insert(KEY_BURNER_DEBT.into(), Tag::Int(state.debt as i32));
    patch.insert(KEY_VALVE.into(), Tag::Int(state.valve_milli as i32));
    patch.insert(KEY_REDSTONE.into(), Tag::Int(state.redstone));
    patch.insert(
        KEY_FLUIDS.into(),
        tank_tag(state.fuel.map(FuelKind::fluid), state.fuel_mb),
    );
    patch
}

const KEY_HEAT: &str = "heat";
const KEY_BURNER_DEBT: &str = "burner_debt";
const KEY_VALVE: &str = "valve";
const KEY_REDSTONE: &str = "redstone";
const KEY_TURRET_CYCLE: &str = "cycle";
const KEY_TURRET_SPEED: &str = "speed";
const KEY_TURRET_LIGHTER: &str = "lighter";
const KEY_TURRET_CONTROLLER: &str = "controller";
const KEY_TURRET_HORIZONTAL: &str = "horizontal";
const KEY_TURRET_VERTICAL: &str = "vertical";

/// The canister's saved state: its 4,000 mB tank in the game's `fluids` shape.
fn read_canister(saved: &Compound) -> CanisterState {
    let (fluid, amount) = read_tank(saved);
    CanisterState {
        fluid: fluid.as_deref().and_then(FluidKind::from_fluid_id),
        amount,
    }
}

fn canister_patch(state: &CanisterState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(KEY_FLUIDS.into(), tank_tag(state.fluid, state.amount));
    patch
}

/// The oil barrel's saved state: its 8,000 mB tank in the game's `fluids` shape.
fn read_barrel(saved: &Compound) -> BarrelState {
    let (fluid, amount) = read_tank(saved);
    BarrelState {
        fluid: fluid.as_deref().and_then(FluidKind::from_fluid_id),
        amount,
    }
}

fn barrel_patch(state: &BarrelState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(KEY_FLUIDS.into(), tank_tag(state.fluid, state.amount));
    patch
}

/// A saved float, in the game's `Tag::Float` bit shape.
fn float_of(saved: &Compound, key: &str) -> f32 {
    match saved.get(&key.into()) {
        Some(Tag::Float(bits)) => f32::from_bits(*bits),
        _ => 0.0,
    }
}

/// The turret's saved state: its 1,000 mB tank in the game's `fluids` shape,
/// the lighter upgrade, the kinetic stand-in speed, the redstone power last
/// read, the cycle counter and the two targeted aim angles (upstream saves the
/// angles as floats).
fn read_turret(saved: &Compound) -> TurretState {
    let (fluid, amount) = read_tank(saved);
    let mut state = TurretState::default();
    if let Some(fluid) = fluid.as_deref().and_then(FluidKind::from_fluid_id) {
        state.tank.set_tank(fluid, amount);
    }
    state.lighter = int_of(saved, KEY_TURRET_LIGHTER) != 0;
    state.speed = i32::try_from(int_of(saved, KEY_TURRET_SPEED)).unwrap_or(0);
    state.redstone = i32::try_from(int_of(saved, KEY_REDSTONE).clamp(0, 15)).unwrap_or(0);
    state.cycle = i32::try_from(int_of(saved, KEY_TURRET_CYCLE))
        .unwrap_or(0)
        .rem_euclid(runtime::TURRET_CYCLE_TICKS);
    state.horizontal = float_of(saved, KEY_TURRET_HORIZONTAL);
    state.vertical = float_of(saved, KEY_TURRET_VERTICAL);
    let controller = int_of(saved, KEY_TURRET_CONTROLLER);
    state.controller = i32::try_from(controller).ok().filter(|id| *id >= 0);
    state
}

fn turret_patch(state: &TurretState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(
        KEY_FLUIDS.into(),
        tank_tag(state.tank.fluid, state.tank.amount),
    );
    patch.insert(
        KEY_TURRET_LIGHTER.into(),
        Tag::Int(if state.lighter { 1 } else { 0 }),
    );
    patch.insert(KEY_TURRET_SPEED.into(), Tag::Int(state.speed));
    patch.insert(KEY_REDSTONE.into(), Tag::Int(state.redstone));
    patch.insert(KEY_TURRET_CYCLE.into(), Tag::Int(state.cycle));
    patch.insert(
        KEY_TURRET_HORIZONTAL.into(),
        Tag::Float(state.horizontal.to_bits()),
    );
    patch.insert(
        KEY_TURRET_VERTICAL.into(),
        Tag::Float(state.vertical.to_bits()),
    );
    patch.insert(
        KEY_TURRET_CONTROLLER.into(),
        Tag::Int(state.controller.unwrap_or(-1)),
    );
    patch
}

/// The controller of a turret as the readout names it: the entity id or `none`.
fn controller_name(controller: Option<i32>) -> String {
    controller.map_or_else(|| "none".to_owned(), |id| id.to_string())
}

/// `minecraft:custom_data`: the one component a fueled tool's tank (and the
/// lighter's mode) ride in (upstream keeps `fluid_contents` + `lighter_state`).
const CUSTOM_DATA: &str = "minecraft:custom_data";
/// The fueled tools' shared saved keys inside `minecraft:custom_data`.
const KEY_TOOL_FLUID: &str = "Fluid";
const KEY_TOOL_AMOUNT: &str = "Amount";
const KEY_LIGHTER_MODE: &str = "Mode";

/// The lighter a stack carries, read from its `minecraft:custom_data`.
fn read_lighter(stack: &mod_api::ItemStack) -> Lighter {
    let Some(patch) = stack.components() else {
        return Lighter::default();
    };
    let Some(Tag::Compound(data)) = patch.as_nbt().get(&CUSTOM_DATA.into()) else {
        return Lighter::default();
    };
    let fluid = match data.get(&KEY_TOOL_FLUID.into()) {
        Some(Tag::String(id)) => {
            let id = id.to_string_lossy();
            FluidKind::from_fluid_id(id.as_ref())
        }
        _ => None,
    };
    let amount = match data.get(&KEY_TOOL_AMOUNT.into()) {
        Some(Tag::Int(value)) => i64::from(*value),
        _ => 0,
    };
    let mode = match data.get(&KEY_LIGHTER_MODE.into()) {
        Some(Tag::String(name)) => {
            let name = name.to_string_lossy();
            LighterMode::from_name(name.as_ref()).unwrap_or_default()
        }
        _ => LighterMode::Closed,
    };
    Lighter::normalized(mode, fluid, amount)
}

/// The `minecraft:custom_data` patch for `lighter`.
fn lighter_patch(lighter: &Lighter) -> Compound {
    let mut data = Compound::new();
    if let Some(fluid) = lighter.fluid {
        data.insert(KEY_TOOL_FLUID.into(), Tag::String(fluid.fluid_id().into()));
    }
    data.insert(KEY_TOOL_AMOUNT.into(), Tag::Int(lighter.amount as i32));
    data.insert(
        KEY_LIGHTER_MODE.into(),
        Tag::String(lighter.mode.name().into()),
    );
    let mut patch = Compound::new();
    patch.insert(CUSTOM_DATA.into(), Tag::Compound(data));
    patch
}

/// Rewrite the held lighter in place (the pin's held-stack edit): the changed
/// components of the live stack, journaled, no re-equip.
fn write_held_lighter(
    host: &mut dyn ServerHost,
    player: u128,
    hand: Hand,
    lighter: &Lighter,
) -> bool {
    let place = ItemPlace::PlayerHand { player, hand };
    let patch = lighter_patch(lighter);
    host.transaction(|host, tx| -> Result<bool, ()> {
        Ok(place.edit(host, tx, |stack| {
            let _ = stack.apply_components(&patch);
        }))
    })
    .unwrap_or(false)
}

/// Whether `state` is one the lighter lights: vanilla's campfires, candles and
/// candle cakes, or any block in upstream's `lighter_lightable` tag.
fn lightable(host: &dyn ServerHost, state: mod_api::BlockState, block_id: &str) -> bool {
    const VANILLA: [&str; 4] = [
        "minecraft:campfire",
        "minecraft:soul_campfire",
        "minecraft:candle",
        "minecraft:candle_cake",
    ];
    let vanilla = VANILLA.contains(&block_id)
        || block_id.ends_with("_candle")
        || block_id.ends_with("_candle_cake");
    let tagged = host.block_in_tag(state.block(), "createdieselgenerators:lighter_lightable");
    vanilla || tagged == Some(true)
}

/// What a light click did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ignition {
    /// The block's `lit` state was set.
    Lit,
    /// A fire block was placed on the clicked face.
    Fire,
    /// Nothing there can be lit.
    Nothing,
}

impl Ignition {
    /// Whether anything was lit or placed.
    fn happened(self) -> bool {
        self != Self::Nothing
    }
}

/// Light `pos` (a block with a `lit` state) or place fire on `face`'s side,
/// as `LighterItem.useOn` does with `BaseFireBlock.canBePlacedAt`/`getState`.
fn ignite(host: &mut dyn ServerHost, pos: [i32; 3], face: [i32; 3]) -> Ignition {
    let Some(level) = in_place_level(&*host) else {
        return Ignition::Nothing;
    };
    let Some(state) = level.block_state(&*host, pos) else {
        return Ignition::Nothing;
    };
    let Some(block) = level.block(&*host, pos) else {
        return Ignition::Nothing;
    };
    let block_id = block.id(&*host).to_owned();
    if lightable(&*host, state, &block_id) {
        if level.block_property(&*host, pos, "lit").as_deref() == Some("true") {
            return Ignition::Nothing;
        }
        return if host.set_block_property(pos, "lit", "true") {
            Ignition::Lit
        } else {
            Ignition::Nothing
        };
    }
    // Place fire on the clicked face: a replaceable cell over a full solid
    // block (vanilla's canSurvive), soul fire over soul sand or soul soil.
    if place_fire(host, pos, face) {
        Ignition::Fire
    } else {
        Ignition::Nothing
    }
}

/// Place fire on `face`'s side of `pos`: the shared fire branch of the lighter's
/// block ignition and the sprayer's fiery hit, as `BaseFireBlock.getState` does.
/// True when a fire block was placed.
fn place_fire(host: &mut dyn ServerHost, pos: [i32; 3], face: [i32; 3]) -> bool {
    let Some(level) = in_place_level(&*host) else {
        return false;
    };
    let target = [pos[0] + face[0], pos[1] + face[1], pos[2] + face[2]];
    let Some(target_state) = level.block_state(&*host, target) else {
        return false;
    };
    if host.block_states().replaceable(target_state) != Some(true) {
        return false;
    }
    let below = [target[0], target[1] - 1, target[2]];
    let Some(below_state) = level.block_state(&*host, below) else {
        return false;
    };
    if host.block_states().is_solid_render(below_state) != Some(true) {
        return false;
    }
    let below_id = level.block(&*host, below).map(|block| block.id(&*host));
    let fire_id = match below_id.as_deref() {
        Some("minecraft:soul_sand" | "minecraft:soul_soil") => "minecraft:soul_fire",
        _ => "minecraft:fire",
    };
    let Some(fire) = host.block_state_id(fire_id) else {
        return false;
    };
    let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
    matches!(level.set_block(host, target, fire, flags), Ok(true))
}

/// The inventory slot number `ItemPlace::PlayerSlot` takes, from
/// `Inventory.tick`'s own numbering (main 0..=35, armour 100..=103, off hand -106).
fn inventory_slot(slot: i32) -> Option<u32> {
    match slot {
        0..=35 => u32::try_from(slot).ok(),
        100..=103 => u32::try_from(slot - 64).ok(),
        -106 => Some(40),
        _ => None,
    }
}

/// `minecraft:block_entity_data`: the component vanilla's
/// `BlockItem.updateCustomBlockEntityTag` applies to the placed block entity.
const BLOCK_ENTITY_DATA: &str = "minecraft:block_entity_data";

/// The component patch that carries a tank block's saved contents on its item -
/// upstream's item keeps its `TankContent` and restores it on placement (the
/// canister's "doesn't lose its contents", the barrel's `MultiBlockContainerBlockItem`).
fn carried_patch(saved: &Compound, type_id: &str) -> Compound {
    let mut payload = saved.clone();
    payload.insert("id".into(), Tag::String(type_id.into()));
    let mut patch = Compound::new();
    patch.insert(BLOCK_ENTITY_DATA.into(), Tag::Compound(payload));
    patch
}

/// Put a tank block's saved contents on its drop (the block entity is already
/// out of the world on a player's break, so `block_entity_data` is the held
/// copy). The item id and the block-entity type id are the same registry id.
fn carry_tank(level: &dyn LevelHost, event: &mut mod_api::BlockDropsEvent<'_>, block_id: &str) {
    let Some(entity) = event.block_entity else {
        return;
    };
    let Some(saved) = level.block_entity_data(entity) else {
        return;
    };
    let patch = carried_patch(&saved, block_id);
    let Some(item) = item_key(block_id) else {
        return;
    };
    for drop in event.drops.iter_mut() {
        if drop.stack.item() == item {
            let _ = drop.stack.apply_components(&patch);
        }
    }
}

/// The last analogue strength each burner reported, keyed by level id and
/// position: the `analog_output` hook gets no block-entity handle, so the
/// burner's own tick mirrors the value here and the Part reads the mirror
/// (the same pattern actuallyadditions proved at this pin).
type AnalogCache = HashMap<(String, [i32; 3]), i32>;

fn analog_cache() -> &'static Mutex<AnalogCache> {
    static ANALOG: OnceLock<Mutex<AnalogCache>> = OnceLock::new();
    ANALOG.get_or_init(|| Mutex::new(HashMap::new()))
}

fn analog_at(dimension: &str, pos: [i32; 3]) -> i32 {
    analog_cache()
        .lock()
        .expect("createdieselgenerators analog table lock poisoned")
        .get(&(dimension.to_owned(), pos))
        .copied()
        .unwrap_or(0)
        .clamp(0, 15)
}

/// The level this hook is running in, from the levels the host lists.
fn in_place_level(host: &dyn ServerHost) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|level| level.in_place(host))
}

/// The burner Part: the block-state hooks (placement axis, inside damage,
/// comparator output) and the block-entity tick that burns fuel and drives
/// the `blaze`/`lit` states.
struct BurnerPart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for BurnerPart {
    /// Upstream `BurnerBlock.entityInside`: a living entity inside a lit
    /// burner takes 1 campfire damage.
    fn entity_inside(&self, level: &mut dyn LevelRandomHost, event: &mut EntityInsideEvent<'_>) {
        if level.state_property(event.state, "lit") != Some("true") {
            return;
        }
        event.effects.run_before(
            InsideEffect::FireIgnite,
            EntityWrite::Hurt {
                source: None,
                amount: 1.0,
            },
        );
    }

    /// `HorizontalAxisKineticBlock`: the horizontal axis comes from the
    /// placer's yaw (west/east is x, north/south is z).
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let yaw = ((placement_yaw(event.context) % 360.0) + 360.0) % 360.0;
        let axis = if matches!(yaw as i32, 45..=134 | 225..=314) {
            "x"
        } else {
            "z"
        };
        level
            .state_with_property(event.state, "axis", axis)
            .map(Some)
    }

    /// `BurnerBlock.hasAnalogOutputSignal`.
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if level.state_block(event.state) == Some(BURNER) {
            event.output = true;
        }
    }

    /// `BurnerBlock.getAnalogOutputSignal`: the heat-derived strength the
    /// burner's tick mirrored.
    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if level.state_block(event.state) != Some(BURNER) {
            return;
        }
        event.output = analog_at(
            event.dimension.key().id(),
            [event.pos.x, event.pos.y, event.pos.z],
        );
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for BurnerPart {
    fn block_entity_ticks(&self, _host: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(&*host) else {
            return;
        };
        let mut state = read_burner(&event.entity.nbt);
        let before = state;
        state.redstone = level
            .best_neighbor_signal(&*host, event.pos)
            .unwrap_or(0)
            .clamp(0, 15);
        state.tick();
        // Compare against the saved state: a redstone change alone must persist
        // even when the heat it produces did not move.
        if state != before {
            event.entity.nbt = burner_patch(&state);
        }
        set_burner_state(host, level, event.pos, &state);
        publish_analog(host, level, event.pos, state.analog_output());
    }
}

/// The canister's block hooks: placement sets `facing` from the clicked face,
/// as upstream's `getStateForPlacement` does.
struct CanisterPart;

fn facing_name(face: mod_api::Direction) -> &'static str {
    use mod_api::Direction::{Down, East, North, South, Up, West};
    match face {
        Down => "down",
        Up => "up",
        North => "north",
        South => "south",
        West => "west",
        East => "east",
    }
}

/// The placer's yaw in degrees, in Minecraft's convention (0 south, 90 west,
/// 180 north, 270 east): a player's view angle, or the horizontal direction of
/// a directional placer (a dispenser) mapped onto the same convention.
fn placement_yaw(context: &mod_api::PlacementContext) -> f32 {
    match context.source {
        mod_api::PlacementSource::Player { yaw, .. } => yaw,
        mod_api::PlacementSource::Directional { direction } => match direction {
            mod_api::Direction::East => 270.0,
            mod_api::Direction::West => 90.0,
            mod_api::Direction::South => 0.0,
            mod_api::Direction::North => 180.0,
            _ => 0.0,
        },
        _ => 0.0,
    }
}

/// The placer's pitch in degrees (a player's view angle; a directional placer
/// is flat).
fn placement_pitch(context: &mod_api::PlacementContext) -> f32 {
    match context.source {
        mod_api::PlacementSource::Player { pitch, .. } => pitch,
        _ => 0.0,
    }
}

/// Whether the placer is sneaking (player placements only).
fn placement_sneaking(context: &mod_api::PlacementContext) -> bool {
    matches!(
        context.source,
        mod_api::PlacementSource::Player { sneaking: true, .. }
    )
}

#[mod_api::horizon_part]
impl mod_api::BlockPart for CanisterPart {
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        level
            .state_with_property(event.state, "facing", facing_name(event.context.face))
            .map(Some)
    }
}

/// The oil barrel's block hooks: placement follows upstream's axis rule - a
/// click on another barrel inherits its axis unless the player sneaks,
/// otherwise the clicked face's axis.
struct BarrelPart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for BarrelPart {
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let hit = event.context.hit_pos;
        if !placement_sneaking(event.context)
            && let Some(clicked) = level.block_state([hit.x, hit.y, hit.z])
            && level.state_block(clicked) == Some(OIL_BARREL)
            && let Some(axis) = level.state_property(clicked, "axis")
        {
            return level
                .state_with_property(event.state, "axis", axis)
                .map(Some);
        }
        let axis = match event.context.face {
            mod_api::Direction::Up | mod_api::Direction::Down => "y",
            mod_api::Direction::North | mod_api::Direction::South => "z",
            mod_api::Direction::East | mod_api::Direction::West => "x",
        };
        level
            .state_with_property(event.state, "axis", axis)
            .map(Some)
    }
}

/// The cement block Part: the hardening driver. Upstream hardens a cement
/// source from the fluid's random tick (1/30); the pin never random-ticks a mod
/// fluid, so the port arms a scheduled block tick from neighbour updates and
/// rolls the same 1/30 on each tick (recorded deviation in `notes.md`).
struct CementPart {
    colour: CementColour,
    block: BlockKey,
}

#[mod_api::horizon_part]
impl mod_api::BlockPart for CementPart {
    /// A neighbour changed: while this cell is still the cement block, keep one
    /// hardening tick armed (the fluid's first spread is the first update).
    fn neighbor_changed(&self, level: &mut dyn LevelWriteHost, event: &mut NeighborChangedEvent) {
        if level.state_block(event.state) != Some(self.colour.fluid_id()) {
            return;
        }
        let _ = level.schedule_block_tick([event.pos.x, event.pos.y, event.pos.z], self.block, 1);
    }

    /// The hardening tick: only a cement source rolls; a hit sets the concrete,
    /// a miss arms the next tick. Flowing cement and a changed block stop.
    fn tick_block(&self, level: &mut dyn LevelWriteHost, event: &mut TickBlockEvent) -> Flow {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let Some(state) = level.block_state(pos) else {
            return Flow::Continue;
        };
        let is_cement = level.state_block(state) == Some(self.colour.fluid_id());
        let source = level
            .fluid_state(pos)
            .is_some_and(|fluid| fluid.is_source());
        if runtime::cement_tick(is_cement, source) == CementTick::Stop {
            return Flow::Continue;
        }
        let draw = level
            .with_random(|random| random.next_int_bound(runtime::HARDEN_BOUND).ok())
            .flatten();
        let Some(draw) = draw else {
            return Flow::Continue;
        };
        if runtime::hardens(draw) {
            if let Some(concrete) = level.block_state_id(self.colour.concrete_id()) {
                let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
                let _ = level.set_block(pos, concrete, flags);
            }
        } else {
            let _ = level.schedule_block_tick(pos, self.block, 1);
        }
        Flow::Continue
    }
}

/// The decorative asphalt family: the upstream `speedFactor(1.25f)` on its
/// block properties, answered through the pin's `block_speed_factor` hook
/// (the block file has no speed-factor field).
struct AsphaltPart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for AsphaltPart {
    fn block_speed_factor(&self, _context: &dyn LoopContext, event: &mut BlockSpeedFactorEvent) {
        event.factor = runtime::ASPHALT_SPEED_FACTOR;
    }
}

/// The sheet metal panel's placement: upstream sets `roll` from the placer's
/// view (vertical look and an east/west horizontal direction). `facing` is the
/// template's own rule, which matches upstream's opposite-of-nearest-looking.
struct PanelPart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for PanelPart {
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let roll =
            if runtime::panel_roll(placement_yaw(event.context), placement_pitch(event.context)) {
                "true"
            } else {
                "false"
            };
        level
            .state_with_property(event.state, "roll", roll)
            .map(Some)
    }
}

/// The chemical turret's parts: the block's lighter-upgrade and controlling
/// player interactions, and the block entity's cycle that shoots.
struct TurretPart;

/// Squared distance between two points.
fn distance_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

impl TurretPart {
    /// The empty-hand control toggle (upstream `ChemicalTurretBlock.useItemOn`'s
    /// empty branch), shared by `use_item_on` and `use_without_item`: a second
    /// click releases, a click with nobody in control takes it within 3 blocks.
    /// The empty-hand route also runs after a click with an item falls through,
    /// so the real hand is checked first.
    fn control(
        host: &mut dyn ServerHost,
        player: u128,
        player_entity_id: i32,
        dimension_id: &str,
        pos: [i32; 3],
    ) -> Option<InteractionResult> {
        if !main_hand_empty(&*host, player) {
            return None;
        }
        let level = host.level(dimension_id)?;
        let entity = host.block_entity(level, pos)?;
        let saved = entity.data(&*host)?;
        let mut state = read_turret(&saved);
        if state.controller == Some(player_entity_id) {
            state.controller = None;
            let _ = entity.merge_data(host, turret_patch(&state));
            return Some(InteractionResult::Success);
        }
        if state.controller.is_some() {
            return None;
        }
        let at = u32::try_from(player_entity_id)
            .ok()
            .and_then(|id| host.entity(id))
            .and_then(|player| player.position(&*host));
        let centre = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.5,
            f64::from(pos[2]) + 0.5,
        ];
        let range_sq = runtime::TURRET_CONTROL_RANGE * runtime::TURRET_CONTROL_RANGE;
        if at.is_none_or(|at| distance_sq(at, centre) > range_sq) {
            // Upstream sends "too far away", takes nothing and still
            // consumes the click (ItemInteractionResult.SUCCESS).
            return Some(InteractionResult::Success);
        }
        state.controller = Some(player_entity_id);
        let _ = entity.merge_data(host, turret_patch(&state));
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl mod_api::BlockPart for TurretPart {
    /// `ChemicalTurretBlock.useItemOn`: an empty hand takes or releases the
    /// turret's control; the lighter upgrades it (one lighter, survival).
    /// Anything else - a stick included - falls through untouched.
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let click = event.click;
        let Some(stack) = click.stack else {
            return TurretPart::control(
                host,
                click.player,
                click.player_entity_id,
                click.dimension.key().id(),
                click.pos,
            );
        };
        if stack.item().id(&*host) != LIGHTER {
            return None;
        }
        let level = host.level(click.dimension.key().id())?;
        let entity = host.block_entity(level, click.pos)?;
        let saved = entity.data(&*host)?;
        let mut state = read_turret(&saved);
        if state.lighter {
            return None;
        }
        state.lighter = true;
        entity.merge_data(host, turret_patch(&state)).ok()?;
        consume_one_selected(host, click.player, LIGHTER);
        Some(InteractionResult::Success)
    }

    /// The empty-hand click's other route (vanilla `useWithoutItem`).
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let click = event.click;
        TurretPart::control(
            host,
            click.player,
            click.player_entity_id,
            click.dimension.key().id(),
            click.pos,
        )
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for TurretPart {
    fn block_entity_ticks(&self, _host: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(&*host) else {
            return;
        };
        let mut state = read_turret(&event.entity.nbt);
        let before = state;
        if let Some(id) = state.controller {
            let player = u32::try_from(id).ok().and_then(|id| host.entity(id));
            let release = match player {
                None => true,
                Some(player) => {
                    let mut release = player.is_crouching(&*host).unwrap_or(false);
                    let centre = [
                        f64::from(event.pos[0]) + 0.5,
                        f64::from(event.pos[1]) + 0.5,
                        f64::from(event.pos[2]) + 0.5,
                    ];
                    if let Some(at) = player.position(&*host) {
                        release |= distance_sq(at, centre)
                            > runtime::TURRET_CONTROL_RANGE * runtime::TURRET_CONTROL_RANGE;
                    }
                    if !release {
                        let rotation = player.rotation(&*host).unwrap_or([0.0, 0.0]);
                        let yaw = player.head_yaw(&*host).unwrap_or(rotation[0]);
                        let (vertical, horizontal) = runtime::player_aim(yaw, rotation[1]);
                        state.vertical = vertical;
                        state.horizontal = horizontal;
                    }
                    release
                }
            };
            if release {
                state.controller = None;
            }
        }
        state.redstone = level
            .best_neighbor_signal(&*host, event.pos)
            .unwrap_or(0)
            .clamp(0, 15);
        let shot = state.tick();
        if state != before {
            event.entity.nbt = turret_patch(&state);
        }
        if let Some(shot) = shot {
            fire_turret(host, level, event.pos, shot);
        }
    }
}

/// The lighter Part: the air toggle, the block ignition and the inventory tick
/// that resets an unfuelled flame (upstream's `LighterItem`).
struct LighterPart;

#[mod_api::horizon_part]
impl ItemPart for LighterPart {
    /// `LighterItem.use`: open/close; opening ignites when the fluid burns.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        let mut lighter = read_lighter(event.stack);
        let sneaking = host
            .player(event.player)
            .and_then(|player| player.entity().is_shift_key_down(&*host))
            .unwrap_or(false);
        lighter.toggle(sneaking);
        write_held_lighter(host, event.player, event.hand, &lighter);
        Some(InteractionResult::Success)
    }

    /// `LighterItem.useOn`: light a campfire/candle/tagged block or place fire;
    /// a lighter that is not ignited (or lights nothing) toggles instead.
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            // The client answers the same consuming result without the write:
            // otherwise its prediction falls through and sends a UseItem
            // packet the server would run as a second use of the lighter.
            return Some(InteractionResult::Success);
        };
        let mut lighter = read_lighter(event.stack);
        let acted = lighter.mode == LighterMode::OpenIgnited
            && ignite(host, event.pos, event.face).happened();
        if acted {
            lighter.light();
        } else {
            lighter.toggle(false);
        }
        write_held_lighter(host, event.player, event.hand, &lighter);
        Some(InteractionResult::Success)
    }

    /// `LighterItem.inventoryTick`: an ignited flame with no burnable fluid
    /// left goes back to open.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        let mut lighter = read_lighter(event.stack);
        let before = lighter;
        lighter.tick();
        if lighter == before {
            return;
        }
        let Some(slot) = inventory_slot(event.slot) else {
            return;
        };
        let mut changed = event.stack.clone();
        if changed.apply_components(&lighter_patch(&lighter)).is_err() {
            return;
        }
        if let Some(player) = host.players().acting_player() {
            let _ = player.set_inventory_slot(host, slot, Some(changed));
        }
    }
}

/// Which of the two sprayer items `id` is, if either: the lighter flag.
fn sprayer_lighter(id: &str) -> Option<bool> {
    match id {
        CHEMICAL_SPRAYER => Some(false),
        CHEMICAL_SPRAYER_LIGHTER => Some(true),
        _ => None,
    }
}

/// The sprayer a stack carries, from its `minecraft:custom_data`.
fn read_sprayer(stack: &mod_api::ItemStack) -> Sprayer {
    let Some(patch) = stack.components() else {
        return Sprayer::default();
    };
    let Some(Tag::Compound(data)) = patch.as_nbt().get(&CUSTOM_DATA.into()) else {
        return Sprayer::default();
    };
    let fluid = match data.get(&KEY_TOOL_FLUID.into()) {
        Some(Tag::String(id)) => {
            let id = id.to_string_lossy();
            FluidKind::from_fluid_id(id.as_ref())
        }
        _ => None,
    };
    let amount = match data.get(&KEY_TOOL_AMOUNT.into()) {
        Some(Tag::Int(value)) => i64::from(*value),
        _ => 0,
    };
    Sprayer::normalized(fluid, amount)
}

/// The `minecraft:custom_data` patch for a sprayer: the Fluid key is always
/// written (`minecraft:empty` for an empty tank) so the patch never leaves a
/// stale identity behind.
fn sprayer_patch(sprayer: &Sprayer) -> Compound {
    let mut data = Compound::new();
    data.insert(
        KEY_TOOL_FLUID.into(),
        Tag::String(
            sprayer
                .fluid
                .map_or("minecraft:empty", FluidKind::fluid_id)
                .into(),
        ),
    );
    data.insert(KEY_TOOL_AMOUNT.into(), Tag::Int(sprayer.amount as i32));
    let mut patch = Compound::new();
    patch.insert(CUSTOM_DATA.into(), Tag::Compound(data));
    patch
}

/// Rewrite the held sprayer in place (the pin's held-stack edit), as the
/// lighter's write does.
fn write_held_sprayer(
    host: &mut dyn ServerHost,
    player: u128,
    hand: Hand,
    sprayer: &Sprayer,
) -> bool {
    let place = ItemPlace::PlayerHand { player, hand };
    let patch = sprayer_patch(sprayer);
    host.transaction(|host, tx| -> Result<bool, ()> {
        Ok(place.edit(host, tx, |stack| {
            let _ = stack.apply_components(&patch);
        }))
    })
    .unwrap_or(false)
}

/// What a spray's ray meets first.
enum SprayTarget {
    Entity(mod_api::EntityRef),
    /// The block hit and the face offset (the neighbour cell on that face).
    Block([i32; 3], [i32; 3]),
    None,
}

/// The face offset of a block face; `None` for a face this port does not know
/// (the enum is non-exhaustive).
fn face_offset(face: mod_api::BlockFace) -> Option<[i32; 3]> {
    use mod_api::BlockFace::{Down, East, North, South, Up, West};
    Some(match face {
        Down => [0, -1, 0],
        Up => [0, 1, 0],
        North => [0, 0, -1],
        South => [0, 0, 1],
        West => [-1, 0, 0],
        East => [1, 0, 0],
        _ => return None,
    })
}

/// The spray's ray: the shooter's eyes along its view vector,
/// [`runtime::SPRAY_RANGE`] blocks, entities first (the pin's
/// `ProjectileUtil` test), then the hinted block face, then a block outline.
fn spray_target(
    host: &mut dyn ServerHost,
    entity_id: i32,
    block_hint: Option<([i32; 3], [i32; 3])>,
) -> SprayTarget {
    let id = u32::try_from(entity_id).ok();
    let Some(shooter) = id.and_then(|id| host.entity(id)) else {
        return SprayTarget::None;
    };
    let eye = shooter.eye_position(&*host);
    let view = shooter.view_vector(&*host);
    let (Some(eye), Some(view)) = (eye, view) else {
        return SprayTarget::None;
    };
    let range = runtime::SPRAY_RANGE;
    let to = [
        eye[0] + view[0] * range,
        eye[1] + view[1] * range,
        eye[2] + view[2] * range,
    ];
    if let Some(level) = shooter.level(&*host)
        && let Some(hits) = level.ray_trace_entities(&*host, eye, to, 0.0, Some(shooter))
        && let Some(hit) = hits.first()
    {
        return SprayTarget::Entity(hit.entity);
    }
    if let Some((pos, face)) = block_hint {
        return SprayTarget::Block(pos, face);
    }
    if let Some(clip) = shooter.pick(&*host, range)
        && !clip.miss
        && let Some(offset) = face_offset(clip.face)
    {
        return SprayTarget::Block(clip.block, offset);
    }
    SprayTarget::None
}

/// A fiery hit: the upstream projectile's `setRemainingFireTicks(+100)` and
/// `hurt(inFire, 2)`.
fn ignite_entity(host: &mut dyn ServerHost, entity: mod_api::EntityRef, player: u128) {
    let causing = host.player(player).map(|player| player.entity());
    ignite_from(host, entity, causing);
}

/// A fiery hit with an optional causing entity: upstream's projectile
/// `setRemainingFireTicks(+100)` and `hurt(inFire, 2)`.
fn ignite_from(
    host: &mut dyn ServerHost,
    entity: mod_api::EntityRef,
    causing: Option<mod_api::EntityRef>,
) {
    let current = entity.fire_ticks(&*host).unwrap_or(0);
    let ticks = current.saturating_add(runtime::SPRAY_FIRE_TICKS);
    let _ = entity.set_remaining_fire_ticks(host, ticks);
    let _ = entity.hurt(
        host,
        "minecraft:in_fire",
        runtime::SPRAY_FIRE_DAMAGE,
        None,
        causing,
    );
}

/// One turret shot, resolved instantly along the barrel (upstream's flying
/// projectile, the same deviation the sprayer records): the first entity hit
/// takes the fluid's effect, else the block face catches fire for a fiery
/// fluid.
fn fire_turret(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], shot: TurretShot) {
    let centre = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    let direction = shot.direction;
    let tip = [
        centre[0] + direction[0] * runtime::TURRET_BARREL_LENGTH,
        centre[1] + runtime::TURRET_BARREL_HEIGHT + direction[1] * runtime::TURRET_BARREL_LENGTH,
        centre[2] + direction[2] * runtime::TURRET_BARREL_LENGTH,
    ];
    let to = [
        tip[0] + direction[0] * runtime::TURRET_RANGE,
        tip[1] + direction[1] * runtime::TURRET_RANGE,
        tip[2] + direction[2] * runtime::TURRET_RANGE,
    ];
    if let Some(hits) = level.ray_trace_entities(&*host, tip, to, 0.0, None)
        && let Some(hit) = hits.first()
    {
        let entity = hit.entity;
        if shot.fiery {
            ignite_from(host, entity, None);
        } else {
            let _ = entity.hurt(
                host,
                "minecraft:generic",
                runtime::SPRAY_HIT_DAMAGE,
                None,
                None,
            );
        }
        return;
    }
    if let Some(clip) = level.clip(&*host, tip, to, ClipBlock::Collider, ClipFluid::None)
        && !clip.miss
        && let Some(offset) = face_offset(clip.face)
        && shot.fiery
    {
        let _ = place_fire(host, clip.block, offset);
    }
}

/// The sprayer Part: one spray per right-click in the direction the player
/// looks (upstream's projectile hit test, resolved instantly - recorded as a
/// deviation in `notes.md`).
struct SprayerPart {
    lighter: bool,
}

impl SprayerPart {
    /// Spray once from the held stack: what the ray meets takes the effect, the
    /// tank loses one mB (never in creative, as upstream only writes back
    /// outside it). True when a spray happened.
    fn spray(
        &self,
        host: &mut dyn ServerHost,
        player: u128,
        entity_id: i32,
        hand: Hand,
        stack: &mod_api::ItemStack,
        block_hint: Option<([i32; 3], [i32; 3])>,
    ) -> bool {
        let mut sprayer = read_sprayer(stack);
        if !sprayer.can_spray() {
            return false;
        }
        let target = spray_target(host, entity_id, block_hint);
        let Some(effect) = sprayer.spray(self.lighter) else {
            return false;
        };
        match effect {
            SprayEffect::Fire => match target {
                SprayTarget::Entity(entity) => ignite_entity(host, entity, player),
                SprayTarget::Block(pos, face) => {
                    place_fire(host, pos, face);
                }
                SprayTarget::None => {}
            },
            SprayEffect::Damage => {
                if let SprayTarget::Entity(entity) = target {
                    let causing = host.player(player).map(|player| player.entity());
                    let _ = entity.hurt(
                        host,
                        "minecraft:generic",
                        runtime::SPRAY_HIT_DAMAGE,
                        None,
                        causing,
                    );
                }
            }
        }
        let creative = host
            .player(player)
            .and_then(|player| player.has_infinite_materials(&*host))
            .unwrap_or(false);
        if !creative {
            write_held_sprayer(host, player, hand, &sprayer);
        }
        true
    }
}

#[mod_api::horizon_part]
impl ItemPart for SprayerPart {
    /// `ChemicalSprayerItem.use`: one spray of the tank, along the view ray.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        let (player, entity_id, hand) = (event.player, event.player_entity_id, event.hand);
        let sprayed = self.spray(host, player, entity_id, hand, event.stack, None);
        sprayed.then_some(InteractionResult::Success)
    }

    /// A right-click on a block: the same spray, with the clicked face as the
    /// block target when the ray meets nothing first.
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            // The same consuming answer without the write, as the lighter.
            return Some(InteractionResult::Success);
        };
        let (player, entity_id, hand) = (event.player, event.player_entity_id, event.hand);
        let hint = Some((event.pos, event.face));
        let sprayed = self.spray(host, player, entity_id, hand, event.stack, hint);
        sprayed.then_some(InteractionResult::Success)
    }
}

/// Mirror the heat's comparator strength and wake comparators when it moves.
fn publish_analog(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], strength: i32) {
    let dimension = level.dimension().id(&*host).unwrap_or_default();
    let changed = {
        let mut map = analog_cache()
            .lock()
            .expect("createdieselgenerators analog table lock poisoned");
        map.insert((dimension, pos), strength) != Some(strength)
    };
    if changed && let Some(state) = level.block_state(&*host, pos) {
        let _ = level.update_neighbors(host, pos, state, NeighbourUpdate::OutputSignal);
    }
}

/// Push the burner's `blaze`/`lit` states when they differ from the world's.
fn set_burner_state(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    state: &BurnerState,
) {
    let blaze = state.blaze().name();
    if level.block_property(&*host, pos, "blaze").as_deref() != Some(blaze) {
        host.set_block_property(pos, "blaze", blaze);
    }
    let lit = if state.lit() { "true" } else { "false" };
    if level.block_property(&*host, pos, "lit").as_deref() != Some(lit) {
        host.set_block_property(pos, "lit", lit);
    }
}

// --- oil scanner: upstream's OilScannerItem over a per-chunk oil map ---

/// The oil scanner item (upstream's `OilScannerItem`, stack 1).
const OIL_SCANNER: &str = "createdieselgenerators:oil_scanner";

/// The scanner's numeric item model property (upstream's
/// `oil_scanner_state` override predicate): declared at client start and
/// answered per stack from the stored state.
const OIL_SCANNER_STATE_PROPERTY: &str = "createdieselgenerators:oil_scanner_state";

/// The saved keys of a scanner's search inside `minecraft:custom_data`
/// (upstream's `oil_scanner_progress` / `oil_scanner_state` components).
const KEY_SCANNER_PROGRESS: &str = "Progress";
const KEY_SCANNER_STATE: &str = "State";

/// The per-chunk oil overrides, upstream's `OilChunksSavedData` map: the amount
/// a chunk was set to (by extraction or a datapack write). A chunk without one
/// reads its seed-derived base amount. Kept on the chunk's own saved data, so
/// it survives a reload (`AttachmentType` with an on-disk codec).
static OIL_CHUNKS: AttachmentType<i32> = AttachmentType {
    namespace: "createdieselgenerators",
    name: "oil_chunk",
    default: || 0,
    codec: Some(AttachmentCodec {
        encode: encode_oil_chunk,
        decode: decode_oil_chunk,
    }),
    copy_on_death: false,
    sync: false,
};

/// The saved form of one chunk's oil amount: `{amount: <mB>}`.
fn encode_oil_chunk(amount: &i32) -> Result<Compound, AttachmentError> {
    let mut data = Compound::new();
    data.insert("amount".into(), Tag::Int(*amount));
    Ok(data)
}

fn decode_oil_chunk(data: &Compound) -> Result<i32, AttachmentError> {
    match data.get(&"amount".into()) {
        Some(Tag::Int(amount)) => Ok(*amount),
        _ => Err(AttachmentError::Decode),
    }
}

/// The stored override of `chunk`, if one was ever written.
fn stored_oil(host: &mut dyn ServerHost, chunk: [i32; 2]) -> Option<i32> {
    OIL_CHUNKS
        .get_existing(host.attachments(), Holder::Chunk(chunk))
        .ok()
        .flatten()
}

/// A chunk's oil, upstream `OilChunksSavedData.getChunkOilAmount`: a stored
/// override (capped to a bottomless supply), else the seed-derived base.
fn oil_chunk_amount(host: &mut dyn ServerHost, level: LevelRef, chunk: [i32; 2]) -> i32 {
    if let Some(amount) = stored_oil(host, chunk) {
        return if amount > runtime::OIL_CHUNK_INFINITE_THRESHOLD {
            i32::MAX
        } else {
            amount
        };
    }
    oil_base_amount(host, level, chunk)
}

/// The seed-derived oil of `chunk`, upstream `getBaseOilAmount`: Perlin noise at
/// the chunk corner, capped by the chunk's biomes (high-oil raises the cap, a
/// denied biome empties it). The biome is sampled over the chunk's whole
/// 60..110 block window, as upstream's `getBiomesInChunk` does.
fn oil_base_amount(host: &mut dyn ServerHost, level: LevelRef, chunk: [i32; 2]) -> i32 {
    let Some(seed) = level.seed(&*host) else {
        return 0;
    };
    let mut biomes: Vec<String> = Vec::new();
    let (min_x, min_z) = (chunk[0] * 16, chunk[1] * 16);
    for x in min_x..=(min_x + 15) {
        for z in min_z..=(min_z + 15) {
            for y in 60..110 {
                let Some(biome) = level.biome_at(&*host, [x, y, z]) else {
                    continue;
                };
                if !biomes.contains(&biome) {
                    biomes.push(biome);
                }
            }
        }
    }
    let mut high_oil = false;
    let mut denied = false;
    let oil_tag = "createdieselgenerators:oil_biomes";
    let deny_tag = "createdieselgenerators:deny_oil_biomes";
    for biome in &biomes {
        high_oil |= level.biome_in_tag(&*host, biome, oil_tag) == Some(true);
        denied |= level.biome_in_tag(&*host, biome, deny_tag) == Some(true);
    }
    runtime::oil_amount(
        runtime::oil_noise_value(seed, chunk[0], chunk[1]),
        high_oil,
        denied,
    )
}

/// What an oil scanner stack carries: the search counter (absent when idle)
/// and the last result state (0 searching, 1 none, 2 a bit, 3 loads).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Scanner {
    progress: Option<i32>,
    state: i32,
}

/// The scanner a stack carries, from its `minecraft:custom_data`.
fn read_scanner(stack: &mod_api::ItemStack) -> Scanner {
    let Some(patch) = stack.components() else {
        return Scanner::default();
    };
    let Some(Tag::Compound(data)) = patch.as_nbt().get(&CUSTOM_DATA.into()) else {
        return Scanner::default();
    };
    let progress = match data.get(&KEY_SCANNER_PROGRESS.into()) {
        Some(Tag::Int(value)) => Some(*value),
        _ => None,
    };
    let state = match data.get(&KEY_SCANNER_STATE.into()) {
        Some(Tag::Int(value)) => *value,
        _ => 0,
    };
    Scanner { progress, state }
}

/// The `minecraft:custom_data` patch for a scanner.
fn scanner_patch(scanner: &Scanner) -> Compound {
    let mut data = Compound::new();
    if let Some(progress) = scanner.progress {
        data.insert(KEY_SCANNER_PROGRESS.into(), Tag::Int(progress));
    }
    data.insert(KEY_SCANNER_STATE.into(), Tag::Int(scanner.state));
    let mut patch = Compound::new();
    patch.insert(CUSTOM_DATA.into(), Tag::Compound(data));
    patch
}

/// Rewrite the held scanner in place (the pin's held-stack edit).
fn write_held_scanner(
    host: &mut dyn ServerHost,
    player: u128,
    hand: Hand,
    scanner: &Scanner,
) -> bool {
    let place = ItemPlace::PlayerHand { player, hand };
    let patch = scanner_patch(scanner);
    host.transaction(|host, tx| -> Result<bool, ()> {
        Ok(place.edit(host, tx, |stack| {
            let _ = stack.apply_components(&patch);
        }))
    })
    .unwrap_or(false)
}

/// The oil scanner Part: the right-click search and the inventory tick that
/// counts it down and reads the chunk (upstream's `OilScannerItem`).
struct ScannerPart;

#[mod_api::horizon_part]
impl ItemPart for ScannerPart {
    /// `OilScannerItem.use`: below the Y limit it starts a 20-tick search;
    /// above it, only the "too high" line.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            // The client's prediction answers the same consuming result
            // without writing (the lighter's recorded interaction rule).
            return Some(InteractionResult::Success);
        };
        let Some(player) = host.player(event.player) else {
            return Some(InteractionResult::Success);
        };
        let Some(pos) = player.entity().block_position(&*host) else {
            return Some(InteractionResult::Success);
        };
        if pos[1] < runtime::MAX_OIL_SCANNER_LEVEL {
            let scanner = Scanner {
                progress: Some(runtime::OIL_SCANNER_SEARCH_TICKS),
                state: 0,
            };
            write_held_scanner(host, event.player, event.hand, &scanner);
            let _ = player.action_bar(host, Text::literal("Searching for Oil ..."));
        } else {
            let _ = player.action_bar(
                host,
                Text::literal("You Are too high up to Check for Oil Deposits!"),
            );
        }
        Some(InteractionResult::Success)
    }

    /// `OilScannerItem.inventoryTick`: a started search counts down; at zero
    /// it reads the chunk, stores the result state and sends the action bar.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        let scanner = read_scanner(event.stack);
        let Some(progress) = scanner.progress else {
            return;
        };
        if scanner.state != 0 {
            return;
        }
        let Some(player) = host.players().acting_player() else {
            return;
        };
        let Some(level) = player_level(&*host, player.uuid()) else {
            return;
        };
        let mut next = scanner;
        if progress == 0 {
            next.progress = Some(runtime::OIL_SCANNER_SEARCH_TICKS);
            let chunk = player
                .entity()
                .block_position(&*host)
                .map_or([0, 0], |pos| [pos[0] >> 4, pos[2] >> 4]);
            let amount = oil_chunk_amount(host, level, chunk);
            next.state = runtime::scanner_state(amount);
            let _ = player.action_bar(host, Text::literal(runtime::scanner_message(amount)));
        }
        next.progress = next.progress.map(|left| left - 1);
        let Some(slot) = inventory_slot(event.slot) else {
            return;
        };
        let mut changed = event.stack.clone();
        if changed.apply_components(&scanner_patch(&next)).is_err() {
            return;
        }
        let _ = player.set_inventory_slot(host, slot, Some(changed));
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, context: &RegistrationContext) {
        for (kind, id) in ENGINES {
            let tank_mb = kind.tank_mb();
            let engine = r.block_key(id);
            // FE buffer: filled by the engine only, given out on every face.
            // The `..Default::default()` fills fields this pin's buffer grew.
            let buffer = ModEnergyBuffer {
                capacity: runtime::FE_CAPACITY as i32,
                max_insert: 0,
                max_extract: 1_000,
                insert_faces: [false; 6],
                extract_faces: [true; 6],
                ..Default::default()
            };
            r.block_energy(&engine, buffer);
            // One tank of this tier's upstream size, every face in/out.
            let mut tanks = ModFluidTanks::default();
            tanks.tanks = vec![tank_mb as i32];
            tanks.faces = std::array::from_fn(|_| vec![0]);
            tanks.inputs = vec![0];
            tanks.outputs = vec![0];
            r.block_fluids(&engine, tanks);

            let short = id.strip_prefix("createdieselgenerators:").unwrap_or(id);
            let be_kind = r.block_entity_type(short).blocks(&[short]).build();
            if let Err(error) = r.block_entity_part(&be_kind, EnginePart { kind }) {
                context.refuse(&error.to_string());
            }
            remember_item(id, r.item_key(id));
        }
        // The burner: upstream's 100 mB tank, reachable from every face but
        // the top (BurnerBlockEntity.registerCapabilities refuses UP).
        let burner = r.block_key(BURNER);
        let mut burner_tanks = ModFluidTanks::default();
        burner_tanks.tanks = vec![BurnerState::TANK_MB as i32];
        burner_tanks.faces =
            std::array::from_fn(|face| if face == 1 { Vec::new() } else { vec![0] });
        burner_tanks.inputs = vec![0];
        burner_tanks.outputs = vec![0];
        r.block_fluids(&burner, burner_tanks);
        let burner_be = r.block_entity_type("burner").blocks(&["burner"]).build();
        // The BE part attachment also installs the part's BlockPart hooks on the
        // burner block (attaching it twice is refused by the game).
        if let Err(error) = r.block_entity_part(&burner_be, BurnerPart) {
            context.refuse(&error.to_string());
        }
        remember_item(BURNER, r.item_key(BURNER));
        remember_item(VANILLA_BUCKET, r.item_key(VANILLA_BUCKET));
        // The canister: upstream's 4,000 mB portable tank, every face in/out.
        let canister = r.block_key(CANISTER);
        let mut canister_tanks = ModFluidTanks::default();
        canister_tanks.tanks = vec![CanisterState::CAPACITY_MB as i32];
        canister_tanks.faces = std::array::from_fn(|_| vec![0]);
        canister_tanks.inputs = vec![0];
        canister_tanks.outputs = vec![0];
        r.block_fluids(&canister, canister_tanks);
        let _canister_be = r
            .block_entity_type("canister")
            .blocks(&["canister"])
            .build();
        r.block_part(canister, CanisterPart);
        remember_item(CANISTER, r.item_key(CANISTER));
        // The oil barrel: upstream's per-block tank (Create's 8 buckets),
        // every face in/out; the multiblock scaling is not expressible (the
        // capability's tank size is fixed at registration).
        let barrel = r.block_key(OIL_BARREL);
        let mut barrel_tanks = ModFluidTanks::default();
        barrel_tanks.tanks = vec![BarrelState::CAPACITY_MB as i32];
        barrel_tanks.faces = std::array::from_fn(|_| vec![0]);
        barrel_tanks.inputs = vec![0];
        barrel_tanks.outputs = vec![0];
        r.block_fluids(&barrel, barrel_tanks);
        let _barrel_be = r
            .block_entity_type("oil_barrel")
            .blocks(&["oil_barrel"])
            .build();
        r.block_part(barrel, BarrelPart);
        remember_item(OIL_BARREL, r.item_key(OIL_BARREL));
        // The cement family: 16 world fluids, each bringing its engine block
        // and bucket, with the hardening part on the block.
        for colour in CementColour::ALL {
            // `WorldFluid` is non-exhaustive, so a struct literal is refused
            // (E0639): start from its defaults and set the upstream rules.
            let mut world = WorldFluid::default();
            world.tick_delay = runtime::CEMENT_TICK_DELAY;
            world.drop_off = runtime::CEMENT_DROP_OFF;
            world.slope_find_distance = runtime::CEMENT_SLOPE_FIND_DISTANCE;
            let _ = r.declare_world_fluid(colour.name(), world);
            let block = r.block_key(colour.fluid_id());
            r.block_part(block, CementPart { colour, block });
        }
        for fluid in FluidKind::ALL {
            remember_item(fluid.bucket_id(), r.item_key(fluid.bucket_id()));
        }
        // The decorative set: the asphalt family's speed factor and the sheet
        // metal panel's roll placement; the blocks and states themselves are
        // template content.
        for id in ASPHALT_BLOCKS {
            let block = r.block_key(id);
            r.block_part(block, AsphaltPart);
        }
        let panel = r.block_key(SHEET_METAL_PANEL);
        r.block_part(panel, PanelPart);
        // The chemical turret: upstream's 1,000 mB tank, reachable from the
        // DOWN face only (ChemicalTurretBlockEntity.registerCapabilities
        // refuses every side but DOWN, and null).
        let turret = r.block_key(CHEMICAL_TURRET);
        let mut turret_tanks = ModFluidTanks::default();
        turret_tanks.tanks = vec![runtime::TURRET_TANK_MB as i32];
        turret_tanks.faces =
            std::array::from_fn(|face| if face == 0 { vec![0] } else { Vec::new() });
        turret_tanks.inputs = vec![0];
        turret_tanks.outputs = vec![0];
        r.block_fluids(&turret, turret_tanks);
        let turret_be = r
            .block_entity_type("chemical_turret")
            .blocks(&["chemical_turret"])
            .build();
        if let Err(error) = r.block_entity_part(&turret_be, TurretPart) {
            context.refuse(&error.to_string());
        }
        remember_item(CHEMICAL_TURRET, r.item_key(CHEMICAL_TURRET));
        // The lighter: upstream's fuel-carrying ignition tool (200 mB item
        // tank in `minecraft:custom_data`).
        let lighter_item = r.item_key(LIGHTER);
        r.item_part(lighter_item, LighterPart);
        remember_item(LIGHTER, lighter_item);
        // The chemical sprayer and its lighter variant: the same 200 mB item
        // tank, one spray per click, the lighter flag deciding the fiery branch.
        let sprayer_item = r.item_key(CHEMICAL_SPRAYER);
        r.item_part(sprayer_item, SprayerPart { lighter: false });
        let sprayer_lighter_item = r.item_key(CHEMICAL_SPRAYER_LIGHTER);
        r.item_part(sprayer_lighter_item, SprayerPart { lighter: true });
        // The oil scanner: upstream's stack-1 tool that reads a chunk's oil.
        let scanner_item = r.item_key(OIL_SCANNER);
        r.item_part(scanner_item, ScannerPart);
    }

    /// Declare the scanner's numeric item model property once at client
    /// start, before resources load: the jar's `oil_scanner_state` override
    /// predicate, which its four models threshold on.
    fn register_range_select_item_model_property(
        &self,
        _context: &RegistrationContext,
        event: &mut RegisterRangeSelectItemModelPropertyEvent<'_>,
    ) {
        event.properties.push(OIL_SCANNER_STATE_PROPERTY.to_owned());
    }

    /// Answer the scanner's model property from the held stack's stored
    /// state: the jar's four overrides (0 rotating while searching, 1 none,
    /// 2 medium, 3 high), the same rule as [`runtime::scanner_model_value`].
    fn item_model_range_property(
        &self,
        host: &dyn ClientHost,
        event: &mut ItemModelRangePropertyEvent<'_>,
    ) {
        if event.property != OIL_SCANNER_STATE_PROPERTY {
            return;
        }
        if event.stack.item().id(host) != OIL_SCANNER {
            return;
        }
        event.value = runtime::scanner_model_value(read_scanner(event.stack).state);
    }

    /// A broken engine drops itself. The content loot table declares the
    /// same drop, but the furnace-template block entity rolls nothing for
    /// it in game (measured in the slice probe: survival break, empty
    /// drops), so the hook supplies the drop only when the table gave none.
    /// A broken canister keeps its tank on the dropped item as vanilla's
    /// `minecraft:block_entity_data` (upstream's "doesn't lose its contents").
    fn block_drops(
        &self,
        level: &dyn mod_api::LevelHost,
        event: &mut mod_api::BlockDropsEvent<'_>,
    ) -> Flow {
        let Some(block_id) = level.state_block(event.state) else {
            return Flow::Continue;
        };
        if block_id == CANISTER {
            carry_tank(level, event, CANISTER);
            return Flow::Continue;
        }
        if block_id == OIL_BARREL {
            carry_tank(level, event, OIL_BARREL);
            return Flow::Continue;
        }
        if block_id == CHEMICAL_TURRET {
            // ChemicalTurretBlock.onRemove: a lighter-upgraded turret pops
            // the lighter back out beside its own drop.
            let upgraded = event
                .block_entity
                .and_then(|entity| level.block_entity_data(entity))
                .is_some_and(|saved| read_turret(&saved).lighter);
            if upgraded && let Some(item) = item_key(LIGHTER) {
                event.drops.push(mod_api::ItemDrop::new(
                    mod_api::ItemStack::of(item),
                    [
                        f64::from(event.pos.x) + 0.5,
                        f64::from(event.pos.y) + 0.5,
                        f64::from(event.pos.z) + 0.5,
                    ],
                    [0.0, 0.0, 0.0],
                    10,
                ));
            }
            return Flow::Continue;
        }
        // The pin does not apply the jar's block_state_property-gated
        // set_count on a double slab (measured in game: one item dropped),
        // while the jar drops two. Grow the rolled drop to the jar's count;
        // a future pin that applies the table itself already gives two.
        if [ASPHALT_SLAB, CHIP_WOOD_SLAB].contains(&block_id)
            && let Some(drop) = event.drops.first_mut()
        {
            let want = runtime::slab_drop_count(
                level.state_property(event.state, "type"),
                drop.stack.count(),
            );
            if want > drop.stack.count() {
                let _ = drop.stack.grow(want - drop.stack.count());
            }
        }
        if !event.drops.is_empty() {
            return Flow::Continue;
        }
        if engine_kind(block_id).is_none() {
            return Flow::Continue;
        }
        let Some(item) = item_key(block_id) else {
            return Flow::Continue;
        };
        event.drops.push(mod_api::ItemDrop::new(
            mod_api::ItemStack::of(item),
            [
                f64::from(event.pos.x) + 0.5,
                f64::from(event.pos.y) + 0.5,
                f64::from(event.pos.z) + 0.5,
            ],
            [0.0, 0.0, 0.0],
            10,
        ));
        Flow::Continue
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new(
            "cdg engine <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg set <x:integer> <y:integer> <z:integer> <what:word> <amount:integer>",
        ));
        event.commands.push(Command::new(
            "cdg fill <x:integer> <y:integer> <z:integer> <fuel:word> <mb:integer>",
        ));
        event.commands.push(Command::new(
            "cdg burner <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg burner set <x:integer> <y:integer> <z:integer> <what:word> <amount:integer>",
        ));
        event.commands.push(Command::new(
            "cdg burner fill <x:integer> <y:integer> <z:integer> <fuel:word> <mb:integer>",
        ));
        event.commands.push(Command::new(
            "cdg canister <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg canister fill <x:integer> <y:integer> <z:integer> <fuel:word> <mb:integer>",
        ));
        event.commands.push(Command::new(
            "cdg barrel <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg barrel fill <x:integer> <y:integer> <z:integer> <fuel:word> <mb:integer>",
        ));
        event.commands.push(Command::new(
            "cdg cement <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg turret <x:integer> <y:integer> <z:integer>",
        ));
        event.commands.push(Command::new(
            "cdg turret fill <x:integer> <y:integer> <z:integer> <fluid:word> <mb:integer>",
        ));
        event.commands.push(Command::new(
            "cdg turret set <x:integer> <y:integer> <z:integer> <what:word> <amount:integer>",
        ));
        event.commands.push(Command::new("cdg lighter"));
        event
            .commands
            .push(Command::new("cdg lighter fill <fluid:word> <mb:integer>"));
        event.commands.push(Command::new("cdg sprayer"));
        event
            .commands
            .push(Command::new("cdg sprayer fill <fluid:word> <mb:integer>"));
        event.commands.push(Command::new("cdg scanner"));
        event.commands.push(Command::new("cdg oil"));
        event
            .commands
            .push(Command::new("cdg oil set <amount:integer>"));
    }

    /// A fuel bucket used on an engine fills its tank whole (upstream's
    /// fluid-handler rule): the bucket is consumed and an empty bucket takes
    /// its place in the hand (a larger stack leaves the empty bucket beside
    /// it in the same slot scan). A tank without a whole bucket of room - or
    /// holding a different fuel - refuses before anything moves; the huge
    /// tier's 100 mB tank always refuses a bucket. On a canister a fuel
    /// bucket fills it and an empty bucket drains one whole bucket out.
    fn use_item_on_block(&self, host: HostSide<'_>, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let click = event.click;
        let Some(stack) = click.stack else {
            return Flow::Continue;
        };
        let Some(level) = host.level(click.dimension.key().id()) else {
            return Flow::Continue;
        };
        let Some(block_id) = level
            .block(&*host, click.pos)
            .map(|block| block.id(&*host).to_owned())
        else {
            return Flow::Continue;
        };
        if block_id == CANISTER {
            return canister_interact(host, level, click, stack);
        }
        if block_id == OIL_BARREL {
            return barrel_interact(host, level, click, stack);
        }
        let Some(fuel) = FuelKind::from_bucket_id(&stack.item().id(&*host)) else {
            return Flow::Continue;
        };
        if block_id == BURNER {
            // The burner's 100 mB tank can never take a whole 1,000 mB bucket:
            // the same whole-bucket rule refuses it before anything moves.
            let Some(entity) = host.block_entity(level, click.pos) else {
                return Flow::Continue;
            };
            let Some(saved) = entity.data(&*host) else {
                return Flow::Continue;
            };
            let mut state = read_burner(&saved);
            if !state.bucket_fits() {
                return Flow::Cancel;
            }
            let accepted = state.fill(fuel, runtime::BUCKET_MB);
            if accepted != runtime::BUCKET_MB {
                return Flow::Cancel;
            }
            if entity.merge_data(host, burner_patch(&state)).is_err() {
                return Flow::Continue;
            }
            consume_one_bucket(host, click.player);
            return Flow::Cancel;
        }
        let Some(kind) = engine_kind(&block_id) else {
            return Flow::Continue;
        };
        let tank_mb = kind.tank_mb();
        let Some(entity) = host.block_entity(level, click.pos) else {
            return Flow::Continue;
        };
        let Some(saved) = entity.data(&*host) else {
            return Flow::Continue;
        };
        let mut state = read_state(&saved);
        if !state.bucket_fits(tank_mb) {
            return Flow::Cancel;
        }
        let accepted = state.fill(fuel, runtime::BUCKET_MB, tank_mb);
        if accepted != runtime::BUCKET_MB {
            return Flow::Cancel;
        }
        if entity.merge_data(host, state_patch(&state)).is_err() {
            return Flow::Continue;
        }
        consume_one_bucket(host, click.player);
        Flow::Cancel
    }

    /// `/cdg engine x y z` - exact parsed readout; `/cdg set … fe|fuel n` and
    /// `/cdg fill … <fuel> n` - harness writes. A position without our engine
    /// is refused by name.
    fn player_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerCommandEvent<'_>,
    ) -> Flow {
        let words: Vec<&str> = event.command.split_whitespace().collect();
        let reply = |event: &mut PlayerCommandEvent<'_>, text: String| {
            event.replies.push(Text::literal(text));
            Flow::Cancel
        };
        fn parse3<'a>(it: &mut impl Iterator<Item = &'a str>) -> Option<[i32; 3]> {
            Some([
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
                it.next()?.parse().ok()?,
            ])
        }
        match words.as_slice() {
            ["cdg", "engine", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg engine needs x y z".to_owned());
                };
                let Some(text) = engine_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_engine refused: no diesel engine at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "set", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg set needs x y z fe|fuel n".to_owned());
                };
                let (Some(what), Some(amount)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg set needs x y z fe|fuel n".to_owned());
                };
                match engine_set(host, event.player, [x, y, z], what, amount) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_set refused: no diesel engine at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg fill needs x y z fuel mb".to_owned());
                };
                let (Some(fuel), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg fill needs x y z fuel mb".to_owned());
                };
                let Some(fuel) = FuelKind::from_name(fuel) else {
                    return reply(event, format!("cdg_fill refused: unknown fuel '{fuel}'"));
                };
                match engine_fill(host, event.player, [x, y, z], fuel, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_fill refused: no diesel engine at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "burner", "set", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg burner set needs x y z valve|fuel n".to_owned());
                };
                let (Some(what), Some(amount)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg burner set needs x y z valve|fuel n".to_owned());
                };
                match burner_set(host, event.player, [x, y, z], what, amount) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_burner_set refused: no burner at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "burner", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg burner fill needs x y z fuel mb".to_owned());
                };
                let (Some(fuel), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg burner fill needs x y z fuel mb".to_owned());
                };
                let Some(fuel) = FuelKind::from_name(fuel) else {
                    return reply(
                        event,
                        format!("cdg_burner_fill refused: unknown fuel '{fuel}'"),
                    );
                };
                match burner_fill(host, event.player, [x, y, z], fuel, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_burner_fill refused: no burner at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "burner", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg burner needs x y z".to_owned());
                };
                let Some(text) = burner_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_burner refused: no burner at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "canister", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg canister fill needs x y z fuel mb".to_owned());
                };
                let (Some(word), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg canister fill needs x y z fluid mb".to_owned());
                };
                let Some(fluid) = FluidKind::from_name(word) else {
                    return reply(
                        event,
                        format!("cdg_canister_fill refused: unknown fluid '{word}'"),
                    );
                };
                match canister_fill(host, event.player, [x, y, z], fluid, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_canister_fill refused: no canister at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "canister", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg canister needs x y z".to_owned());
                };
                let Some(text) = canister_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_canister refused: no canister at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "barrel", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg barrel fill needs x y z fuel mb".to_owned());
                };
                let (Some(word), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg barrel fill needs x y z fluid mb".to_owned());
                };
                let Some(fluid) = FluidKind::from_name(word) else {
                    return reply(
                        event,
                        format!("cdg_barrel_fill refused: unknown fluid '{word}'"),
                    );
                };
                match barrel_fill(host, event.player, [x, y, z], fluid, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_barrel_fill refused: no oil barrel at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "barrel", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg barrel needs x y z".to_owned());
                };
                let Some(text) = barrel_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_barrel refused: no oil barrel at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "cement", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg cement needs x y z".to_owned());
                };
                let Some(text) = cement_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_cement refused: no cement fluid at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "turret", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(event, "cdg turret fill needs x y z fluid mb".to_owned());
                };
                let (Some(word), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg turret fill needs x y z fluid mb".to_owned());
                };
                let Some(fluid) = FluidKind::from_name(word) else {
                    return reply(
                        event,
                        format!("cdg_turret_fill refused: unknown fluid '{word}'"),
                    );
                };
                match turret_fill(host, event.player, [x, y, z], fluid, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_turret_fill refused: no chemical turret at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "turret", "set", rest @ ..] => {
                let mut it = rest.iter().copied();
                let Some([x, y, z]) = parse3(&mut it) else {
                    return reply(
                        event,
                        "cdg turret set needs x y z speed|redstone|lighter|cycle n".to_owned(),
                    );
                };
                let (Some(what), Some(amount)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(
                        event,
                        "cdg turret set needs x y z speed|redstone|lighter|cycle n".to_owned(),
                    );
                };
                match turret_set(host, event.player, [x, y, z], what, amount) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        format!("cdg_turret_set refused: no chemical turret at {x} {y} {z}"),
                    ),
                }
            }
            ["cdg", "turret", rest @ ..] => {
                let Some([x, y, z]) = parse3(&mut rest.iter().copied()) else {
                    return reply(event, "cdg turret needs x y z".to_owned());
                };
                let Some(text) = turret_readout(host, event.player, [x, y, z]) else {
                    return reply(
                        event,
                        format!("cdg_turret refused: no chemical turret at {x} {y} {z}"),
                    );
                };
                reply(event, text)
            }
            ["cdg", "lighter", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let (Some(word), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg lighter fill needs fluid mb".to_owned());
                };
                let Some(fluid) = FluidKind::from_name(word) else {
                    return reply(
                        event,
                        format!("cdg_lighter_fill refused: unknown fluid '{word}'"),
                    );
                };
                match lighter_fill(host, event.player, fluid, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        "cdg_lighter_fill refused: no lighter in the selected slot".to_owned(),
                    ),
                }
            }
            ["cdg", "lighter"] => {
                let Some(text) = lighter_readout(host, event.player) else {
                    return reply(
                        event,
                        "cdg_lighter refused: no lighter in the selected slot".to_owned(),
                    );
                };
                reply(event, text)
            }
            ["cdg", "sprayer", "fill", rest @ ..] => {
                let mut it = rest.iter().copied();
                let (Some(word), Some(mb)) =
                    (it.next(), it.next().and_then(|n| n.parse::<i64>().ok()))
                else {
                    return reply(event, "cdg sprayer fill needs fluid mb".to_owned());
                };
                let Some(fluid) = FluidKind::from_name(word) else {
                    return reply(
                        event,
                        format!("cdg_sprayer_fill refused: unknown fluid '{word}'"),
                    );
                };
                match sprayer_fill(host, event.player, fluid, mb) {
                    Some(text) => reply(event, text),
                    None => reply(
                        event,
                        "cdg_sprayer_fill refused: no sprayer in the selected slot".to_owned(),
                    ),
                }
            }
            ["cdg", "sprayer"] => {
                let Some(text) = sprayer_readout(host, event.player) else {
                    return reply(
                        event,
                        "cdg_sprayer refused: no sprayer in the selected slot".to_owned(),
                    );
                };
                reply(event, text)
            }
            ["cdg", "scanner"] => {
                let Some(text) = scanner_readout(host, event.player) else {
                    return reply(
                        event,
                        "cdg_scanner refused: no oil scanner in the selected slot".to_owned(),
                    );
                };
                reply(event, text)
            }
            ["cdg", "oil", "set", rest @ ..] => {
                let amount = rest.first().and_then(|word| word.parse::<i32>().ok());
                let Some(amount) = amount else {
                    return reply(event, "cdg oil set needs an amount".to_owned());
                };
                match oil_set(host, event.player, amount) {
                    Some(text) => reply(event, text),
                    None => reply(event, "cdg_oil_set refused: no acting player".to_owned()),
                }
            }
            ["cdg", "oil"] => match oil_readout(host, event.player) {
                Some(text) => reply(event, text),
                None => reply(event, "cdg_oil refused: no acting player".to_owned()),
            },
            _ => Flow::Continue,
        }
    }
}

fn player_level(host: &dyn ServerHost, player_id: u128) -> Option<mod_api::LevelRef> {
    host.player(player_id)?.level(host)
}

fn engine_at(host: &dyn ServerHost, level: mod_api::LevelRef, pos: [i32; 3]) -> Option<EngineKind> {
    level
        .block(host, pos)
        .and_then(|block| engine_kind(&block.id(host)))
}

fn engine_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    let kind = engine_at(host, level, pos)?;
    let saved = host.block_entity(level, pos)?.data(host)?;
    let state = read_state(&saved);
    let fuel_name = state.fuel.map_or("none", FuelKind::name);
    let row = state.fuel.map(|fuel| fuel.row(kind));
    let burning = state.fuel_mb > 0;
    let rpm = if burning {
        row.map_or(0, |row| row.rpm)
    } else {
        0
    };
    let strength = if burning {
        row.map_or(0, |row| row.strength)
    } else {
        0
    };
    Some(format!(
        "cdg_engine {} at {} {} {} fe={} fuel_mb={} debt_milli_mb={} fuel={} rpm={} strength={}",
        engine_id(kind),
        pos[0],
        pos[1],
        pos[2],
        state.fe,
        state.fuel_mb,
        state.debt_milli_mb,
        fuel_name,
        rpm,
        strength
    ))
}

fn engine_set(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    what: &str,
    amount: i64,
) -> Option<String> {
    let level = player_level(host, player_id)?;
    let kind = engine_at(&*host, level, pos)?;
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_state(&saved);
    match what {
        "fe" => state.set_fe(amount),
        "fuel" => state.set_fuel(amount, kind.tank_mb()),
        _ => return None,
    }
    entity.merge_data(host, state_patch(&state)).ok()?;
    engine_readout(host, player_id, pos)
}

fn engine_fill(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    fuel: FuelKind,
    mb: i64,
) -> Option<String> {
    let level = player_level(host, player_id)?;
    let kind = engine_at(&*host, level, pos)?;
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_state(&saved);
    state.set_tank(fuel, mb, kind.tank_mb());
    entity.merge_data(host, state_patch(&state)).ok()?;
    engine_readout(host, player_id, pos)
}

fn burner_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block(host, pos)
        .is_some_and(|block| block.id(host) == BURNER)
}

fn canister_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block(host, pos)
        .is_some_and(|block| block.id(host) == CANISTER)
}

fn barrel_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block(host, pos)
        .is_some_and(|block| block.id(host) == OIL_BARREL)
}

/// `/cdg burner x y z` - the burner's exact parsed state.
fn burner_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    if !burner_at(host, level, pos) {
        return None;
    }
    let saved = host.block_entity(level, pos)?.data(host)?;
    let state = read_burner(&saved);
    let fuel_name = state.fuel.map_or("none", FuelKind::name);
    Some(format!(
        "cdg_burner {BURNER} at {} {} {} fuel={} fuel_mb={} debt={} valve={} redstone={} heat={} multiplier={} blaze={} lit={} analog={}",
        pos[0],
        pos[1],
        pos[2],
        fuel_name,
        state.fuel_mb,
        state.debt,
        state.valve_milli,
        state.redstone,
        state.heat_milli,
        state.multiplier_milli(),
        state.blaze().name(),
        state.lit(),
        state.analog_output()
    ))
}

/// `/cdg burner set x y z valve|fuel n` - the harness writes.
fn burner_set(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    what: &str,
    amount: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !burner_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_burner(&saved);
    match what {
        "valve" => state.set_valve(amount),
        "fuel" => state.set_fuel(amount),
        _ => return None,
    }
    entity.merge_data(host, burner_patch(&state)).ok()?;
    burner_readout(&*host, player_id, pos)
}

/// `/cdg burner fill x y z <fuel> n` - the tank identity and amount.
fn burner_fill(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    fuel: FuelKind,
    mb: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !burner_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_burner(&saved);
    state.set_tank(fuel, mb);
    entity.merge_data(host, burner_patch(&state)).ok()?;
    burner_readout(&*host, player_id, pos)
}

/// `/cdg canister x y z` - the canister's exact parsed tank.
fn canister_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    if !canister_at(host, level, pos) {
        return None;
    }
    let saved = host.block_entity(level, pos)?.data(host)?;
    let state = read_canister(&saved);
    let fluid = state.fluid.map_or("none", FluidKind::name);
    Some(format!(
        "cdg_canister {CANISTER} at {} {} {} fluid={} amount={} capacity={}",
        pos[0],
        pos[1],
        pos[2],
        fluid,
        state.amount,
        CanisterState::CAPACITY_MB
    ))
}

/// `/cdg canister fill x y z <fluid> n` - the harness tank write, clamped.
fn canister_fill(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    fluid: FluidKind,
    mb: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !canister_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_canister(&saved);
    state.set_tank(fluid, mb);
    entity.merge_data(host, canister_patch(&state)).ok()?;
    canister_readout(&*host, player_id, pos)
}

/// `/cdg barrel x y z` - the oil barrel's exact parsed tank and block states.
fn barrel_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    if !barrel_at(host, level, pos) {
        return None;
    }
    let saved = host.block_entity(level, pos)?.data(host)?;
    let state = read_barrel(&saved);
    let fluid = state.fluid.map_or("none", FluidKind::name);
    let color = level
        .block_property(host, pos, "color")
        .unwrap_or_else(|| "none".to_owned());
    let axis = level
        .block_property(host, pos, "axis")
        .unwrap_or_else(|| "x".to_owned());
    Some(format!(
        "cdg_barrel {OIL_BARREL} at {} {} {} fluid={} amount={} capacity={} color={} axis={}",
        pos[0],
        pos[1],
        pos[2],
        fluid,
        state.amount,
        BarrelState::CAPACITY_MB,
        color,
        axis
    ))
}

/// `/cdg barrel fill x y z <fluid> n` - the harness tank write, clamped.
fn barrel_fill(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    fluid: FluidKind,
    mb: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !barrel_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_barrel(&saved);
    state.set_tank(fluid, mb);
    entity.merge_data(host, barrel_patch(&state)).ok()?;
    barrel_readout(&*host, player_id, pos)
}

fn turret_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block(host, pos)
        .is_some_and(|block| block.id(host) == CHEMICAL_TURRET)
}

/// `/cdg turret x y z` - the turret's exact parsed state.
fn turret_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    if !turret_at(host, level, pos) {
        return None;
    }
    let saved = host.block_entity(level, pos)?.data(host)?;
    let state = read_turret(&saved);
    let fluid = state.tank.fluid.map_or("none", FluidKind::name);
    let force = match runtime::shooting_force(state.speed) {
        Some(force) => format!("{force:.3}"),
        None => "none".to_owned(),
    };
    let controller = controller_name(state.controller);
    Some(format!(
        "cdg_turret {CHEMICAL_TURRET} at {} {} {} fluid={} amount={} capacity={} lighter={} speed={} redstone={} cycle={} aim={:.1}/{:.1} force={} controller={}",
        pos[0],
        pos[1],
        pos[2],
        fluid,
        state.tank.amount,
        runtime::TURRET_TANK_MB,
        state.lighter,
        state.speed,
        state.redstone,
        state.cycle,
        state.horizontal.rem_euclid(360.0),
        state.vertical,
        force,
        controller,
    ))
}

/// `/cdg turret set x y z speed|redstone|lighter n` - the harness writes
/// (speed stands in for Create's kinetic network, which is parent-blocked).
fn turret_set(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    what: &str,
    amount: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !turret_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_turret(&saved);
    match what {
        "speed" => state.speed = i32::try_from(amount).unwrap_or(i32::MAX),
        "redstone" => state.redstone = i32::try_from(amount.clamp(0, 15)).unwrap_or(0),
        "lighter" => state.lighter = amount != 0,
        "cycle" => {
            state.cycle = i32::try_from(amount)
                .unwrap_or(0)
                .rem_euclid(runtime::TURRET_CYCLE_TICKS);
        }
        _ => return None,
    }
    entity.merge_data(host, turret_patch(&state)).ok()?;
    turret_readout(&*host, player_id, pos)
}

/// `/cdg turret fill x y z <fluid> n` - the tank identity and amount.
fn turret_fill(
    host: &mut dyn ServerHost,
    player_id: u128,
    pos: [i32; 3],
    fluid: FluidKind,
    mb: i64,
) -> Option<String> {
    let level = player_level(&*host, player_id)?;
    if !turret_at(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let mut state = read_turret(&saved);
    state.tank.set_tank(fluid, mb);
    entity.merge_data(host, turret_patch(&state)).ok()?;
    turret_readout(&*host, player_id, pos)
}

/// `/cdg cement x y z` - the cement fluid block's exact parsed state.
fn cement_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    let block_id = level.block(host, pos)?.id(host).to_owned();
    let colour = CementColour::from_fluid_id(&block_id)?;
    let (fluid, source, amount) = match level.fluid_state(host, pos) {
        Some(fluid) => (
            if Some(fluid.fluid) == host.fluid_key(colour.fluid_id()) {
                colour.fluid_id()
            } else {
                "other"
            },
            fluid.is_source(),
            fluid.amount,
        ),
        None => ("minecraft:empty", false, 0),
    };
    Some(format!(
        "cdg_cement {block_id} at {} {} {} fluid={fluid} source={source} amount={amount}",
        pos[0], pos[1], pos[2]
    ))
}

/// The selected main-hand stack and its inventory slot.
fn selected_stack(host: &dyn ServerHost, player: u128) -> Option<(u32, mod_api::ItemStack)> {
    let player_ref = host.player(player)?;
    let selected = u32::try_from(player_ref.selected_slot(host)?).ok()?;
    player_ref
        .inventory_slots(host)?
        .into_iter()
        .find(|(slot, _)| *slot == selected)
}

/// `/cdg lighter` - the held lighter's exact parsed tank and mode.
fn lighter_readout(host: &dyn ServerHost, player: u128) -> Option<String> {
    let (_, stack) = selected_stack(host, player)?;
    if stack.item().id(host) != LIGHTER {
        return None;
    }
    let lighter = read_lighter(&stack);
    Some(format!(
        "cdg_lighter {LIGHTER} at held mode={} fluid={} amount={} capacity={}",
        lighter.mode.name(),
        lighter.fluid.map_or("none", FluidKind::name),
        lighter.amount,
        runtime::LIGHTER_CAPACITY_MB
    ))
}

/// `/cdg lighter fill <fluid> <mb>` - the harness tank write, clamped.
fn lighter_fill(
    host: &mut dyn ServerHost,
    player: u128,
    fluid: FluidKind,
    mb: i64,
) -> Option<String> {
    let (slot, stack) = selected_stack(&*host, player)?;
    if stack.item().id(&*host) != LIGHTER {
        return None;
    }
    let mut lighter = read_lighter(&stack);
    lighter.set_tank(fluid, mb);
    let mut changed = stack;
    changed.apply_components(&lighter_patch(&lighter)).ok()?;
    let player_ref = host.player(player)?;
    player_ref
        .set_inventory_slot(host, slot, Some(changed))
        .ok()?;
    lighter_readout(&*host, player)
}

/// `/cdg sprayer` - the held sprayer's exact parsed tank and variant.
fn sprayer_readout(host: &dyn ServerHost, player: u128) -> Option<String> {
    let (_, stack) = selected_stack(host, player)?;
    let id = stack.item().id(host);
    let lighter = sprayer_lighter(&id)?;
    let sprayer = read_sprayer(&stack);
    Some(format!(
        "cdg_sprayer {id} at held lighter={lighter} fluid={} amount={} capacity={}",
        sprayer.fluid.map_or("none", FluidKind::name),
        sprayer.amount,
        runtime::SPRAYER_CAPACITY_MB
    ))
}

/// `/cdg sprayer fill <fluid> <mb>` - the harness tank write, clamped.
fn sprayer_fill(
    host: &mut dyn ServerHost,
    player: u128,
    fluid: FluidKind,
    mb: i64,
) -> Option<String> {
    let (slot, stack) = selected_stack(&*host, player)?;
    sprayer_lighter(&stack.item().id(&*host))?;
    let mut sprayer = read_sprayer(&stack);
    sprayer.set_tank(fluid, mb);
    let mut changed = stack;
    changed.apply_components(&sprayer_patch(&sprayer)).ok()?;
    let player_ref = host.player(player)?;
    player_ref
        .set_inventory_slot(host, slot, Some(changed))
        .ok()?;
    sprayer_readout(&*host, player)
}

/// `/cdg scanner` - the held oil scanner's exact parsed search state.
fn scanner_readout(host: &dyn ServerHost, player: u128) -> Option<String> {
    let (_, stack) = selected_stack(host, player)?;
    if stack.item().id(host) != OIL_SCANNER {
        return None;
    }
    let scanner = read_scanner(&stack);
    let progress = match scanner.progress {
        Some(progress) => progress.to_string(),
        None => "none".to_owned(),
    };
    Some(format!(
        "cdg_scanner {OIL_SCANNER} at held progress={progress} state={} model={} value={}",
        scanner.state,
        runtime::scanner_model_name(scanner.state),
        runtime::scanner_model_value(scanner.state),
    ))
}

/// The readout's word for an amount: the scanner state, with a bottomless
/// supply named apart.
fn oil_state_name(amount: i32) -> &'static str {
    if amount == i32::MAX {
        return "bottomless";
    }
    match runtime::scanner_state(amount) {
        2 => "low",
        3 => "high",
        _ => "none",
    }
}

/// The acting player's level and chunk.
fn player_chunk(host: &mut dyn ServerHost, player: u128) -> Option<(LevelRef, [i32; 2])> {
    let level = player_level(&*host, player)?;
    let entity = host.player(player)?.entity();
    let pos = entity.block_position(&*host)?;
    Some((level, [pos[0] >> 4, pos[2] >> 4]))
}

/// `/cdg oil` - the acting player's chunk amount, its scanner state and any
/// stored override (upstream's saved-data query).
fn oil_readout(host: &mut dyn ServerHost, player: u128) -> Option<String> {
    let (level, chunk) = player_chunk(host, player)?;
    let seed = match level.seed(&*host) {
        Some(seed) => seed.to_string(),
        None => "none".to_owned(),
    };
    let stored = stored_oil(host, chunk);
    let amount = oil_chunk_amount(host, level, chunk);
    let override_text = match stored {
        Some(value) => value.to_string(),
        None => "none".to_owned(),
    };
    Some(format!(
        "cdg_oil chunk={},{} amount={amount} state={} override={override_text} seed={seed}",
        chunk[0],
        chunk[1],
        oil_state_name(amount),
    ))
}

/// `/cdg oil set <amount>` - write the acting player's chunk override, or
/// remove it with a negative amount: the harness write for upstream's
/// `OilChunksSavedData.setChunkAmount` / `removeChunk`.
fn oil_set(host: &mut dyn ServerHost, player: u128, amount: i32) -> Option<String> {
    let (_, chunk) = player_chunk(host, player)?;
    let outcome = {
        let store = host.attachments();
        if amount < 0 {
            OIL_CHUNKS
                .remove(store, Holder::Chunk(chunk))
                .map(|_| "removed".to_owned())
        } else {
            OIL_CHUNKS
                .set(store, Holder::Chunk(chunk), amount)
                .map(|()| amount.to_string())
        }
    };
    let now = match outcome {
        Ok(value) => value,
        Err(error) => return Some(format!("cdg_oil_set refused: {error:?}")),
    };
    Some(format!(
        "cdg_oil_set chunk={},{} override={now}",
        chunk[0], chunk[1]
    ))
}

/// A bucket on a canister: a fuel bucket fills it whole, an empty bucket
/// drains one whole bucket out. The whole-transfer rule refuses (Cancel, no
/// change) instead of moving part of a bucket.
fn canister_interact(
    host: &mut dyn ServerHost,
    level: LevelRef,
    click: &mod_api::BlockClick<'_>,
    stack: &mod_api::ItemStack,
) -> Flow {
    let held = stack.item().id(&*host);
    let Some(entity) = host.block_entity(level, click.pos) else {
        return Flow::Continue;
    };
    let Some(saved) = entity.data(&*host) else {
        return Flow::Continue;
    };
    let mut state = read_canister(&saved);
    if let Some(fluid) = FluidKind::from_bucket_id(&held) {
        if state.acceptable(fluid, runtime::BUCKET_MB) != runtime::BUCKET_MB {
            return Flow::Cancel;
        }
        state.fill(fluid, runtime::BUCKET_MB);
        if entity.merge_data(host, canister_patch(&state)).is_err() {
            return Flow::Continue;
        }
        consume_one_bucket(host, click.player);
        return Flow::Cancel;
    }
    if held == VANILLA_BUCKET {
        let Some(fluid) = state.drain_bucket() else {
            return Flow::Cancel;
        };
        let Some(filled) = item_key(fluid.bucket_id()) else {
            return Flow::Continue;
        };
        if entity.merge_data(host, canister_patch(&state)).is_err() {
            return Flow::Continue;
        }
        swap_empty_bucket(host, click.player, filled);
        return Flow::Cancel;
    }
    Flow::Continue
}

/// A bucket on the oil barrel fills or drains it (the same whole-transfer rule
/// as the canister); a dye item sets the `color` state, consuming one dye
/// outside creative. Upstream also re-dyes a whole multiblock when the clicked
/// block already has that colour - not ported, this barrel is one block.
fn barrel_interact(
    host: &mut dyn ServerHost,
    level: LevelRef,
    click: &mod_api::BlockClick<'_>,
    stack: &mod_api::ItemStack,
) -> Flow {
    let held = stack.item().id(&*host);
    let Some(entity) = host.block_entity(level, click.pos) else {
        return Flow::Continue;
    };
    let Some(saved) = entity.data(&*host) else {
        return Flow::Continue;
    };
    let mut state = read_barrel(&saved);
    if let Some(fluid) = FluidKind::from_bucket_id(&held) {
        if state.acceptable(fluid, runtime::BUCKET_MB) != runtime::BUCKET_MB {
            return Flow::Cancel;
        }
        state.fill(fluid, runtime::BUCKET_MB);
        if entity.merge_data(host, barrel_patch(&state)).is_err() {
            return Flow::Continue;
        }
        consume_one_bucket(host, click.player);
        return Flow::Cancel;
    }
    if held == VANILLA_BUCKET {
        let Some(fluid) = state.drain_bucket() else {
            return Flow::Cancel;
        };
        let Some(filled) = item_key(fluid.bucket_id()) else {
            return Flow::Continue;
        };
        if entity.merge_data(host, barrel_patch(&state)).is_err() {
            return Flow::Continue;
        }
        swap_empty_bucket(host, click.player, filled);
        return Flow::Cancel;
    }
    if let Some(colour) = runtime::colour_for_dye(&held) {
        if level.block_property(&*host, click.pos, "color").as_deref() == Some(colour) {
            return Flow::Continue;
        }
        if host.set_block_property(click.pos, "color", colour) {
            let creative = host
                .player(click.player)
                .and_then(|player| player.has_infinite_materials(&*host))
                .unwrap_or(false);
            if !creative {
                consume_one_selected(host, click.player, &held);
            }
            return Flow::Cancel;
        }
    }
    Flow::Continue
}

/// Consume one of `item_id` from the player's selected slot (a dye click); a
/// stack of one clears the slot.
/// Whether the player's main-hand (selected) stack is empty. The empty-hand
/// block route also runs after a click with an item falls through, so a
/// control toggle must check the real hand, not the route.
fn main_hand_empty(host: &dyn ServerHost, player_id: u128) -> bool {
    let Some(player) = host.player(player_id) else {
        return false;
    };
    let Some(selected) = player
        .selected_slot(host)
        .and_then(|slot| u32::try_from(slot).ok())
    else {
        return false;
    };
    let Some(slots) = player.inventory_slots(host) else {
        return false;
    };
    // The list holds the stacks that are there; a slot it does not name is empty.
    match slots.iter().find(|(slot, _)| *slot == selected) {
        Some((_, held)) => held.count() == 0,
        None => true,
    }
}

fn consume_one_selected(host: &mut dyn ServerHost, player: u128, item_id: &str) {
    let Some(player_ref) = host.player(player) else {
        return;
    };
    let Some(selected) = player_ref
        .selected_slot(&*host)
        .and_then(|slot| u32::try_from(slot).ok())
    else {
        return;
    };
    let Some(slots) = player_ref.inventory_slots(&*host) else {
        return;
    };
    for (slot, held) in &slots {
        if *slot != selected || held.item().id(&*host) != item_id {
            continue;
        }
        let _ = player_ref.set_inventory_slot(host, *slot, held.clone().shrink(1));
        return;
    }
}

/// Replace one empty bucket in the player's selected slot with `filled` (a
/// larger stack shrinks and the filled bucket parks in the first free slot,
/// the mirror of [`consume_one_bucket`]).
fn swap_empty_bucket(host: &mut dyn ServerHost, player: u128, filled: ItemKey) {
    let (Some(player_ref), Some(empty)) = (host.player(player), item_key(VANILLA_BUCKET)) else {
        return;
    };
    let filled_stack = mod_api::ItemStack::of(filled);
    let selected = player_ref
        .selected_slot(&*host)
        .and_then(|slot| u32::try_from(slot).ok());
    let slots = player_ref.inventory_slots(&*host).unwrap_or_default();
    let occupied: std::collections::HashSet<u32> = slots.iter().map(|(slot, _)| *slot).collect();
    for (slot, held) in &slots {
        if Some(*slot) != selected || held.item() != empty {
            continue;
        }
        match held.clone().shrink(1) {
            Some(smaller) => {
                let _ = player_ref.set_inventory_slot(host, *slot, Some(smaller));
                for free_at in 0..41_u32 {
                    if !occupied.contains(&free_at) {
                        let _ = player_ref.set_inventory_slot(
                            host,
                            free_at,
                            Some(filled_stack.clone()),
                        );
                        break;
                    }
                }
            }
            None => {
                let _ = player_ref.set_inventory_slot(host, *slot, Some(filled_stack.clone()));
            }
        }
        return;
    }
}

/// Consume one bucket from the player's selected slot; an empty bucket replaces
/// it (or parks in the first empty slot when a stack remains), so the click
/// never creates or destroys items silently.
fn consume_one_bucket(host: &mut dyn ServerHost, player: u128) {
    let (Some(player_ref), Some(empty)) = (host.player(player), item_key(VANILLA_BUCKET)) else {
        return;
    };
    let empty_stack = mod_api::ItemStack::of(empty);
    let selected = player_ref
        .selected_slot(&*host)
        .and_then(|slot| u32::try_from(slot).ok());
    let slots = player_ref.inventory_slots(&*host).unwrap_or_default();
    let occupied: std::collections::HashSet<u32> = slots.iter().map(|(slot, _)| *slot).collect();
    for (slot, held) in &slots {
        if Some(*slot) != selected {
            continue;
        }
        match held.clone().shrink(1) {
            Some(smaller) => {
                let _ = player_ref.set_inventory_slot(host, *slot, Some(smaller));
                for free_at in 0..41_u32 {
                    if !occupied.contains(&free_at) {
                        let _ =
                            player_ref.set_inventory_slot(host, free_at, Some(empty_stack.clone()));
                        break;
                    }
                }
            }
            None => {
                let _ = player_ref.set_inventory_slot(host, *slot, Some(empty_stack.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turret's saved patch must read back as the state it came from: the
    /// tick rewrites the whole patch every tick, so a field the reader cannot
    /// decode is a field the tick silently erases.
    #[test]
    fn turret_patch_round_trips_through_read_turret() {
        let mut state = TurretState {
            lighter: true,
            speed: 64,
            redstone: 15,
            cycle: 7,
            horizontal: 90.0,
            vertical: -20.0,
            controller: Some(42),
            ..TurretState::default()
        };
        state.tank.set_tank(FuelKind::Diesel.fluid(), 512);
        assert_eq!(read_turret(&turret_patch(&state)), state);
    }
}
