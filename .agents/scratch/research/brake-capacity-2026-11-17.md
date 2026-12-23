# Brake capacity of heavy tracked vehicles (2026-11-17)

Scope: the drivetrain's brakes. Nothing here concerns the damage model. Labels: **MEASURED** (a
source states, specifies or measured it; source and section given), **DERIVED** (my arithmetic,
inputs shown), **Unknown** (with what would settle it). W = 57,000 kg × 9.81 = 559.2 kN (the
tank sheet's mass). Grades: 60 % = 30.96°.

## Answer

- **Holding.** US Army practice since at least 1960 is that the service brake and the parking
  brake each hold the vehicle, facing up and down, on the steepest slope it is rated to climb.
  For combat vehicles that slope defaults to 60 % (31°) on dry concrete (AMCP 706-355 §3-2.1;
  TOP 2-2-610 §5.1.1; TOP 02-2-627A §4.2.2). The service brake must also **stop** the vehicle on
  that slope, not just hold it. That means dynamic capacity ≥ W·sin θ_max.
- **Stopping.** Requirements are 20 mph stops in 40–60 ft, which is 0.22–0.33 g average. Measured
  stops run 0.29–0.50 g. A 1976 Army design example sizes a tank brake for 0.6 g.
- **Grip.** US tracked-vehicle brake tests run pedal force up to track lock-up on dry paved
  roads. Brakes that can lock the tracks are expected there, but no source gives a ratio k of
  brake capacity to grip.
- **Tiger.** It has two Klaue-Argus self-energizing dry disc brakes, 550 mm outer diameter. They
  sit between the steering gear and the final drives (10.7:1). A mechanical foot pedal and a hand
  lever both work them, and they double as the emergency steering. The Tigerfibel parks the tank
  on this **hand brake**, not on the gearbox button: "Halten: … Handbremse, Kupplung treten,
  Richtungshebel auf 0" (p. 41). The button is a hydraulic brake on the gearbox main shaft. Its
  job is to cancel clutch drag in the neutral turn (British report, Nov 1943). No torque, lining
  area or lever ratio survives.
- **Tiger slope rating.** Spielberger's Tiger E data table gives climbing ability as 35° up and
  35° down (DERIVED W·sin 35° = 320.7 kN, 160 kN per side).
- **Static factor.** Brake sources give static/sliding lining ratios of 0.8–1.25, not 1.5. A
  1976 Army tank-brake example uses 1.2.
- **Consequence for the game.** The game has 192 kN dynamic and stops a slide only up to 20.1°.
  That is far short of the documented rule, which is to stop and hold on the rated slope (31° by
  default, 35° for the Tiger).

## 1. Required holding grade and stopping performance

**Holding (MEASURED, requirement texts):**
- AMCP 706-355 *The Automotive Assembly* (1965), §3-2.1, p. 3-13. Army test specifications
  require combat and tactical vehicles to climb "a 60-percent grade of smooth, dry concrete" in
  forward and reverse gears, and "to brake adequately on this same grade". The same section says
  the braking system must be "capable of stopping and holding the vehicle" both ways on the maximum
  design slope.
- AMCP 706-355 §8-28, p. 8-49. A parking brake must "retain a vehicle on grades equal to the
  maximum grades" the vehicle can traverse. Military parking brakes are "normally mechanically
  actuated".
- TOP 2-2-610 *Gradeability and Side-Slope Performance* (18 July 1980), §5.1, repeats the 60 %
  requirement. §5.1.1 says the braking system shall be "capable of stopping and holding the vehicle
  in both forward and reverse directions". The method is to stop near the bottom of the 60 % slope,
  apply the brakes and put the transmission in neutral. The parking brake is then checked with the
  engine off.
- ITOP 2-2-610(1) *Tracked-Vehicle Gradeability* (21 May 1987), §4.1.1a: "parking brakes (with the
  engine off) and the service brakes" must each hold the vehicle independently.
- TOP 2-2-610 (3 Dec 2009), §4.1.1, sets a 5-minute hold, engine off, transmission disengaged, on
  dry paved slopes, ascending and descending.
- TOP 02-2-627A *Tracked Vehicle Braking* (13 May 2021), §4.2.2, applies the same criterion to
  tracked vehicles.
