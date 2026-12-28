# Hot gas in the fighting compartment

The game's damage model, game state only. The second law `shell-pools-2026-12-28.md` names as missing: what the powder of a burning shell does to the crew, the hatches and the turret. On paper, not built. It answers #394 and is built with #499.

**In short.** Two numbers a tank, its gas and that gas's heat. The heat reduces every crew pool at once, about a fifth of a pool a shell. The pressure throws the hatches open, and then it is spent: a turret leaves only when a full rack runs away with itself, at 2 to 4 m/s instead of 14. Whether a hatch stood open beforehand changes nothing a player would feel.

**Labels** as in the first paper. SIMULATED: this law in a script (`tmp/art/reloading/chain/`, not in the repository), fed with that paper's chains.

## 1. The law

A tank's crew compartment is one volume of gas with a mass `m` and an internal energy `U`. Temperature is `U / (m · cv)`, pressure `(γ − 1) · U / V`. Each step:

1. **Powder in.** An opened case gives gas and 3.8 MJ/kg until its powder is gone. Powder burns faster under pressure: rate = its powder ÷ burn time × (pressure ÷ outside)^0.8.
2. **Gas out** through what is open, by the flow of a gas through a hole, choked above 1.8 times the outside pressure. Air comes back in when the pressure falls below it.
3. **Heat into the walls,** by contact and by glow.
4. **Heat into the crew:** the same flux on every station, summed. That is the dose.
5. **Lids.** A lid opens when pressure × its area passes its hold, and stays open.
6. **The turret.** The pressure pushes on the opening of the ring. Past the turret's weight and the ring's hold, the ring breaks and the turret is a body of its own. It is pushed on until the gap under it is as large as the ring (half a radius up), and the hull is pushed down by the same force. Today's detachment stays; its speeds go.

A tank carries this state only while its gas is hot. There is no launch rule, no cook-off rule, and nothing per tank.

### What may stay out, and why

