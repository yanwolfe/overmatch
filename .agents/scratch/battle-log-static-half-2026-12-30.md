# The battle log, static half first (#491)

30 December 2026. Subject: the game's damage model shown after a Battle, game state only. Paper only; nothing is built. READ = from the code on 90c79b091.

**Yan's words that hold:** "a "battle log", of the hits that the player took, with the exact position, time, player and ammunition"; "incorrect to do it in the garage"; and on the finished page: "a little overcomplicated for now … focus on the static half (armor inspection in the garage), and then the log can build on top of it". Also: plain tools, nothing clever; labels are the trade's terms; no sentence in a panel.

## Where we stand
Armour inspection in the Garage is in the game: the armour view with its label (#558), the section (#628), and the damage model (#619). X already draws the last hit on the player's own live tank with the same viewer. So the first half Yan asked for is there. What this paper calls **the static half of the log** is the next small thing on top of it: *one hit, standing still.*

## What the player gets
A list of the hits their tanks took in the last Battle. Picking one shows that tank as the damage model, turned as it stood, the round's path and field in it, and each component as the hit left it. The player turns it by hand with the viewer's own controls. Beside it, rows:

| Row | From |
|---|---|
| Time | the Battle's clock as they saw it: time left at contact |
| Player, Tank | the shooter's name and tank |
| Round, Distance | the round's key; muzzle to impact |
| Plate hit | the part's name from the tank's words file |
| Plate, Total | the armour label's two numbers, taken along the round's line instead of the mouse's |
| Result | bounce, stopped or through |
| Out of action | the components it emptied |

**Not in it:** replay, a slider, key moments, hits dealt, the enemy's gun and round drawn, the way on the map, machine-gun hits, the tank's scars and paint. Nothing opens by itself.

## What is there, and what lacks (READ)

| Needed | Today |
|---|---|
| The record after the Battle | **There.** The client's store outlives the match; only the next connection clears it (`reset_shot_explanations`). |
| All of the player's hits | **Lacks.** The store keeps 128, taken and dealt together, and drops the oldest. |
| Which Battle, what time | **Lacks.** The tick is in the record, but the Battle's number and end are gone once the link is. They must be noted as the record arrives. |
| Shooter, tank, round, distance | There. The kill cam's card reads the same. |
| The struck tank, any of the lineup | There: every look is made before the start screen shows. |
| Turret, gun, recoil, breech as they stood | In the record (`Stance`); the kill cam's stage poses a tank by it, the viewer does not yet. |
| Components as the hit left them | There: `DrawnAsMet` with a standing each. |
| Path and field drawn over the tank | **Bound to X.** `spawn_record` and its frame work sit inside the pen cam, and X drives them on a live tank only. |
| Plate names, thickness along a line | There since #558. In December's list these were still missing. |

The damage model shows no paint and no scars. So the tank "as the battle left it" is not needed for this half; it stays its own work.

## How
1. **Keep the hits.** A `BattleLog` on the client takes each record of the player's own tank as it arrives, with the Battle's number and the time left. It holds the current or last Battle, starts anew with the next, and is never written to disk. The store of 128 stays as it is: it serves the live views. Nothing new is sent.
2. **One way to draw a hit on a standing tank.** What X does with a record (plan, path, field, pictures, standings) comes out of `xray.rs` into one piece that takes a tank's root, a record and a moment. X gives it a running clock, the log the last moment. X must look as before; its tests and three recorded hits show that.
3. **The screen.** A button "Battle log" in the Garage, there only when there are hits. It is a view of its own: the Garage's panels go, the list stands left, the rows right, Esc goes back. The tank on the stand is the struck one while it is open.

Three landings in this order. 1 has no picture. 2 is the only real work, and it is also what hits dealt and the replay would stand on.

**The hall round it.** I would keep the Garage's hall, eye and light for this half: they exist, and a place of its own needs ground, light and a warm-up of its own. Yan said the log does not belong *in the Garage*; a screen of its own in the same hall may or may not meet that. **This is the one thing to show Yan, as a picture.**

## Before anything is built
The page Yan tried (`log-page.html`) cut down to exactly this: list, one hit, rows. It is mostly taking away. Yan tries it; only then landing 1.

## To measure, not known now
- How many hits a player takes in a Battle, and what a decoded record weighs. If it is much, the log keeps the record as it came and decodes the one picked.
- Whether the fields read the depth of the Garage's camera as they do the player's in a Battle.

## Then the log on top, each by itself, each only if missed
Replay with a slider (the clock of step 2 made to run) · hits dealt (the records are there, less what the shot never reached) · the enemy's gun and round drawn · the map · opened from the results screen · machine-gun hits (the server records main-gun rounds only, so this one costs the server and the wire).