- DARCOM-P 706-358 (1976), §13-7.2, pp. 13-9–13-10, summarising MTP 2-2-627 (1 July 1971, "Braking,
  Tracked Vehicles"):
  - "Holding ability of parking and service brakes on 60% slope" is one of the most critical
    safety factors.
  - Parking brakes are tested "progressively up to 67% slope" (33.8°) and must hold 15 min
    "without creep".
- Origin of the 60 % figure: Spitzer, TACOM 1975, calls it "undeterminable" and dates it to at
  least 1960.

**Vehicle specs and tests (MEASURED):**

| Vehicle | Holding | Stopping requirement | Measured stop | Source |
|---|---|---|---|---|
| M60A1 tank (MIL-T-45379C(MO)) | Combat-loaded, 60 %, up and down, service brake; and parking brake alone "with all other holding devices inoperative". Result: satisfactory | 20 mph within 60 ft of brake application, drift ≤ 4 ft → **0.223 g** (DERIVED) | 46 ft → **0.291 g** (DERIVED) | APG-MT-4142, Sept 1972, Table 2.2-1, paras 4.5.1.30–31 |
| XM806E1 recovery vehicle (M113A1 family, 24,500 lb) | Service brake "stopping and controlling", parking brake holding, at gross weight on 60 %. Held both ways | 20 mph within 40 ft (M113A1 spec) → **0.334 g** (DERIVED) | 10/20/30 mph: 7/27/77 ft → **0.48/0.50/0.39 g** (DERIVED) | APG-MT-3280, Aug 1969, §2.8, §2.16 |
| CATV tracked articulated (2022 spec) | 60 % paved, service brake, then parking brake ≥ 5 min engine off | 30 mph within 60 ft → **0.50 g** (DERIVED) | — | CATV-PS-R-3, -4, -26 |
| Tank design example, 66,000 lb | "secondary brake … hold the vehicle on an 80% slope" (38.7°) | Max deceleration **0.6 g** specified | — | DARCOM-P 706-358 §14-8, pp. 14-17–14-18 |

Other test-procedure numbers:
- TOP 02-2-627A §4.2.6 runs 25 repeated stops from 30 mph at 8–12 ft/s² (**0.25–0.37 g**, DERIVED)
  "without steering corrections or track lock-up".
- For comparison, wheeled vehicles over 50,000 lb must stop from 20 mph within 40 ft (MTP 2-2-608,
  1971, §6.2.2.3).

**German period requirements:**
- A Pz.Kpfw. VI chassis delivery spec (TL, 32 t chassis, reproduced in Spielberger p. ~198) asks
  for "Steigvermögen aufwärts 30°, abwärts 45°". It states no brake criterion.
- Tiger E data table (Spielberger pp. 190–192): "Steigfähigkeit aufwärts 35°, abwärts 35°". The
  Tiger B table gives the same.
- No German brake-holding or stopping requirement was found (Unknown).

## 2. Grip-limited or torque-limited?

**Tracked vehicles generally: the procedures expect lock-up on dry paved roads.**
- TOP 02-2-627A §4.2.3 measures stopping distance "up to the point of track lock-up", from about
  1.5 m/s² to "the maximum achievable value prior to track lock-up".
- §4.2.4 defines maximum pedal effort as ≥ 95 % of pedal travel "without track lock-up". Lock-up
  can therefore occur within the pedal range.
- MTP 2-2-627 (1971) via DARCOM-P 706-358 §13-7.2 item 17 runs effectiveness tests "up to the point
  where a track locking condition occurs".
- DARCOM-P 706-358 §14-8 sizes a tank's disc brakes for 0.6 g, which is roughly the grip of a track
  on a dry road.
- The 60 % hold already needs brake capacity ≥ 0.514 W at the sprocket (DERIVED, sin 30.96°). That
  is the same order as dry grip.
- What none of this gives is a ratio k (brake capacity ÷ grip limit). The evidence is procedural:
  lock-up is reachable. It is not a measured friction coefficient.

**Measured stops sit below dry grip:**
- Stops measured 0.29–0.50 g (DERIVED above), counted from the start of brake application, so they
  include the ramp-up of force.
- No source found gives track–pavement adhesion for steel tracks (Unknown).

**Tiger:**
- The brake is self-energizing: the friction drags a ring up roller wedges (Spielberger's figure:
  "Mitnahme durch Reibung (Servowirkung)", "Rollenkeil", "Auflaufflächen f. Bremskeil").
- AMCP 706-355 §8-27.3.2 says such ball-ramp brakes have very high gain. Past a limiting ramp angle
  "the brake will lock" on contact.
- The Argus brakes also steered the tank in emergencies (Spielberger p. ~51; alanhamby). With the
  hydraulics cut, the gearbox acts as a braked differential, which turns "about one track" (AMCP
  706-355 §12-23.1.2). Holding one track for a tight turn on firm ground takes per-side force
  ≈ (M_r/b − R)/2 = (478 kN·m / 1.49 m − 22 kN)/2 ≈ **150 kN** (DERIVED from the repo's own DERIVED
  scrub figure, so weak). That is above the sheet's 96 kN.
- Whether a Tiger could lock its tracks on dry ground: **Unknown**.

**Fibel stopping datum (Tigerfibel D 656/27 p. 34, checked on the scan):**
- "Bremsweg 12 m" from 33 km/h gives **3.50 m/s² = 0.357 g average** (DERIVED).
- This is a didactic page. It also compares the stop's kinetic energy with a PzGr 40 round's.
- It bounds the average, not the capacity. With instant application the peak is 0.357 g. With a
  0.5 s linear force ramp the peak is 0.44 g, and with a 1 s ramp 0.56 g (DERIVED).
- Energy per stop is 2.39 MJ. Peak brake power at 33 km/h is about **1.83 MW** (DERIVED).

## 3. The Tiger I's brakes

| Item | Fact | Label / source |
|---|---|---|
| Type | Klaue disc brakes built by Argus, self-energizing: "Bremswirkung selbständig verstärkte" | MEASURED, Spielberger pp. ~52–55 and table pp. 190–192 |
| Location | "zwischen Lenkgetriebe und Kettenantrieb"; foot brake acts on the 2 steering-gear output shafts | MEASURED, Spielberger table |
| Size | Outer diameter 550 mm ("Bremstrommeln") | MEASURED, Spielberger table; alanhamby "55cm" |
| Lining | "Emero Belag": Buna rubber with cast-in steel chips. Glued to the disc, not riveted; the disc is replaced whole | MEASURED, Spielberger text; Tigerfibel p. 34 |
| Cooling | Fins on the brake housing | MEASURED, Spielberger table |
| Actuation | "mech. Fußhebel und Handhebel". Hydraulic actuation was dropped for mechanical. Adjusted to 13 mm free play at the lever | MEASURED, Spielberger; Tigerfibel p. 34 |
| Controls | Brake pedal, hand brake lever, two emergency steering levers (one on each brake) | MEASURED, Spielberger driver's-station legend; Spielberger p. ~51 |
| Final drive | 10.7:1 (Spielberger table), 10.75 (Spielberger text), 10.55 (British report) | MEASURED, sources conflict |
| Torque, lining area, lever and servo ratios | not found | **Unknown** |
| Disc torque implied at the sprocket (r = 0.4155 m, 10.7:1) | Sheet's 96 kN → 3.73 kN·m; 60 % hold 143.8 kN → 5.59; 35° hold 160.4 kN → 6.23; grip μ 0.9 (251.6 kN) → 9.77 kN·m | DERIVED |

**What the manual tells the driver (Tigerfibel D 656/27, pp. 40–41, checked on the scan):**
- Halt: shift to 4th–1st, then "Handbremse, Kupplung treten, Richtungshebel auf 0, Kupplung
  loslassen".
- Firing halt: "Kupplung treten, Handbremse anziehen".
- Downshift: "Handbremse nach Gefühl".
- A turn that will not come round: "Handbremse — Schalten".
- Neutral turn: gear 1–3, clutch, steer, "großen Knopf am Wechselgetriebe drücken".
- No slope or hill-start instruction.
- Mounting tracks: brake "das andere Treibrad mit dem Lenkhebel" (p. 35). This shows one brake
  holding one sprocket.
- Towing (p. 44): the shafts are removed so the gearbox is out "but the brakes work". The brakes
  sit downstream of the gearbox.

**The gearbox button:**
- British MI summary, Nov 1943 (Prelim. Report No. 19, via alanhamby): a "mushroom shaped knob …
  operates hydraulically a brake on one section of the main shaft". Its purpose is "eliminating
  clutch drag and making the neutral turn more positive".
- The OLVAR's pumps run off the input shaft, so this brake needs the engine running (DERIVED from
  the same text).
