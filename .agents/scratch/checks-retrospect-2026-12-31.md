# Are we wasting time on checks? (28 to 31 December 2026)

**Here, but not there.** The first full check and the one independent reader kept crashes and wrong behaviour off main, and they earn their place. The waste is in repeating the full check, in its 31 minutes where about 17 is within reach, and in a few checks that caught nothing.

*[G] = MEASURED from GitHub's list of 1,403 runs. [S] = MEASURED from the sessions' recordings. [L] = MEASURED from the orchestrator's log. ESTIMATE = mine unless named. "Full check" = the lints and about 3,400 tests on a GitHub machine.*

## Where a landing's time goes

46 landings took a median of **3 hours** from their first full check to main [G]; nothing records when the code was "written". For 50 % of that time a test or asset run was going, for 25 % only pictures or measurements, for 2 % only a reviewer. The other 24 % is fixing, pauses and waiting for a turn. The last green check took 35 minutes and main followed 8 minutes later (medians). Sessions hardly wait for each other: the orchestrator's answers took 0.6 minutes (median) [S].

## The wastes, largest first

1. **The full check is repeated before a landing.** 30 of 43 landings ran it again after the first complete one: 96 more runs, 48 hours [G]. Our rule says a landing never waits for proof.
   - *Change `AGENTS.md`:* one full check per landing, started together with the reader. After fixes, only the lints and the tests that were red, then merge; main's run is the proof. Keep the first one: it was red in 16 of 43 landings.
   - *We lose:* now and then a fix breaks something else on main. *Saves* about 35 minutes a landing (ESTIMATE).
2. **The full check is slow.** 17 of its 31 minutes are compiling [G], and it ran 312 times. The first cuts have lain unreviewed on `park/gate-lock` and `park/gate-doubles` since 28 December; all the planned cuts give about 17 minutes (ESTIMATE of that paper).
   - *Change:* review and land them next. `try.sh` should also report the first red job at once: the lints take about 3 minutes, but it speaks only when the whole run ends.
   - *We lose:* no test. Open: memory with ten test threads on the Mac.
3. **Every picture run compiles the game again.** 340 runs, 274 machine hours, about 15 minutes of compiling each; 108 were on a commit already built for other pictures [G]. Threads sat idle 71 hours before picture results, against 50 before checks [S].
   - *Change:* `look.sh` keeps the built game per commit. *We lose* nothing. *Saves* up to 27 machine hours in three days (ESTIMATE), less in waiting.
4. **Main is checked again, and pushes wait for it.** 17 of main's 61 checks ran on code already green [G]. Main went red twice, both times through a faulty test, not the game. The log names four pushes held back, about 3 hours in all, one for a release [L].
   - *Change:* push when ready, except while a release is being cut; `ci.yml` itself says the newer run covers the older. `main-ci.sh` wakes the orchestrator only on red (watching took 8 % of its AI usage [S]).
5. **Field casts caught nothing.** 41 runs, 39 hours; 13 were red only because GitHub had no Mac, both releases included [G].
   - *Change:* take them off pushes; run them by hand when the fragment directions change. *We lose:* a Windows or Mac difference shows later. The full check covers Linux.
6. **The asset check trips over its own test tank.** At least 9 of 14 reds, and all 5 on main, came from the small test tank lacking a newly required entry.
   - *Change:* whoever adds a required entry to a tank's files adds it to `fixture_tank.py` in the same commit.
7. **Six reviewers where one does.** 57 one-lens helpers used as much AI as 63 single readers, who found faults just as serious [S]. Practice changed on the evening of the 28th; `AGENTS.md` and the lens README still ask for six. *Change the text.*

## What is worth its cost

- **One independent reader** (7 minutes): a client crash when the player's own turret is thrown off (#223), an endless loop in the new driver, a landing solver that stopped with a wrong answer (#452), armour-piercing rounds smoking inside the hull (#606).
- **The first full check:** a crash and a tank not put back whole in the section view (#628), an arithmetic crash in the picture of a hit (#619), things first drawn in mid-play. Code that did not compile came back in 6 minutes.
- **The asset check before landing:** plate tones that rounding could decide differently on each machine, and seams made from a wrong parts list (#222).
- **Pictures:** they steer the look. Two alarms (blue strips, a vanishing house) existed only on the hosted machines; the first still led to a real dark seam.

**Trim:** hidden starts (about nine builds, no errors) only for releases. The orchestrator's second reading (about 15 noted, yield two comment words) only for what came after the reader. Deliberate faults ("mutants") found a few weak tests and no game fault: only for new laws.

## AI usage

By price, helpers included (weights are an ESTIMATE) [S]: hosted checks 9 %, reviewers 11 %, pictures 12 %, messages and reports 11 %; reading, writing and measuring code about half. Half of the orchestrator's own share goes into messages, the board and reports. Each step rereads about 245,000 tokens, so every needless wake-up costs.

## What I could not see

- Whether an idle thread had other work; the limit on awake threads hides that.
- How the 24 % splits between fixing findings and waiting for a turn.
- Why 6 of the 62 red full checks failed (no saved log), and some asset reds.
- Checks under their own names (85 "Armour view" runs, for example) count in the landing times but not in the repeats, so point 1 is a lower bound.
