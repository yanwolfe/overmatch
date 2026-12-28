# Hot gas in the fighting compartment

The game's damage model, game state only. The second law `shell-pools-2026-12-28.md` names as missing: what the powder of a burning shell does to the crew, the hatches and the turret. On paper, not built. It answers #394 and is built with #499.

**After an independent reading** (`inside-build-order-2026-12-28.md`, which holds where they differ): 5 HP a burst to every crew pool gives the same result as this law on 91 to 99.8 % of hits, so that is what is built, and the lids open by a sum of the powder burnt. The rest stays here as the working behind it. The turret after minutes waits until wrecks outlast their player's return. The rows of 60 hits carry no decision.

**In short.** Two numbers a tank, its gas and that gas's heat. The heat reduces every crew pool at once, about a fifth of a pool a shell. The pressure throws the hatches open and is then spent: burning powder hardly ever moves a turret, because the ring holds more than the lids. What throws a turret is the filler of explosive shells that have lain in the fire for some minutes. Whether a hatch stood open beforehand changes nothing a player would feel.

**Labels** as in the first paper. SIMULATED: this law in a script (`tmp/art/reloading/chain/`, not in the repository), fed with that paper's chains.

## 1. The law

A tank's crew compartment is one volume of gas with a mass `m` and an internal energy `U`. Temperature is `U / (m · cv)`, pressure `(γ − 1) · U / V`. Each step:

1. **Powder in.** An opened case gives gas and 3.8 MJ/kg until its powder is gone. Powder burns faster under pressure: rate = its powder ÷ burn time × (pressure ÷ outside)^0.8.
2. **Gas out** through what is open, by the flow of a gas through a hole, choked above 1.8 times the outside pressure. Air comes back in when the pressure falls below it.
3. **Heat into the walls,** by contact and by glow.
4. **Heat into the crew:** the same flux on every station, summed. That is the dose.
5. **Lids.** A lid opens when pressure × its area passes its hold, and stays open.
6. **The turret.** The pressure pushes on the opening of the ring. Past the turret's weight and the ring's hold, the ring breaks and the turret is a body of its own. It is pushed on until the gap under it is as large as the ring (half a radius up), and the hull is pushed down by the same force. Today's detachment stays; its speeds go.
7. **An explosive shell in the fire,** in a tank whose crew no longer fights it. Its case and powder are gone, the shell itself lies on. After some minutes its filler may go off, at once and whole (the chance is in `fire-2026-12-28.md`, § 4), and takes the explosive shells beside it along. That is the same source as an explosive round bursting inside, times their number.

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
| Lids | Each lid's area from its shape; hold 1.5 bar | Hold `Unknown`, 0.5 to 3 bar tried. Tiger: three latches on the commander's lid, four bolts on the loader's, three on the two in the hull (READ, British School of Tank Technology report). T-34-85: one spring latch on each turret lid, caught by about 12 mm; two dogs on the driver's (READ and measured, 1949 manual pp. 32 to 34, 55 to 58). Nobody gives their strength |
| The ring's hold, Tiger | 1.7 MN, parts at 6.3 bar | `Derived`: 24 bolts (READ, tiger1.info), M16 to M18 and their steel ASSUMED: 1.1 to 2.8 MN. No clamps, the ball race itself holds |
| The ring's hold, T-34-85 | 0.24 MN, parts at 1.5 bar | `Derived`: 11 clamps whose lips reach under the lower race (READ, 1949 manual p. 64), 8.5 mm thick with 10 mm of catch (MEASURED on its figure 42), 60 mm wide (ASSUMED), bent open: 0.15 to 0.5 MN |
| Minutes in the fire | 4, drawn between 2 and 6 | `StandIn`: 11 mm of steel to 270 °C in a fuel fire takes 2 to 4 (DERIVED); a bomb of about that wall went after 4 and 5 (READ in excerpts, IMEMTS 2019). Nothing found for an artillery shell |
| Which shells go along | Explosive ones less than 0.2 m away, middle to middle | `StandIn` for how one filler sets off the next |
| Burn time at outside pressure | 1 s | `StandIn`: a web of 1.5 mm burning from both sides at 0.6 mm/s, both ASSUMED |
| Pressure exponent | 0.8 | `StandIn`: gun powders 0.7 to 0.9 (READ in excerpts) |
| Heat to HP | 0.1 HP per kJ/m², so 300 kJ/m² empty a crew pool | `Unit`: balance lives here |
| Gas (γ 1.3), flow (0.65), glow (0.3), contact (30 W/m²K), leaks (0.06 m² for the Tiger, 0.10 for the T-34-85, whose fan covers are always open: READ, manual p. 53) | | ASSUMED; sources before building |

