//! Create Diesel Generators — slice 1: the normal diesel engine, standalone.
//!
//! The one normal-tier engine block carries a block entity with a 1,000 mB
//! fluid tank and an FE buffer. A diesel bucket used on it fills the tank;
//! each server tick burns diesel at the upstream 0.05 mB/tick (the pure rules
//! in [`runtime`]) into the buffer. `/cdg engine x y z` reads the exact saved
//! state back; `/cdg set x y z fe|fuel n` is the harness write. Upstream's
//! Create rotation output is `blocked(parent-surface)` — see `notes.md` for
//! the gate verdicts and the slice-1 FE conversion deviation.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use mod_api::{
    self, BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent, Command, Compound, Flow,
    Hooks, HostSide, ItemKey, ModEnergyBuffer, ModFluidTanks, PlayerCommandEvent,
    RegisterCommandsEvent, Registrar, RegistrationContext, ServerHost, Tag, Text,
    UseItemOnBlockEvent,
};

pub mod runtime;

use runtime::EngineState;

const ENGINE: &str = "createdieselgenerators:diesel_engine";
const DIESEL_BUCKET: &str = "createdieselgenerators:diesel_bucket";
const DIESEL_FLUID: &str = "createdieselgenerators:diesel";
const VANILLA_BUCKET: &str = "minecraft:bucket";

const KEY_ENERGY: &str = "energy";
const KEY_FUEL_DEBT: &str = "fuel_debt";
const KEY_FLUIDS: &str = "fluids";

#[derive(Default)]
struct Mod;

/// Item keys remembered at registration (the empty bucket a fill returns).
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

fn bucket_key() -> Option<ItemKey> {
    item_keys()
        .lock()
        .expect("createdieselgenerators item table lock poisoned")
        .get(VANILLA_BUCKET)
        .copied()
}

