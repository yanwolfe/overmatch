# How shells and belts get to the gun: design for #492

Subject: the game's ammunition and loading, as a rule and as a display. No damage topic, and free of any match format.

The owner played this on a page and approved it on 2026-12-27 ("gorgeous, it's ready to go into the game"). The page is `tmp/art/reloading/index.html`, outside the repository. Its rule is in `law.js` and `guns.js`, its drawing in `ret.js`, `low.js` and `hud.js`. Where this text and the page differ, the page is what was approved. What the page does not cover is marked **not played**.

## The rule for the main gun

1. **Places lie in groups, and each group has its load time.** Whoever loads always takes from the fastest group that still has a shell. Where the turret points does not matter. The first group is the *ready* one.
2. **Kinds are pools.** The tank knows in which places a shell lies, and how many of each kind it has left. Which kind lies in which place is not known and not shown.
3. **A shot starts the next load by itself**, of the kind marked as next. When that kind has run out, the first kind that is left becomes the next.
4. **Changing your mind undoes the load.** Picking another kind while a hand loads runs the progress back to 0 at twice the speed, and then the new load starts. Picking the first kind again turns it round where it is.
5. **With a shell in the gun, the first press only marks the next one.** A second press takes the loaded shell out, and then loads the marked one. A shell taken out goes back where it came from, or further back if that group is full, so changing your mind never beats waiting. How long that takes goes by the way it came, also when it ends up further back.
6. **A machine commits.** A load that a drum or a wheel has begun finishes; another pick only marks the next. Taking a shell out behind a machine is slow work by hand for the commander, and can be turned round like any other.
7. **The ready group refills.** One shell at a time moves from further back into it, until it is full or nothing is left further back.
   - *When the refill leaves the gun manned* (a loader does it), it runs by itself. It is on by default. It starts after the loader has rested 2 seconds with nothing else to do. A shot ends it at once, and that shell starts over.
   - *When the refill takes the crew off the gun* (commander and gunner fill the drums or the wheel), it starts on an order, or by itself when nothing is left that can be loaded. No gun in the turret fires meanwhile. Pulling the trigger calls the crew back and does not fire: the progress runs back to 0 at twice the speed, and then the gun works. The order given again turns it round.
8. **One person does one job at a time**, in this order: the main gun, an empty machine gun, a half-used belt, the ready shells. Firing is no such job (**not played**): a loader who stands in at the coax trigger goes on loading meanwhile.