**The lids go before the ring** in both tanks, as long as a latch holds less than about 2 bar. SIMULATED for full racks, share of hits after which the turret leaves by powder alone:

| Lids hold | Tiger | T-34-85 |
|---|---|---|
| 0.5 bar | never | never |
| 1.5 bar | never | 1 in 60; in most others it lifts by 2 cm and drops back |
| 3 bar | never | six in ten, at 1.4 to 5.2 m/s |

So the T-34-85 stands near an edge: its clamps hold about as much as a latch may. A drawing of a clamp's width and of the latch would settle it.

## 2. What follows

**One shell, hatches open or shut** (SIMULATED, Tiger / T-34-85):

| | Peak pressure | Heat, kJ/m² | Each crew pool loses |
|---|---|---|---|
| A hatch open | 0.06 / 0.03 bar | 58 / 79 | 6 / 8 of 30 HP |
| All shut | 1.1 / 0.5 bar, the lids just hold | 48 / 68 | 5 / 7 HP |

**Plainly: one shell's fire leaves the crew fighting either way, and an open hatch does not help.** A hatch lets the extra gas out, not the heat: what stays inside is as hot, and cools at the walls over a few seconds. So open hatches are not a choice worth giving the player for this reason, and the owner's "hatches stay shut in battle" can stand. What a shut tank adds is seen from outside: at the second or third shell the lids fly open and flame stands in them.

**More shells.** Three cost about 14 to 16 HP, five empty every crew pool or nearly, over two or three seconds. All pools sink together. A burst takes one crew member at once; the player can tell the two apart.

**Whole chains** (SIMULATED, chance 0.3, 60 hits a row, so about 5 points either way):

| Load | Whole crew out of action by heat | Turret leaves by powder |
|---|---|---|
| Tiger full, half, quarter | 80, 30, 13 % | never |
| T-34-85 full, half, quarter | 53, 13, 0 % | 1 in 60, 1 in 60, never |