/// The engine's saved state, read from its block-entity compound in the
/// game's own shapes: `energy` int, `fluids` list of `{Fluid, Amount}`,
/// plus this port's `fuel_debt` int (thousandths of a millibucket).
fn read_state(saved: &Compound) -> (EngineState, bool) {
    let fe = int_of(saved, KEY_ENERGY);
    let debt = int_of(saved, KEY_FUEL_DEBT);
    let (fluid, amount) = read_tank(saved);
    let diesel = fluid.as_deref() == Some(DIESEL_FLUID);
    (
        EngineState {
            fuel_mb: if diesel { amount } else { 0 },
            debt_milli_mb: debt,
            fe,
        },
        diesel,
    )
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

/// Write the whole slice-1 state back as one saved patch in the game's shapes.
fn state_patch(state: &EngineState) -> Compound {
    let mut patch = Compound::new();
    patch.insert(KEY_ENERGY.into(), Tag::Int(state.fe as i32));
    patch.insert(KEY_FUEL_DEBT.into(), Tag::Int(state.debt_milli_mb as i32));
    let mut entry = Compound::new();
    entry.insert(
        "Fluid".into(),
        Tag::String(
            if state.fuel_mb > 0 {
                DIESEL_FLUID
            } else {
                "minecraft:empty"
            }
            .into(),
        ),
    );
    entry.insert("Amount".into(), Tag::Int(state.fuel_mb as i32));
    patch.insert(KEY_FLUIDS.into(), Tag::List(vec![Tag::Compound(entry)]));
    patch
}

/// The engine Part: ticks on the server, burns, writes the saved compound.
struct EnginePart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for EnginePart {}

#[mod_api::horizon_part]
impl BlockEntityPart for EnginePart {
    fn block_entity_ticks(&self, _host: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, _host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let (mut state, diesel) = read_state(&event.entity.nbt);
        if !diesel && state.fuel_mb == 0 && state.fe == 0 {
            *event.reply = mod_api::BlockEntityTickReply::Unchanged;
            return;
        }
        let before = state;
        state.tick();
        if state == before {
            *event.reply = mod_api::BlockEntityTickReply::Unchanged;
            return;
        }
        event.entity.nbt = state_patch(&state);
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, context: &RegistrationContext) {
        let engine = r.block_key(ENGINE);
        // FE buffer: filled by the engine only, given out on every face.
        r.block_energy(
            &engine,
            ModEnergyBuffer {
                capacity: runtime::FE_CAPACITY as i32,
                max_insert: 0,
                max_extract: 1_000,
                insert_faces: [false; 6],
                extract_faces: [true; 6],
            },
        );
        // One 1,000 mB tank (upstream's normal-engine tank), every face in/out.
        let mut tanks = ModFluidTanks::default();
        tanks.tanks = vec![runtime::TANK_CAPACITY_MB as i32];
        tanks.faces = std::array::from_fn(|_| vec![0]);
        tanks.inputs = vec![0];
        tanks.outputs = vec![0];
        r.block_fluids(&engine, tanks);

        let kind = r
            .block_entity_type("diesel_engine")
            .blocks(&["diesel_engine"])
            .build();
        if let Err(error) = r.block_entity_part(&kind, EnginePart) {
            context.refuse(&error.to_string());
        }
        remember_item(VANILLA_BUCKET, r.item_key(VANILLA_BUCKET));
        remember_item(ENGINE, r.item_key(ENGINE));
    }

    /// A broken engine drops itself. The content loot table declares the
    /// same drop, but the furnace-template block entity rolls nothing for
    /// it in game (measured in the slice probe: survival break, empty
    /// drops), so the hook supplies the drop only when the table gave none.
    fn block_drops(
        &self,
        level: &dyn mod_api::LevelHost,
        event: &mut mod_api::BlockDropsEvent<'_>,
    ) -> Flow {
        if !event.drops.is_empty() {
            return Flow::Continue;
        }
        let Some(block) = level.state_block(event.state) else {
            return Flow::Continue;
        };
        if block != ENGINE {
            return Flow::Continue;
        }
        let Some(item) = item_keys()
            .lock()
            .expect("createdieselgenerators item table lock poisoned")
            .get(ENGINE)
            .copied()
        else {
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
    }

    /// A diesel bucket used on the engine fills its tank whole (upstream's
    /// fluid-handler rule): the bucket is consumed and an empty bucket takes
    /// its place in the hand (a larger stack leaves the empty bucket beside
    /// it in the same slot scan). A tank without a whole bucket of room
    /// refuses before anything moves.
    fn use_item_on_block(&self, host: HostSide<'_>, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let click = event.click;
        let Some(stack) = click.stack else {
            return Flow::Continue;
        };
        if stack.item().id(&*host) != DIESEL_BUCKET {
            return Flow::Continue;
        }
        let Some(level) = host.level(click.dimension.key().id()) else {
            return Flow::Continue;
        };
        let is_engine = level
            .block(&*host, click.pos)
            .map(|block| block.id(&*host) == ENGINE)
            .unwrap_or(false);
        if !is_engine {
            return Flow::Continue;
        }
        let Some(entity) = host.block_entity(level, click.pos) else {
            return Flow::Continue;
        };
        let Some(saved) = entity.data(&*host) else {
            return Flow::Continue;
        };
        let (mut state, diesel) = read_state(&saved);
        if !diesel {
            state.fuel_mb = 0;
        }
        if !state.bucket_fits() {
            return Flow::Cancel;
        }
        let accepted = state.fill(runtime::BUCKET_MB);
        if accepted != runtime::BUCKET_MB {
            return Flow::Cancel;
        }
        if entity.merge_data(host, state_patch(&state)).is_err() {
            return Flow::Continue;
        }
        // Consume one diesel bucket from the hand; an empty bucket replaces
        // it in the selected slot (or the first empty slot when a stack
        // remains), so the click never creates or destroys items silently.
        if let (Some(player_ref), Some(empty)) = (host.player(click.player), bucket_key()) {
            let empty_stack = mod_api::ItemStack::of(empty);
            let selected = player_ref
                .selected_slot(&*host)
                .and_then(|slot| u32::try_from(slot).ok());
            let slots = player_ref.inventory_slots(&*host).unwrap_or_default();
            let occupied: std::collections::HashSet<u32> =
                slots.iter().map(|(slot, _)| *slot).collect();
            for (slot, held) in &slots {
                if Some(*slot) != selected {
                    continue;
                }
                match held.clone().shrink(1) {
                    Some(smaller) => {
                        let _ = player_ref.set_inventory_slot(host, *slot, Some(smaller));
                        // Park the empty bucket in the first empty slot.
                        for free_at in 0..41_u32 {
                            if !occupied.contains(&free_at) {
                                let _ = player_ref.set_inventory_slot(
                                    host,
                                    free_at,
                                    Some(empty_stack.clone()),
                                );
                                break;
                            }
                        }
                    }
                    None => {
                        let _ =
                            player_ref.set_inventory_slot(host, *slot, Some(empty_stack.clone()));
                    }
                }
            }
        }
        Flow::Cancel
    }

    /// `/cdg engine x y z` — exact parsed readout; `/cdg set … fe|fuel n` —
    /// harness write. A position without our engine is refused by name.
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
            _ => Flow::Continue,
        }
    }
}

fn player_level(host: &dyn ServerHost, player_id: u128) -> Option<mod_api::LevelRef> {
    host.player(player_id)?.level(host)
}

fn is_engine(host: &dyn ServerHost, level: mod_api::LevelRef, pos: [i32; 3]) -> bool {
    level
        .block(host, pos)
        .map(|block| block.id(host) == ENGINE)
        .unwrap_or(false)
}

fn engine_readout(host: &dyn ServerHost, player_id: u128, pos: [i32; 3]) -> Option<String> {
    let level = player_level(host, player_id)?;
    if !is_engine(host, level, pos) {
        return None;
    }
    let saved = host.block_entity(level, pos)?.data(host)?;
    let (state, diesel) = read_state(&saved);
    let rpm = if diesel && state.fuel_mb > 0 {
        runtime::DIESEL_SPEED_RPM
    } else {
        0
    };
    Some(format!(
        "cdg_engine {ENGINE} at {} {} {} fe={} fuel_mb={} debt_milli_mb={} rpm={} strength={}",
        pos[0],
        pos[1],
        pos[2],
        state.fe,
        state.fuel_mb,
        state.debt_milli_mb,
        rpm,
        if rpm > 0 { runtime::DIESEL_STRENGTH } else { 0 }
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
    if !is_engine(&*host, level, pos) {
        return None;
    }
    let entity = host.block_entity(level, pos)?;
    let saved = entity.data(&*host)?;
    let (mut state, diesel) = read_state(&saved);
    if !diesel {
        state.fuel_mb = 0;
    }
    match what {
        "fe" => state.set_fe(amount),
        "fuel" => state.set_fuel(amount),
        _ => return None,
    }
    entity.merge_data(host, state_patch(&state)).ok()?;
    engine_readout(host, player_id, pos)
}
