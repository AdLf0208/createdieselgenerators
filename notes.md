# Create Diesel Generators — port notes (slice 1: normal diesel engine, standalone, 0.1.0)

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices

- **Class / tier (ledger):** `content` / `machines`. Slice 1 is the smallest
  faithful standalone subset inside that tier: one engine tier (normal), one
  fuel (diesel), a tank, a burn tick and an FE buffer with a parsed readout.
- **Approach (pin `docs/modpacks.md`):** agent port (behaviour, not carry-over):
  content block/item declarations on vanilla templates + a pure `runtime.rs`
  + thin glue in `src/lib.rs`. Class copy capped at the gated subset below.
- **Pin:** Horizon `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` + mixins
  `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, launcher 0.2.110, Minecraft 26.3.
- **Registry id:** `createdieselgenerators` (jar `modId`, confirmed in
  `META-INF/neoforge.mods.toml`). Both guesses re-verified 404 on
  `horizon-rust/horizon-mods` main 2026-12-16 (`createdieselgenerators` and
  the ledger's older `create_diesel_generators` spelling; gate log).
- **Licence:** MIT, whole work including assets — Modrinth project
  `ZM3tt6p1` licence `MIT`, jar `mods.toml` `license="MIT"`, upstream repo
  `LICENSE` is the plain MIT text with no asset split (read at gate; clone
  deleted after these notes). **Assets verdict: MIT, carried-or-regenerated
  both lawful; this port regenerates** every texture/model/lang procedurally
  (`tools/gen_assets.py --check` green); provenance proof in
  `ports/_shared/evidence/createdieselgenerators/provenance.log`: 5 generated
  PNGs, **0 identical to any of the jar's 265 texture entries** (jar-derived
  asset byte count = 0). MIT `LICENSE` ships in the port root and the package.
- **Gates (before any scaffold build):** ledger row `createdieselgenerators`
  added, then `licence-gate.py createdieselgenerators` exit 0 (MIT /
  dispatchable) and `dispatch-gate.py createdieselgenerators` exit 0 (not on
  main). Jar: `createdieselgenerators-1.21.1-1.3.16.jar` (Modrinth version
  `yzsE99E2`), 3,155,795 B, sha256
  `e04eba6ea9b959f0e8fdfe2aeceafd445ccd777a0a0e5aacd011123d49cdffcd`,
  sha1 `93e12d7febbe8b032b8609a5994db90a928cf556` (matches Modrinth), kept in
  `ports/_shared/licence-cache/`. Full gate log:
  `ports/_shared/evidence/createdieselgenerators/gate-first.log`.
- **Author repo:** `gh repo view AdLf0208/createdieselgenerators` → does not
  exist (and neither does the underscore spelling). Tier G skipped (no-repo);
  hosted leg `blocked(no author repo)`; `gh-slice.sh route` quoted
  `ROUTE_BACKEND=github` but no repo means no dispatch. Licensed local
  fallback used and stated honestly (released launcher 0.2.110 native-build
  in a scratch e2e root, template steps). No repo was created.

## Upstream analysis (clean-room, inventory + data files only)

Jar census (3,155,795 B): 66 blockstates, 204 block/item models, 204 block
textures + 48 item textures, 45 loot tables, 138 recipe files
(types: 34 `minecraft:crafting_shaped`, 22 `create:crushing`, 18
`create:mixing`, 16 `createdieselgenerators:wire_cutting`, 13
`createdieselgenerators:hammering`, 7 compression_molding, 6+6 fermenting,
5 `create:cutting`, 2 `create:mechanical_crafting`, 2 stonecutting, 2
casting, 2 distillation, 1 create:compacting, 1 create:deploying).
Generator tiers: `diesel_engine` (normal), `large_diesel_engine` (modular),
`huge_diesel_engine`. Fuels (`fuel_type/*.json`, all burn_rate 0.05 mB/tick):
diesel (normal 96 RPM / 6,144 strength), biodiesel (96 / 4,096), gasoline
(96 / 4,096), ethanol (96 / 2,048), plant_oil (74 / 2,048); modular and huge
rows scale strength (and huge speed). The normal engine's tank is 1,000 mB;
its tick accumulates `fuelDebt` and drains whole millibuckets. Upstream
source read for behaviour only: clone
`george8188625/Create-Diesel-Generators` @ `150ff6ea6b809e6c7ce7138df5c7be9fbf807c15`
(deleted after these notes; jar kept as evidence).

**Gate finding that shapes this slice:** upstream engines are Create kinetic
generators — they output rotational speed (RPM) and stress capacity, fed by
fluid through pipes, and expose only a fluid-handler capability. There is
**no FE output anywhere in the jar**. This slice implements the brief's
gate-decided standalone subset anyway, recorded as a deviation below.

## Parent gate (`ports/create_reborn`, read-only evidence)

`create_reborn` slice 1 ships exactly three blocks — `creative_motor`,
`shaft`, `cogwheel` — with a speed-class solver and no fluid, FE or diesel
surface (grep over its `src/`, `data/`, manifest for
`diesel|fluid|energy`: no hits; notes.md lines 5–7, 45–67).

| Part | Verdict |
|---|---|
| Engine recipe (`create:fluid_tank`, `create:shaft` via piston, brass block) | `blocked(parent-surface)` — no fluid tank / brass surface in the parent slice; recipe dropped, not faked |
| Create-type recipes (crushing/mixing/cutting/compacting/deploying/mechanical crafting, 53 of 138) | `blocked(parent-surface)` |
| CDG machine recipes (wire_cutting/hammering/fermenting/casting/distillation/compression_molding, 49) | not ported — their machines do not exist yet |
| Kinetic (RPM/strength) output into shafts | `blocked(parent-surface)` — the parent solver is its own crate; no cross-mod surface; recorded numbers (96 RPM / 6,144) in the readout |
| Fluid pipes / spout / canister filling | `blocked(parent-surface)` |
| Standalone engine block + tank + burn + FE buffer | **binds** — pin surfaces below; this slice |

## Pin surfaces bound (pin `7ec3f5b`, SDK `ports/_shared/sdk/7ec3f5b/`)

- BE declaration: `Registrar::block_entity_type("diesel_engine").blocks(&["diesel_engine"]).build()`
  + `block_entity_part` (powah/ironfurnaces pattern at this pin).
- FE buffer: `Registrar::block_energy` (`default_capabilities.rs:46`),
  `ModEnergyBuffer{capacity 100_000, max_insert 0, max_extract 1_000,
  extract all faces}`; `energy` int in the saved compound.
- Fuel tank: `Registrar::block_fluids` (`default_capabilities.rs:43`), one
  1,000 mB tank, `fluids` list of `{Fluid, Amount}` (the game's shape);
  bucket fill through `use_item_on_block` (whole-bucket rule, empty bucket
  returned to the hand).
- Tick: `BlockEntityPart::block_entity_tick` reads `event.entity.nbt`,
  applies the pure burn, writes the patch back, `Unchanged` when idle.
- Readback: `host.block_entity(level, pos).data(host)` (generated host
  `data`/`merge_data`, SDK lines 50/87) behind `/cdg engine|set` player
  commands (`ctl chat`, the `perform_command` path).

## Slice 1 subset (`src/runtime.rs` + glue in `src/lib.rs`)

- `createdieselgenerators:diesel_engine` — template `minecraft:furnace`,
  iron sounds, hardness 3.5, `requires_tool`, pickaxe/needs-ironing tags
  (`data/minecraft/tags/block/{mineable/pickaxe,needs_iron_tool}.json`),
  drop-self loot table (exact powah shape). BE: 1,000 mB tank + FE buffer.
- `createdieselgenerators:diesel_bucket` — template `minecraft:bucket`;
  using it on the engine fills the tank by exactly 1,000 mB when the whole
  bucket fits, consumes the bucket, returns an empty bucket.
- Burn (pure, TDD): diesel only; debt += 50 thousandths/tick, drain whole
  mB per 1,000, FE += 10/tick while fuel remains, clamped exactly at
  100,000 FE. Readout reports `rpm=96 strength=6144` while burning (the
  recorded upstream numbers; the kinetic output itself is parent-blocked).
- Commands: `/cdg engine <x> <y> <z>`, `/cdg set <x> <y> <z> fe|fuel <n>`
  (harness write, clamped), refusals by name.

### Deviations (recorded, not hidden)

1. **FE output is a slice-1 invention.** Upstream engines output Create
   rotation, never FE. The brief gate-decided a standalone FE-output subset;
   the conversion rate (`FE_PER_TICK = 10`, i.e. 200 FE per millibucket of
   diesel at the upstream 0.05 mB/tick burn) is port-defined, not a jar
   rate — no jar FE rate exists. Fix by replacing the subset with the
   kinetic binding when the parent surface lands.
2. Fill is by diesel bucket use only; pipe/spout/canister filling is
   `blocked(parent-surface)`. The tank accepts the declared fluid
   capability, but only diesel burns.
3. No engine recipe (parent-blocked above), no menus/screens (the `/cdg`
   readout is the slice-1 stand-in), no neighbour FE push beyond the
   declared extract faces, no redstone/analog controls, no upgrades, no
   `lit` sync (the furnace template's `lit` stays false; state is read back
   through `/cdg`).
4. The block-drop hook supplies the engine drop only when the loot table
   rolled none (guarded; measured table behaviour at this pin rolls the
   drop with the pickaxe tags in place — the hook is belt-and-braces and
   never double-drops).

## Coverage (jar family → status)

| Family (jar census) | Status |
|---|---|
| diesel_engine block (normal tier) | tested — e2e: bucket fill, exact burn identity (dFE=430 over 43 derived ticks), FE clamp at 100000, unfuelled A reads fe=0 exactly |
| diesel fuel (1 of 5 fuels; tank 1,000 mB, burn 0.05) | tested — identity over the waited window; other fuels not ported |
| diesel_bucket item | tested — give/use consumes it, empty bucket returned (count 1 parsed) |
| large_diesel_engine (modular) / huge_diesel_engine | not ported — slice-1 scope (next-slice candidates) |
| biodiesel/gasoline/ethanol/plant_oil/crude_oil fluids + buckets | not ported — diesel only |
| crafting_shaped recipes for the engine (needs `create:fluid_tank` etc.) | blocked(parent-surface) — dropped, not faked |
| other 137 recipes (Create types + CDG machine types) | blocked(parent-surface) / not ported — their machines do not exist |
| remaining 35 blocks / distillation / pumpjack / oil worldgen / fermenters / burner / canister / turret / lighter / molds | not ported — land family by family with in-game assertions |
| loot tables (45) | diesel_engine tested in e2e (break reply drops exactly 1, iron pickaxe); rest not ported |
| command/readout surface | tested — `/cdg engine` exact parsed reply, `/cdg set` clamp leg, refusal by name |

## Verification

(Filled from the recorded runs; see `ports/_shared/evidence/createdieselgenerators/`:
`gate-first.log`, `cdg-red.log`, `sdk-test.log`, `provenance.log`,
`e2e-default.log`, `e2e-selftest.log`, `e2e-control.log`, e2e-root logs under
`~/.cache/cdg-e2e-root/` at run time.)

- Unit (TDD): red first (4 failed / 2 passed, `cdg-red.log`), then green
  `6 passed; 0 failed` (`sdk-test.log`); clippy `-D warnings` clean; fmt clean.
- Package: `cargo horizon-mod build` ×2 byte-identical
  (sha256 `57953dc4f634aeb24c3265ccbbf34214eeeda77ecf31d8961f34ff2fafd290ea`,
  21,857 B), deployed at `ports/createdieselgenerators/createdieselgenerators.hmod`;
  `cargo horizon-mod check` green (native-mod 0.1.0 @ 7ec3f5b).
- E2E (local fallback, no author repo): released launcher 0.2.110
  `native-build` EXIT:0 (217 s first build), default leg
  `PASS … EXIT:0` (bucket fill → burn identity exact → clamp 100000 →
  unfuelled zero → loot drops exactly 1), SELFTEST leg `EXIT:1` naming
  observed `fe0=120 fe1=550`, control leg on the unmodded Nightly game
  `PASS (control) … EXIT:0` (ids unknown, `/cdg` silent).
- Screenshot (same default run, `--offscreen`): read-opened; the frame shows
  the chat `cdg_engine … fe=100000 fuel_mb=997 … rpm=96` readout and the
  pickaxe hotbar, but the engine block itself is not clearly in frame
  (dark End sky / dragon bar dominate). Verdict recorded in
  `e2e-default.log` with sha256; PNG deleted locally afterwards, never
  committed. No visual engine claim is made — parsed readouts are primary.
- `check-e2e-logs.py createdieselgenerators --strict`: 3 logs ok.
  `verify-sdk-package.py createdieselgenerators`: see slice report.

## Next slice

Next tier/fuel or the parent-bound surface, whichever the queue calls for:
(1) the modular (`large_diesel_engine`) or huge engine on the same
tank/burn/FE shape with its upstream speed/strength rows, or (2) the
faithful kinetic binding — engine RPM into `create_reborn`'s shaft solver
once a cross-mod or shared-surface route exists, replacing the slice-1 FE
conversion. In-game assertion for either: place the engine, fill with its
fuel bucket, and read back the exact parsed state (FE identity per tick for
(1); `rpm=96` on the adjacent shaft for (2)) with a no-fuel zero control.