**Bursts and heat together** knock out more than either (SIMULATED on the page made for the owner, 300 hits a row on the whole side and front of the compartment, so its hits differ a little from the first paper's):

| Load | Tiger | T-34-85 | The first paper, bursts alone |
|---|---|---|---|
| Full | 67 % | 66 % | 73 / 59 % |
| Half | 48 % | 55 % | 33 / 47 % |
| Quarter | 30 % | 26 % | 3 / 18 % |

So a lighter load still helps, but the last quarter is no longer nearly safe: about one hit in four knocks the tank out.

**Minutes later, the explosive shells.** SIMULATED, with the shells where the drawings put them:

| Explosive shells together | Tiger | T-34-85 |
|---|---|---|
| 1 to 4 | stays | lifts by 2 to 30 cm, drops back |
| 6 | stays | leaves at 1.7 m/s |
| 12 | about 4 m/s | 4.2 m/s |
| The most that lie together: 16 and 18 | 5.5 m/s | 5.4 m/s, 1.5 m up (DERIVED) |

- **So the load decides,** by physics and not by balance. A T-34-85 with 36 explosive shells of 50 loses its turret in nearly every lasting fire here, a Tiger only when it carries a rack full of them, either tank never with solid shot alone. While the crew fights, explosive shells are no more dangerous than others: it happens to a tank long since knocked out.
- **It needs a lasting fire.** Powder burns for three seconds. Here every tank with a burst burns on (ASSUMED); `fire-2026-12-28.md` works out which do.
- **The push is turned** by acting beside the turret's middle of mass, so it comes down askew or beside the hull. At today's 14 m/s it rises ten metres.
- **Not counted:** the hull gives way too. With 18 shells its seams open and take part of the push.

### What photographs and reports show

Wikimedia Commons, the categories "Knocked out Tiger I" and "Destroyed T-34 tanks", looked through on 28 December 2026, different tanks counted once as far as one can tell them apart, pictures without a view of the turret left out.

| | Tanks | Turret off or lying askew |
|---|---|---|
| Tiger | 14 | 1 (Acate, Sicily, 1943: lifted and dropped askew) |
| T-34-85 | 12 | 2 (one of 1944 lifted and askew; Budapest 1956, off, the hull burst) |
| T-34, older or not told apart | 4 | 2 (1943, the hull burst open; Ihantala 1944, upside down beside the wreck) |

- **T-34: 4 of 16, Tiger: 1 of 14.** A small sample, chosen by photographers and archives, not by chance. It says that it happens to both, more to the T-34, and mostly not.
- **Three of the four T-34s have a burst hull as well.** That fits fillers, not powder. It also fits a nearly empty fuel tank hit by a round that bursts inside, which Soviet trials of 1944 found (`fire-2026-12-28.md`); a photograph cannot tell the two apart.
- **After a fire or at once:** no picture tells, and no report found gives minutes. The one witness found, the tank commander D. Loza (interview, iremember.ru, READ in excerpts), sets a T-34 whose shells blew up against his burning Sherman, whose powder burned while the explosive shells did not go.
- **Against the simulation:** "nearly every lasting fire" for the T-34-85 is more than one in four. Either most knocked-out tanks do not burn on, or fewer shells go together than 18. `fire-2026-12-28.md` finds that they do burn on, so the open number is how often a filler in a fire goes off whole.

## 3. Who else uses it

**One law, three sources, two owners of the volume.**

| User | Source | Volume and openings |
|---|---|---|
| Stowed shells (#499) | Powder, over about a second | The tank's |
| An explosive round bursting inside | Its filler's energy, at once: 3.8 MJ is 1.0 bar in the Tiger, 1.6 in the T-34-85. The turret stays, heat about 1 HP; its debris has long emptied the pools. The 88 mm armour-piercing round's filler: 0.13 bar, nothing | The tank's |
| Gas in a room (law D of `shells-on-walls-2026-12-28.md`) | The same filler | The house's, found by the burst's rays, since houses break |
| Fire (#526) | Fuel, slowly | The tank's |

One function takes a volume, an area, a source and a step, and gives the new state; both owners call it. Checked on law D's own room: the same 8.9 kPa, and 310 N·s per m² with 2 m² of openings. That paper has 58 with windows and 260 shut but does not write its areas, so the two are not yet compared.

Fire needs one more thing: air. It burns only as fast as air comes in, which is what an extinguisher or a shut hatch changes. That term comes with #526, not now.

**Not in this law: the blast itself.** A filler's first shock is over before the gas is even; it is the blast sphere, not built.

## 4. The volume

The compartments of #558, the same closed shapes, no second set. The tank's compile step joins the crew's shapes (they overlap: the Tiger's seven add up to 21.4 m³, joined they are 13.2), takes off the damage volumes standing in them, and stores volume, wall area and the ring's opening in the `Kind`. The game reads three numbers and never the shapes. Lids are named in the sheet beside them, by their nodes. An open vehicle's compartment has its rim as an opening: it never builds pressure, and the law needs no exception.

## 5. Believable and absurd

| Case | Believable | Absurd |
|---|---|---|
| One shell | Each crew member loses a little; flame at a hatch | The turret moves; the crew is out |
| Five shells | Crew out within three seconds | Nobody harmed |
| A full rack | The crew out, flame metres high, the turret in its place | The turret off at the first bang; ten metres up |
| The same tank minutes later | Now and then the turret off or askew, less than two metres up, more often with many explosive shells | Always; never; with solid shot alone |
| An open-topped vehicle | Heat, no pressure | Its superstructure thrown |

## 6. Cost and wire

- **Server.** Two numbers a tank, eight steps a tick (with the lids open the gas empties in 30 to 40 ms, DERIVED; a tick is 31), only while hot. Some hundred operations a step: 30 tanks burning at once well under 0.1 ms (ESTIMATED, not measured). Each tank computes alone.
- **Wire.** One message for each lid that opens, about 6 bytes. The turret's pose as today. Crew pools go to the owner as today, for some three seconds. Flames are drawn by each client from the bursts and lids it was told of; nothing follows from them.

## 7. What goes

- `launch_velocity` and `launch_spin` in `cookoff.ron`, `launch_turrets_on_cookoff`'s trigger and its same increment for every tank; #394 closes.
- From the first paper: the 100 MJ trigger, and the last use of the shortcut that empties every crew pool. Its third question answers itself: explosive shells are no more dangerous to the crew, but they are what throws the turret.
- That paper's "11 t turret" was wrong: 8.8 and 5.9 t by the sheets, resting on the ring with 0.3 bar.

**Missing still:** a latch's strength, the size of the Tiger's bolts and the width of the T-34-85's clamps (drawings), which tanks burn on (#526), how many fillers go together, the powder's web and its rate near outside pressure, air for fire, the blast sphere.

**New for the owner,** to be seen on the page: how many shells it takes until the crew is out (about five), and whether a burning tank may lose its turret minutes later.
