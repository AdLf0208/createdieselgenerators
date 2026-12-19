# Create Diesel Generators for Horizon

A clean-room port of Create Diesel Generators 1.21.1-1.3.16 (MIT): the
three diesel engine tiers as standalone fuel-burning generators, plus the
burner, the canister and the oil barrel, and the crude-oil fluid with its
bucket.

- **Diesel Engine** (`diesel_engine`): 1,000 mB tank.
- **Modular Diesel Engine** (`large_diesel_engine`): 1,000 mB tank.
- **Huge Diesel Engine** (`huge_diesel_engine`): 100 mB tank (upstream's own
  source literal - a whole bucket does not fit).
- **Burner** (`burner`): 100 mB tank; its heat is
  `(max(valve, redstone * 4) + 1) x the fuel's upstream burner multiplier`
  (diesel 0.6, biodiesel 0.5, gasoline 1.1, ethanol 0.9, plant oil 0.5), with
  the upstream `blaze` levels (smouldering 1.0, fading 1.2, kindled 1.4,
  seething 1.8), a `lit` state, comparator output and campfire damage to
  living entities inside it while lit. The kinetic valve is parent-blocked
  here, so redstone and the `/cdg burner` harness writes drive it.
- **Canister** (`canister`): upstream's portable 4,000 mB fluid tank block,
  facing any of six directions, filled and drained with buckets. Its item
  form keeps its contents when picked up: a broken canister carries its tank
  as vanilla `minecraft:block_entity_data` and restores it on placement.
- **Oil Barrel** (`oil_barrel`): upstream's fluid storage block - an
  8,000 mB tank (Create's default 8 buckets per block) with `axis` and dyed
  `color` states (16 dye colours + `none`), filled and drained with buckets.
  A dye click sets the colour; the item keeps the contents across break ->
  place. The multiblock scaling is not expressible at this pin (the fluid
  capability's tank size is fixed at registration) and the connected colour
  textures are client rendering, not ported.

Five fuels are carried, each with its own bucket: Diesel, Biodiesel,
Gasoline, Ethanol and Plant Oil. The engines keep upstream's exact
speed/strength row per fuel and tier in the `/cdg` readout, e.g. diesel
96 RPM / 6,144 strength on the normal engine, plant oil 74 / 2,048. All
burn at the upstream 0.05 mB/tick into a 100,000 FE buffer, at
`floor(10 * strength / 6144)` FE per tick (the disclosed FE-conversion
deviation: upstream engines output Create rotation, which is
parent-blocked here).

Crude oil is carried too, with its own bucket, but it is **not** a fuel (the
jar has no `fuel_type` row for it): the canister and the oil barrel store it
and drain it back into a crude-oil bucket, and the engines and the burner
never take it. The flowing crude-oil block, the distillation chain and the
pumpjack are not ported (the distillation machine and the kinetic network do
not exist here).

The **Lighter** (`lighter`) is upstream's fuel-carrying ignition tool: a
200 mB item tank (the `TOOL_CAPACITY` default) stored in
`minecraft:custom_data`. Right-click opens or closes it; opening ignites when
the tank holds a burnable fuel (one mB is spent). An ignited lighter lights
campfires and candles (or any block in the `lighter_lightable` tag) and places
fire on the clicked face, one mB per action. Crude oil never ignites. The
Capacity enchantment, the lighter skins and the open/ignited item models are
not ported (the pin has one fixed item tank, and the skins are client
rendering); its crafting recipe needs Create items.

The **Chemical Sprayer** (`chemical_sprayer`) and the **Chemical Sprayer With
Lighter** (`chemical_sprayer_lighter`) are upstream's fluid-spraying tools:
the same 200 mB item tank. A right-click sprays one mB along the player's view
and hits the first entity or block face in reach. The plain sprayer deals a
plain 0.5 hit; the lighter variant ignites a sprayed fuel (100 fire ticks and
2 in-fire damage) and places fire on the hit block face. Crude oil never
ignites, and creative mode never spends the tank (upstream writes the fluid
back only outside creative). Upstream fires a projectile entity; this port
resolves the same hit test instantly (the pin's `ProjectileUtil` equivalent),
recorded as a deviation. The Capacity enchantment, the projectile's particles
and the held pose are not ported.

The **Cement** family is upstream's 16 coloured world fluids
(`createdieselgenerators:<colour>_cement`) with their buckets: a cement
bucket places the fluid block in the world, an empty bucket takes it back,
and a cement source hardens into the matching `minecraft:<colour>_concrete`
(on a 1/30 roll, upstream's own chance; the port rolls it from a scheduled
block tick because the pin never random-ticks a mod fluid). The encased
concrete fluid pipes and the Create mixing recipes need the Create surface
and are not ported.

The **decorative set** is upstream's template-backed blocks:

- **Asphalt Block / Slab / Stairs** (`asphalt_block`, `asphalt_slab`,
  `asphalt_stairs`): stone-template blocks; walking on them is 25 % faster
  (upstream's `speedFactor(1.25)`), answered through the pin's
  `block_speed_factor` hook because the block file has no such field.
- **Chip Wood Block / Beam / Slab / Stairs** (`chip_wood_block`,
  `chip_wood_beam`, `chip_wood_slab`, `chip_wood_stairs`): the pillar blocks
  carry `axis`, the slab `type`, the stairs `facing`/`half`/`shape`.
- **Sheet Metal Panel** (`sheet_metal_panel`): `facing` (six), `roll` and
  `waterlogged` states. `roll` follows upstream's placement rule (a vertical
  look while the horizontal direction is on the x axis). `waterlogged` is
  declared for state parity but never set: the pin has no waterlogging
  behaviour.
- **Andesite Girder** (`andesite_girder`): `x`/`z`/`top`/`bottom` states. The
  connection logic belongs to Create's `GirderBlock`, so the states bind but
  nothing derives them from neighbours yet.

The jar's **asphalt recipe** (4 sand + 4 gravel + a crude-oil bucket -> 8
asphalt blocks) is carried and crafted in game; the other decorative recipes
need Create wood chips or Create items and stay unported.

Fill an engine's tank with a fuel bucket and it burns that fuel.
`/cdg engine <x> <y> <z>` reads the exact state back;
`/cdg set <x> <y> <z> fe|fuel <n>` and `/cdg fill <x> <y> <z> <fuel> <mb>`
are the harness writes. `/cdg burner <x> <y> <z>` reads the burner,
`/cdg burner set <x> <y> <z> valve|fuel <n>` and
`/cdg burner fill <x> <y> <z> <fuel> <mb>` write it. `/cdg canister <x> <y>
<z>` reads the canister and `/cdg canister fill <x> <y> <z> <fluid> <mb>`
writes its tank. `/cdg barrel <x> <y> <z>` reads the oil barrel and
`/cdg barrel fill <x> <y> <z> <fluid> <mb>` writes it (`<fluid>` is any of
the six, e.g. `crude_oil`). `/cdg cement <x> <y> <z>` reads a cement fluid
block. `/cdg lighter` reads the held lighter and
`/cdg lighter fill <fluid> <mb>` writes its tank. `/cdg sprayer` reads the
held sprayer (either variant) and `/cdg sprayer fill <fluid> <mb>` writes its
tank.

Scope and deviations are recorded in `notes.md`.

Build: `cargo horizon-mod build` (fetches the pinned SDK into `.horizon/sdk/`).
Assets are regenerated by `tools/gen_assets.py`; no upstream bytes ship.