9. **A job goes as fast as its requirement is served**, and one that nobody can do waits where it is (**not played**; it is the game's rule for crew out of action). A shell in the gun waits in the gun: with nobody to take it out, the second press does nothing and the gun can still fire. Whoever swaps into the loader's seat loads at their own pace.

Nothing in the law asks which tank it is. Two facts in the data make all the difference: who loads from the first group (a person, or nobody: then it is a machine), and whether the people who refill are also needed to fire.

## The rule for machine guns

- **A unit is what the crew loads at once**: a drum, a bag, a box.
- **All the machine guns of a tank share one pool of spare units.** It has no near and far places.
- **A gun that holds one unit has it changed whole.** That happens when it is empty, or when it is half used and has been quiet for 4 seconds. The half-used unit goes back to the pool with the rounds it has left. Firing breaks off the change of a half-used unit.
- **A gun with a main box gets units hooked on to the end of its belt**, whenever there is room for a whole one and it has been quiet for 4 seconds. It can fire meanwhile.
- The main gun comes first: when it needs the person, the work on the belt stops and starts over later.
- Heat waits. So do autocannons, until a tank has one: they need this rule's units and the main gun's kinds together, and nobody has played that.

## What the player can order

| Order | How |
|---|---|
| Pick the next shell; pick it again to swap it in | number keys, 1 for the first kind |
| Stop or resume keeping the ready shells full; on a machine-loaded tank, start the refill or call the crew back | the action wheel, no key of its own |
| What to carry | in the Garage, so many of each kind, up to the tank's places; fewer is allowed, and a kind that only fits some places has its own limit. It starts from the usual load |

One shell of the load starts in the gun, and the ready group is filled first.

**Keys.** The number keys pick shells, and Q is kept for the action wheel, as on the page. The owner means to rework crew swapping and wants nothing new built on it. Until then the seats are on Alt with 1 to 5, this design's proposal, **not played**.

## What the player sees

Sizes are for a 1920 x 1080 screen and scale with it. Nothing fades while idle.

**The load: an arc on the left of the aim**, 96 degrees long, with the seconds left beside it. It fills white. The part spent fetching from further back is amber, and so are its seconds. While an undo runs, it empties the same way. While the crew is off the gun, the same arc and seconds show the refill in amber, with a short line of text ("Refilling the drums", "Back to the gun").

**The ready shells** are one plain shell shape that says nothing about the kind, and an empty place is an outline. The shell being loaded keeps its place until it is in the gun; the one in the gun is not counted as ready.

- *A person loads the gun:* a pile on the right edge of the card at the bottom, tips to the right, eight to a column and at most three columns. It is used from the top. While the loader refills it, small amber seconds for each shell stand beside it. The reticle shows nothing of it, since the refill does not stop the gun.
- *A machine loads the gun:* on an arc on the right of the aim, 22 places at most, tips toward the aim. The AMX-13's two drums are two stacks, the upper one used first. When a shell is in the gun, the top place empties and the rest spring up one place. A refilled shell appears above the top one, in a bit of space kept for it, stands there for 0.14 s, and pushes the whole stack down.
- *More ready shells than places to draw:* only the last few fade out, and only then a number says how many there are.

**The card at the bottom:** one cell for each kind, with its key, its two-tone icon and how many are left in all. The icon fills from its base as that shell goes in. A small mark stands above it: full for the one in the gun, hollow for the next. No other text.

**Machine guns:** above the card, side by side, one bar for each gun, always 64 long, cut into the units the gun holds. Amber is the unit going on; an amber edge means empty with nobody free. One "+N" at the end counts the spare units.

**Where it stands.** Outside, the arcs stand round the point the player looks at, never round where the gun points. They run on the circle round the aim, of radius 120, which the setting RETICLE SIZE scales and the aiming signs share (`assets/ui/sight.ron`). The set range stands right of the right arc. In the gunner's sight the arcs move to its border and follow the glass, which itself moves on the screen: the load at 1.02 of its radius, the ready shells at 1.07. The card moves to the lower right corner. The range is not printed there, since the glass shows it. The amber dot of the held look is drawn above the arcs.

**When the crew is out of action** (**not played**, this design's proposal): a gun that is loaded but cannot be fired has a faint arc and no seconds; a load that nobody can go on with keeps its progress and loses its seconds. A machine gun nobody can fire is faint too.

The status panel no longer says anything about loading, belts or kinds. The fuze mode (key V) has no place on the page: its line stays there until it gets one.

## What each tank's data must state

- **Groups of places**, fastest first: where each place is, in the order they fill, the seconds for one shell, and who loads from it (nobody: the machine; then also the seconds for taking a shell out by hand). A group may be one that nothing loads from directly, like the AMX-13's hull.
- **The refill:** the seconds for one shell, and who does it.
- **The shape of its magazine**, if it has one: a wheel, or a number of drums.
- **Kinds:** the usual load of each, in the order of the keys, and a limit where only some places take it.
- **Machine guns:** the rounds in a unit and the number of spare units, once for the tank; for each gun, the units it holds, who changes them, the seconds, and who must be free to fire it if it stands on the roof.
- **Each round:** its type, for the icon (`round_type` has it today), and whether it is traced, for the red dot in the icon's base.

Laws of the game, the same for every tank and none of them measured: undoing at twice the speed, 2 s of rest, 4 quiet seconds. The rest may later shrink with skill, or go.

### The two tanks in the game

The tanks' sheets state every number and where it comes from.

The T-34-85 has 55 places. The 50 here leave out the five for its sub-calibre rounds, which the game does not have. Decided: its data states 55 places, since a place is a fact about the tank and the same cartridge fits it, and a usual load of 50. At most 50 of them are HE, the longer shell.

The page also runs a Merkava Mk 1, an AMX-13, a T-72 and an M60A2, to show that the rule fits them. Their numbers are mostly placeholders and are not proposed for the game.

## For whoever builds it

- **The server owns all of it**, and only the tank's own player receives it. The pick is a kind, not a step, and the server decides from its own state what a second press means.
- **The Garage's load arrives with the choice of tank** (`JoinBattle`), and it is outside input: a load with more shells than places, over a kind's limit, or of another length than the tank's kinds is refused, never trimmed. It is kept in `garage.ron` for each tank. The counts are built when the tank spawns, from its data and that load.
- **The wire holds no deadline.** A job is what was left of it at one tick and the rate it goes on at (`tank::loading::CrewWork`), so nothing is sent while it goes on, and undoing is the same job with its direction turned.
- **Who does a job is in the tank's data:** the weapon's `load` requirement, and the refill's own. `damage::CrewAtWork` keeps each person at one job a tick, in the order of `tank::loading::Job`.
- **Spare belts are counted in rounds**, so the rest of a half-used unit is not lost. "+N" rounds up: the last unit put on may be a part of one.
- **A shell in its place can be hit** (`src/tank/stowed.rs`). In the game's damage model each place is a volume with an HP pool of its own while a shell lies there. Emptied, the shell is lost and its place is empty: at one chance it bursts and knocks the tank out, otherwise it is just gone (`damage::process_cookoffs`, `assets/damage/cookoff.ron`). Its kind is drawn from those lying in the tank. Decided by the owner: no chain from shell to shell, and wet stowage or bins, once a tank has them, lower that chance at their places. The shell in the gun and the one on its way to it cannot be hit; one the loader carries forward lies where it came from until it is laid down. It is gone rather than spent and in the way, because no player could tell the difference.
- **Sound** (`.agents/docs/design/sound.md`) needs to read: which job, who does it (a person or the machine), its progress from 0 to 1 and its direction, the point where fetching becomes loading, and the moment a refill ends because the rack is full.

**The order.** Each step can be played by itself.

1. Built: counts that are real, groups with their seconds, hand loading with undo, the loader's refill, number keys, and the display (`src/tank/loading.rs`, `src/loading_hud.rs`).
2. Built: the shared machine-gun pool, changing half-used units, and one job at a time for each person.
3. Built: the load chosen in the Garage (`src/tank/shell_load.rs`, `src/shell_choice.rs`), in the bar beside the tank's name: a row for each kind, with its icon, its name, its number, and a line between two buttons that can be held. Every line is as long as all the tank's places, and on it stands how many more of the kind fit beside the others. The owner asked for the rows and for no total, and expects the menus to change many times: it is kept plain.
4. The action wheel with its one order. The refill is on by default, so nothing waits for it.
5. With the first tank that a machine loads: committing, the crew's refill and calling them back, the magazine on the right arc. Neither tank in the game needs it, so it would be code without a user until then. The same goes for main boxes and roof guns, and for one person who changes the belts of two guns: the sheet must then say which comes first. Today two guns that are after the last unit, or after one person, take their turn by the mounts' names.

The gunner's sight (#495) places the printed range and moves the glass on the screen: the display is built on top of it.

**Worth testing:** shells fired, in the gun, in hand and in the groups always add up to the load; no sequence of picks loads a kind sooner than waiting would have; nobody does two jobs at once; the pile shows exactly the ready count.

## Still open, for the owner

- What a tank does when everything is fired, and whether it can take on more during a Battle. Both wait for the match format. Until then it simply has no shells, and its machine guns still work.
- Which key fires which machine gun on a tank with several, and telling two alike apart on the bars.
- A tank with two main guns: the display would show the gun in hand.
- Every number called a placeholder above, once it has been felt in the game.