- panzerbasics (secondary) calls it "the parking brake" and says it acts "on the main clutch".
- The Fibel's own halt procedure does not use it.

## 4. Static versus sliding friction of the lining

| Source | Ratio μ_static/μ_sliding (or static/dynamic torque) | Label |
|---|---|---|
| DARCOM-P 706-358 §14-8 (tank disc brake): brake factor 0.50 for service, 0.60 for the hold, for the "larger static pad-rotor friction coefficient" | **1.2** | MEASURED (a design assumption) |
| Inertia Dynamics P-7874-IDI p. 31 (dry spring-applied brakes): T_s = T_d/0.80, "used as a guide only" | **1.25** | MEASURED (catalog rule) |
| Kor-Pak / Hoist 2015 (industrial): static use should be "de-rated approximately twenty percent". Unburnished linings do not make full contact | **≈0.8** | MEASURED (practice note) |
| Wikipedia, Brake lining: ideally identical | 1.0 | unsourced |
| Wet clutches: paper about 1.0; one sintered example 0.08/0.05 | 1.0–1.6 | secondary, wet friction only |

- The sources span **0.8–1.25** for brake linings. Nothing supports 1.5 for a lining.
- A self-energizing brake amplifies μ. With gain G ∝ μ/(1 − cμ) and the servo at cμ_k = 0.5, a 1.2
  lining ratio gives a 1.5 torque ratio (DERIVED). This applies only if the Argus servo is that
  strong (Unknown).
