# The insides of our tanks: the direction

Subject: the game's vehicle models and its damage model, game state only. 26 December 2026.

Rounds meet simple, honest shapes; the eye gets the detail. We start with shells that leave the rack as you fire.

## The rule

1. **Would a hit ever turn out differently without this part?** If not, it is decoration: drawn, never hit.
2. **If so, it gets a core:** a simple closed shape that rounds meet, with the finer detail drawn over it. What you see and what rounds meet may differ by at most 5 cm (a taste, my choice).
3. **What fills it is a separate fact, its material:** solid steel, or a block with air in it, like the engine today.

Thin skins, such as bins, stay decoration for now. Debris in our game stops at the first hard face, however thin, so a 3 mm sheet would shield the crew like armour.
Radiators and fuel tanks are components (owner, late on 26 December): each gets a hidden shape in the model now, and counts in the game once
thin walls have their rule (#510). What their loss does: #526.

**Sharpened by the owner the same evening, after looking inside the T-34:** two models on top of each other. "have the detailed, pretty
model [...] then, have a ballistic proxy, just like we have shadow proxies - that are the simpler shapes without the bells and whistles, that
outline the critical body of the component." So for what is inside:

- **Drawn:** the detailed model, as fine as we like and free of the closed-shell rules. Never met by a round.
- **Met by rounds:** a hidden closed shape along the component's real outline, within the same 5 cm, never drawn in play.
- **Armour stays one shape,** drawn and met alike: a player aims at what they see.
- **The X-ray and the inspection may draw the hidden shape on a hit,** so what is seen never argues with what counted.
- **One job, one pool:** main clutch, gearbox and both steering clutches are one transmission, since a hit through any of them stops the drive.

In the data (a proposal for #492): the volume keeps the component's name (`Engine`, `Gunner`), and its row names the node drawn in its place
(`look: "Engine_Look"`). A row without one is drawn itself, as armour is. The transmission is one node of several closed bodies, which the bake
already reads. The bake refuses a look farther than 5 cm outside its volume, or one that moves with another part.

## The parts

| Part | What rounds meet | Drawn over it | What its loss costs |
|---|---|---|---|
| Shell | Its own shape, one per round carried | Paint | That shell: inert, or it bursts, by chance |
| Crew member | A simple closed human shape, posed | Clothes, headgear | That crew station |
| Engine | A few blocks | Pipes, fans, covers | Drive; also powered turret traverse, until #273 is settled |
| Gearbox, final drives | A few blocks | Ribs, shafts | Drive |
| Breech | A few blocks | Levers, guards | Firing and loading |
| Turret drive, sights (later) | The motor and gearing; the sight | Shafts, mounts | Powered traverse; that view |
| Thick inner steel | Plates of true thickness | Nothing | Nothing; it shields |
| Radiators | One block each | Fins, pipes, fans | Cooling: the engine cannot give full power for long (proposal, #526) |
| Fuel tanks | One closed shape each, hollow (#510) | Straps, caps, pipes | A leak, and perhaps a fire (proposal, #526) |
| Bins, thin walls, turret floor | Nothing yet | All of it | Nothing |
| Basket struts, seats, radio, pipes | Nothing | All of it | Nothing |

## Avoiding the turret basket story

War Thunder let thin basket steel count as the turret's drive, and two tank families got it first. Players complained of total loss, slow repair and unequal treatment. So:

- **Only the machine that does a job can lose it**, never what carries or surrounds it.
- **A loss leaves a next move:** slower, by hand, another crew member, or repair.
- **Looks may arrive tank by tank. Results arrive on every tank the same day.** A tank without good sources gets a plain core, labelled a stand-in.

## First slice: shells, with #492

- Both tanks get one shape per round, each at its real place: 92 for the Tiger, 50 for the T-34-85, which held 55 (its 1949 manual says 56 to 60). Loading refuses more rounds than places.
- You fire, the racks thin out, and rounds and the X-ray meet only what is left.
- Each shell has its own HP pool (owner, 26 December).
- Insides are drawn only in the X-ray and the inspection, not behind the closed hull as today.

**Then:** crew figures on both tanks, after the Garage loop. You feel them before they land. After that, detail over the engine, gearbox and breech, Tiger first.

**Left out on purpose:** thin steel and its thickness figure, turret drive and sight losses, radio effects, shells told apart by kind, crew animation, engine internals.

## For you to decide

1. **Settled, 26 December: per shell.** The owner: "it should be per shell, IMO - the balancer can be a tune of a chance of a
   shell exploding and setting of a chain reaction, or just damage from it's own explosion, or inert". Proposed form: one chance,
   whether an emptied shell bursts or stays inert. The burst doses what stands near it by the game's own burst law, other shells
   included, and each of those takes its own chance. So a chain is a result, not a second number: a full rack chains, a
   half-empty one often does not. Today one emptied rack empties every crew pool in the tank (`src/damage.rs`,
   `process_cookoffs`); that shortcut goes.
2. **Settled, 26 December: model now, change the game later.** The owner gave the go for modelling the insides by the table
   above and liked the T-34-85's layout of 55 shells. It stays in the model files; #492 and #499 bring it into the game in the
   Garage loop's order. The rule for thin walls is #510.
3. **Once the turret drive is a part, should it replace the engine's hold on the turret (#273)?** Lean: yes.

## Not known

- **Server cost.** Every separate shell a round passes through throws its own debris. Measure on the hosted server before landing.
- **The chance of a burst,** and whether it differs by kind of round. A balance number, tuned in play.
- **Exact shell places.** We have counts per place, but have not viewed the drawings. 28 of the Tiger's 92 rounds seem to have no place in our model.
- **Crew balance.** A human shape may take about twice the debris dose of today's box (rough estimate).
- **Sheet thicknesses.** None found.
- **The thickness figure you remember** is only an open item in #106; I found no recorded decision.

## For the builder

READ unless marked.

- Named volumes only are hit: `src/bake.rs:413`. Closed shells, several per node: `src/bake.rs:764`.
- Detail wearing a registry material under a declared part draws as that part, yet is never hit: `src/damage_cam/pen_cam/view.rs:49`. The bake should refuse that, and detail beyond 5 cm. In other materials it draws as glass: `look.rs:1290`, same folder.
- Shell numbering follows triangle order (`src/bake.rs:826`). Order by height, with a stated tie-break. Rounds left must reach the walk, the X-ray and the shot record.
- Cook-off: `src/damage.rs:801`. Counts: `stowage` in both `.tank.ron` files.
- Insides drawn: `src/tank/view.rs:63`. Crew size uses the bounding box and needs the true silhouette: `src/damage_cam/shapes.rs:55`.
- Generated shapes, tried once on the V-2-34 from photos (0.90 USD, two generators, MEASURED): the one given the written size as a
  box came within 2 % of width and height, with six exhaust branches but two auxiliaries missing and one doubled; 500,000 triangles in one body. Owner,
  26 December: never in the game itself; a tool to keep in mind for organic castings and shapes hard to define in code, while scripts suit hard surfaces
  and mechanical parts.
- Debris: `.agents/docs/design/armor-penetration-and-damage.md:424`, `:533`; shells, `:1614`.
- Our Tiger's engine is the HL 230: `assets/tiger_1/tiger_1.tank.ron:70`.

Sources: [basket reply](https://forum.warthunder.com/t/responding-to-dev-server-feedback-regarding-turret-baskets/218296), [complaints](https://forum.warthunder.com/t/leopard-2-all-variants-abrams-all-variants-turret-baskets/301943), [Tiger bins](https://tiger1.info/EN/Ammo-bins.html), [T-34-85 load](https://studfile.net/preview/9475967/page:3/), [1949 manual](https://archive.org/details/nikita_201905), [MakeHuman licence, CC0 figures](https://github.com/makehumancommunity/makehuman/blob/master/LICENSE.md).