| Left out | Because |
|---|---|
| Pressure as a dose | Heat or debris has emptied the pools first in every case below. The one trial found, a propellant fire in a mock crew compartment (DSTO-RR-0392, READ in search excerpts), also ranks heat and debris over pressure, though in some set-ups pressure mattered too (dst.defence.gov.au) |
| Holes made by rounds | 0.006 m² each against 0.25 m² for a hatch (DERIVED). The game keeps no holes in armour |
| Where in the compartment it burns | One flux for all five. The nearest crew member is already the burst's share |
| Heat into other shells | A case needs some 5 to 20 s to get hot enough (DERIVED), the gas is hot for two or three. It belongs to fire (#526) |
| The flight of a lid, burning of the gas in fresh air | Under a tenth of a second; a second fact nobody can see |

### The numbers

| Number | Start | Job |
|---|---|---|
| Free volume | Tiger 11 m³, T-34-85 7 m³ | `Derived`: the compartments' joined volume, 13.2 and 7.9 m³ (MEASURED on both models), less what stands in them (ASSUMED) |
| Wall area | 55 and 40 m² | `Derived` the same way, today ASSUMED |
| Ring radius, turret mass | 0.95 m, 8,840 kg; 0.80 m, 5,915 kg | In the model and the sheets |
| Lids | Each lid's area from its shape; hold 0.5 bar | Hold `Unknown`: the strength of a latch |
| The ring's hold | 450 kN | `Unknown`. The T-34 has clamps that keep the turret from tipping off (11 of them, one source, READ: armor.photos, T-34-85); for the Tiger nothing was found |
| Burn time at outside pressure | 1 s | `StandIn`: a web of 1.5 mm burning from both sides at 0.6 mm/s, both ASSUMED |
| Pressure exponent | 0.8 | `StandIn`: gun powders 0.7 to 0.9 (READ in excerpts) |
| Heat to HP | 0.1 HP per kJ/m², so 300 kJ/m² empty a crew pool | `Unit`: balance lives here |
| Gas (γ 1.3), flow (0.65), glow (0.3), contact (30 W/m²K), leaks (0.04 m²) | | ASSUMED; sources before building |

**Which gives first decides everything,** the lids or the ring. SIMULATED on the Tiger, 1, 5 and 20 shells:

| Lids hold | Ring holds | Outcome |
|---|---|---|
| 0.1 bar | anything | Lids open, the turret never moves |
| 0.5 bar | 450 kN | Lids open, the turret stays |
| 0.5 bar | only its weight | One shell lifts the turret 9 cm: absurd |
| for ever | 450 kN | Five shells throw it at 3.6 m/s |

So both holds are facts of construction the game needs, and a turret that rests on its ring by weight alone (it lifts at 0.3 bar) is the wrong truth.

## 2. What follows

**One shell, hatches open or shut** (SIMULATED, Tiger / T-34-85):

| | Peak pressure | Heat, kJ/m² | Each crew pool loses |
|---|---|---|---|
| A hatch open | 0.07 / 0.04 bar | 58 / 81 | 6 / 8 of 30 HP |
| All shut, the lids give | 0.5 / 0.5 bar | 39 / 37 | 4 / 4 HP |
| All shut, lids that never give | 1.6 / 2.2 bar | 50 / 63 | 5 / 6 HP |

**Plainly: one shell's fire leaves the crew fighting either way, and an open hatch does not help.** A hatch lets the extra gas out, not the heat: what stays inside is as hot, and cools at the walls over a few seconds. So open hatches are not a choice worth giving the player for this reason, and the owner's "hatches stay shut in battle" can stand. What a shut tank adds is seen from outside: the lids fly open and flame stands in them.

**More shells.** Three cost about 16 to 18 HP, five empty every crew pool, over two or three seconds. All pools sink together. A burst takes one crew member at once; the player can tell the two apart.

**Whole chains** (SIMULATED, chance 0.3, 60 hits a row, so about 5 points either way):

| Load | Whole crew out of action by heat | Turret off | Its speed |
|---|---|---|---|
| Tiger full | 80 % | 18 % | 2.0 to 3.7 m/s |
| Tiger half | 30 % | never | |
| Tiger quarter | 20 % | never | |
| T-34-85 full | 55 % | never | |
| T-34-85 half | 18 % | never | |
| T-34-85 quarter | 1 % | never | |

- **The turret goes when the rack runs away with itself.** Pressure makes powder burn faster, which makes pressure. With 27 shells alight the lids no longer keep up. No number says how many shells that takes.
- **Heat makes the last quarter of the Tiger's load worse** than the first paper's 3 %: about one hit in five. That is still inside its believable range.
- **The two tanks differ** by volume (the T-34-85 is hotter and higher for the same shell), by ring and turret mass, and by how many shells burn at once. The T-34-85 keeps its turret only because it carries fewer and its ring is given the same hold; that hold is the number to find.
- **At 3 m/s a turret rises half a metre** (DERIVED) and comes down on the hull or beside it, turned by the push acting beside its middle of mass. At today's 14 m/s it rises ten metres.

## 3. Who else uses it

**One law, three sources, two owners of the volume.**

| User | Source | Volume and openings |
|---|---|---|
| Stowed shells (#499) | Powder, over about a second | The tank's |
| An explosive round bursting inside | Its filler's energy, at once: 3.8 MJ is 1.0 bar in the Tiger, 1.6 in the T-34-85. The lids go, the turret stays, heat about 1 HP; its debris has long emptied the pools. The 88 mm armour-piercing round's filler: 0.13 bar, nothing | The tank's |
| Gas in a room (law D of `shells-on-walls-2026-12-28.md`) | The same filler | The house's, found by the burst's rays, since houses break |
| Fire (#526) | Fuel, slowly | The tank's |

One function takes a volume, an area, a source and a step, and gives the new state; both owners call it. Checked on law D's own room: the same 8.9 kPa, and 310 N·s per m² with 2 m² of openings. That paper has 58 with windows and 260 shut but does not write its areas, so the two are not yet compared.

Fire needs one more thing: air. It burns only as fast as air comes in, which is what an extinguisher or a shut hatch changes. That term comes with #526, not now.

**Not in this law: the blast itself.** A filler's first shock is over before the gas is even; it is the blast sphere, not built. Five explosive shells going at once give 5 bar here for a fiftieth of a second and lift the turret by half a metre. If the owner wants turrets that fly, that is the honest way to it: explosive shells lying in a fire go off after a while.

## 4. The volume

The compartments of #558, the same closed shapes, no second set. The tank's compile step joins the crew's shapes (they overlap: the Tiger's seven add up to 21.4 m³, joined they are 13.2), takes off the damage volumes standing in them, and stores volume, wall area and the ring's opening in the `Kind`. The game reads three numbers and never the shapes. Lids are named in the sheet beside them, by their nodes. An open vehicle's compartment has its rim as an opening: it never builds pressure, and the law needs no exception.

## 5. Believable and absurd

| Case | Believable | Absurd |
|---|---|---|
| One shell | Lids open, flame, each crew member loses a little | The turret moves; the crew is out |
| Five shells | Crew out within three seconds | Nobody harmed |
| A full rack | The crew out, flame metres high; now and then the turret off, less than two metres up | Always the turret; ten metres; never |
| An open-topped vehicle | Heat, no pressure | Its superstructure thrown |

## 6. Cost and wire

- **Server.** Two numbers a tank, eight steps a tick (with the lids open the gas empties in 30 to 40 ms, DERIVED; a tick is 31), only while hot. Some hundred operations a step: 30 tanks burning at once well under 0.1 ms (ESTIMATED, not measured). Each tank computes alone.
- **Wire.** One message for each lid that opens, about 6 bytes. The turret's pose as today. Crew pools go to the owner as today, for some three seconds. Flames are drawn by each client from the bursts and lids it was told of; nothing follows from them.

## 7. What goes

- `launch_velocity` and `launch_spin` in `cookoff.ron`, `launch_turrets_on_cookoff`'s trigger and its same increment for every tank; #394 closes.
- From the first paper: the 100 MJ trigger, and the last use of the shortcut that empties every crew pool.
- That paper's "11 t turret" was wrong: 8.8 and 5.9 t, which lift at 0.3 bar.

**Missing still:** the ring's hold and a latch's strength (drawings), the powder's web and its rate near outside pressure, air for fire, the blast sphere.

**New for the owner,** to be seen on the page: how many shells it takes until the crew is out (about five), and whether a turret should hop off now and then, as the gas gives it, or fly.