- The Emero lining's static/sliding ratio: Unknown. SAE 690570 (Herscovici 1969, paywalled)
  measures static and dynamic coefficients.

## 5. A generic rule for any tracked vehicle's data

Rule (MEASURED as US practice; AMCP 706-355 §3-2.1, §8-28; TOP 2-2-610 §5.1.1; TOP 02-2-627A
§4.2.2; APG-MT-3280 §2.8):
- The service brake can **stop and hold**, both ways, on the vehicle's rated maximum slope θ_max.
- The parking brake alone **holds** there.
- θ_max is per-vehicle data. The US default for combat vehicles is 60 % (31°).

In game terms (DERIVED):
- dynamic `brake_force` per side ≥ W·sin θ_max / 2
- static ≥ the same

For the Tiger:
- θ_max = 35° (Spielberger) gives 160.4 kN per side. That holds dynamically to 35° and stops on
  level ground at 0.574 g, inside the 0.6 g design example and below μ 0.9 grip.
- The 60 % default gives 143.8 kN per side (0.514 g).

The rule needs no grip ratio k, which is Unknown, and it is not circular: θ_max is vehicle data,
not ground data. Tiger B, with its own table entry of 35°, would go through it unchanged.

## Repo claims checked

- **`drive-control-2026-11-02.md:54`** ("Button that brakes the gearbox input side"):
  - Partly confirmed: the British report says the brake acts on "one section of the main shaft".
  - The note omits two things. The brake is hydraulic and needs the engine running. Its stated
    purpose is to cancel clutch drag in the neutral turn.
  - The Fibel parks the tank on the hand brake, not on this button.
- **`drive-control-2026-11-02.md:209`** (neutral turn in gears 1–3 with the clutch out and the
  holding brake on): confirmed, assuming the "large button" is the Haltebremse. The Fibel never
  names it.
- **Folding the parking hold into the per-side brake datum** (`transmission-design.md:930` calls
  this a StandIn): for parking, the sources support it. The parked Tiger stands on the Argus discs
  through the hand lever. Only the neutral-turn mean hold is the gearbox button, and its torque is
  Unknown.
- **`tiger_1.tank.ron:165`** "0.2–0.35 g historical band for WWII heavy tanks": no source found.
  The only Tiger datum is the Fibel's 0.357 g average.
- **Rejected grip-limit sizing, "2.9 MW … energy-impossible"**: the rejection does not hold.
  - The Fibel's own stop implies about 1.83 MW peak at 33 km/h (DERIVED).
  - The energy per stop is ½mv² whatever the deceleration.
  - Brake force capacity is clamp force × μ, not a power limit.
  - The circularity objection to sizing a brake against ground μ does stand.
- **"self-energizing in British Report No. 19 and D 656/30"**: confirmed by Spielberger. The
  alanhamby excerpt of the British report does not say it. D 656/30 was not read.

## Sources

- Tigerfibel D 656/27 (1 Aug 1943). The German scan was read as page images (pp. 34, 40, 41):
  https://archive.org/details/die-tigerfiebel-handbuch-des-deutschen-tiger-panzers ; the English
  translation (2013): https://archive.org/details/tiger-i-official-wartime-crew-manual-tigerfibel-2013_202208
- W. J. Spielberger, *Der Panzerkampfwagen Tiger und seine Abarten*, 6th ed. 1998, pp. ~51–55,
  190–192 and ~198 (page numbers from the OCR page markers): https://archive.org/details/TIGERI
- British Military Intelligence summary, Nov 1943 (Prelim. Report No. 19), reproduced at
  https://www.alanhamby.com/transmission.shtml
- panzerbasics, Tiger E driving: https://www.panzerbasics.com/panzer/01_basics/01_Tiger_E/driving.htm
- TOP 02-2-627A (2021): https://apps.dtic.mil/sti/trecms/pdf/AD1133203.pdf . DTIC blocks bots; it
  was read via http://web.archive.org/web/20250202084759/https://apps.dtic.mil/sti/trecms/pdf/AD1133203.pdf
- TOP 2-2-610 (1980): https://archive.org/details/DTIC_ADA086958 ; ITOP 2-2-610(1) (1987):
  https://archive.org/details/DTIC_ADA180602 ; TOP 2-2-610 (2009): https://archive.org/details/DTIC_ADA526365
- Spitzer, *A Reevaluation of the 60% Gradeability Requirement*, TACOM 1975: https://archive.org/details/DTIC_ADB001666
- AMCP 706-355 *The Automotive Assembly* (1965): https://archive.org/details/DTIC_AD0830268
- DARCOM-P 706-358 *Analysis and Design of Automotive Brake Systems* (1976): https://archive.org/details/DTIC_ADA035143
- APG-MT-3280, Engineering Test of XM806E1 (1969): https://archive.org/details/DTIC_AD0859649
- APG-MT-4142, Comparison Test of M60A1 (1972): https://archive.org/details/DTIC_AD0903024
- MTP 2-2-608 *Braking, Wheeled Vehicles* (1971): https://archive.org/details/DTIC_AD0719084 ; TOP
  "Carriers, Full-Tracked" (1973), which lists 2-2-627: https://archive.org/details/DTIC_AD0759149
- CATV performance specification (2022): https://imlive.s3.amazonaws.com/Federal%20Government/ID41524952185772824397003045649043077552/Attachment%200001%20-%20CATV%20Perfromance%20Specification%206JAN2022.pdf
- Inertia Dynamics P-7874-IDI: https://www.servo2go.com/media/wysiwyg/pdfs/catalogs-white-papers/inertia-dynamics/inertia-dynamics-selecting-a-spring-applied-brake-white-paper.pdf
- Kor-Pak, Hoist magazine 2015: https://www.hoistmagazine.com/news/braking-bad-avoiding-improper-brake-selection-4608150/
- https://en.wikipedia.org/wiki/Brake_lining ; TACOM TR 11741 (1973), whose bibliography lists SAE
  690570: https://archive.org/details/DTIC_AD0771127

## Unknowns and what would settle them

- **Argus brake torque, lining area, servo ramp angle, lever and pedal ratios.** Settled by:
  - the D 656/22 chassis manual's brake chapter;
  - Henschel/Argus drawings or the 1940 Klaue patent, for the ramp geometry;
  - a tow-dynamometer breakaway test with the hand brake set on Tiger 131 (the MTP 2-2-627 method).
- **Whether the Tiger could lock its tracks, and the Fibel stop's application effort.** A recorded
  Tiger 131 brake stop would settle both.
- **Hand-brake latch and force.** The Fibel shows the hand brake in use but gives no force.
  D 656/22 would settle it.
- **Haltebremse torque and which main-shaft section it brakes.** OLVAR manual D 656/21+ Pt 2.
- **German period brake requirements.** TL 21/2014 "gepanzerte Vollkettenfahrgestelle", cited in
  Spielberger's TL list.
- **The brake text of MIL-STD-1180B and the original MTP 2-2-627 (1971) / TOP 2-2-627 (1980).**
  Not read; their criteria are known only through the DARCOM-P 706-358 summary.
- **Steel-track adhesion on dry concrete.** A source table (Wong; Merhof & Hackbarth) would settle
  it.
- **Static/sliding ratio of Buna-and-steel-chip lining.** SAE 690570, or a period lining
  specification.
