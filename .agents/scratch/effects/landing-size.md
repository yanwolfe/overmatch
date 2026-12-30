# True size, jets, and a cloud that does not pulse: design of the landing

Subject: the game's visual effects only (#626); nothing here changes game state (ADR-0014) or grows with distance (ADR-0023). By `effects`, 2026-12-29. After the burst at a wall (`landing-wall.md`), before the guns (`landing-guns.md`). The measurements of real shells are in `craters.md` and are not repeated.

**Chosen by the owner:** "true size, with jets. it feels plenty powerful." And: "the smoke cloud pulsates a little bit? i.e expansion 'reverting' a little, with some oscillation."

## 1. Why it pulsed
Two causes, both ours. MEASURED every 20 ms on every film there is: the page's six and the game's two.

| | What happened | How much | Cure |
|---|---|---|---|
| **The blend** | A film holds square roots of the smoke. The shader blended the roots, and a blend of roots holds less than the mean of the two pictures. So the cloud thinned and filled again between one and the next, 5 to 12 times a second | whole smoke up to 1 % off its course; it turned round 7 to 17 times in 5 s | Blend the smoke itself: square, blend, root. It then turned once in five of the six films |
| **The pour** | The air in the simulation was springy. Its pressure was brought to rest by 36 plain steps, which leave the widest waves standing; the next step starts from them, and they push like a spring. The whole cloud swelled and shrank about every 0.6 s | the shallow cloud's soil: 51, 40, 50, 41 at 0.5, 0.9, 1.2 and 1.5 s | Chebyshev's weights on 100 such steps |

- The second is the one the owner saw. Blending alone left it in the shallow cloud.
- **The steps.** Plain Jacobi steps are slow on wide waves; weights that change from step to step take all waves down alike ([Chebyshev-Jacobi](https://arxiv.org/pdf/1705.00103), [Wang 2015](https://wanghmin.github.io/publication/wang-2015-csi/Wang-2015-CSI.pdf); search excerpts, not read whole). Tried and wrong: weights for *all* waves with too few steps. That turns some waves round, which drives the air: the smoke was gone after 0.2 s. Now the weights serve the waves that so many steps can finish. MEASURED: 100 steps differ from 200 by less than 1 %.
- That a pressure left over acts as a spring is DERIVED here; no source found says it of smoke. The cure bears it out: with the pressure at rest the swing is gone.
- **The tool now refuses a film whose smoke swells again** once it fades (`make.py`). It refuses both films main has today.
- What still moves back is dust that settles: 95 % of the earth's cloud lies under 2.6 m at 1 s and under 2.1 m at 3.6 s, and its width only grows. The outline thins; it does not draw in.

## 2. What is as large as what
`scale.size` is 1: how much larger than measured a blast is drawn. Every length has it, times and speeds have its root and light its square, as they have the energy's.

- **Each film states how large it is at size 1** (`shown` in its pour): the earth's 0.85 of what was poured, by the filmed shells; the wall's 0.46, the share the earth's cloud took. No burst on a wall was found measured.
- **The earth's film is another pour**, low and wide. Height and width in metres beside filmed shells: 4.1 and 9.7 against 2.6 and 7.2 at 0.5 s; 4.3 and 11.0 against 3.1 and 8.7 at 1 s; 4.6 and 13.0 against 4.0 and 10.9 at 2 s; 4.6 and 12.9 against 4.7 and 12.9 at 3 s; 4.2 and 13.0 against 6.1 and 15.9 at 5 s. Of five throws of its fingers it is the one that stands open from every side, as the owner's page did.
- **Lumps follow from the crater.** The data states the volume all of them hold, 32 l, from measured craters. The largest follows from it, from how many there are and from how much rarer large ones are: 10 cm. No width is stated anywhere. Volume goes with the energy, so width goes with the size like every other length.
- **Chips off a wall hold as much**, a stand-in until a wall breaks by a law: the largest is 13 cm across, 17 before. A long chip holds what a round one would.
- **A cloud outlives its film by three tenths of its time**, in which the last picture thins from half its strength. So it was for the wall; both clouds now go by it. With the films shorter and the old times, the last picture had stood still for 5 s.
- **Depth is left out.** Our shells meet level ground flat and burst on it (`craters.md`, section 4). A burst deep in soft earth throws three times as much; it needs the depth in the event first.
- **A solid shot** keeps `own_share`, a stand-in: no source found for the earth it throws. It shrinks with the rest: its dust stands about 2.4 m high, and a tenth of its lumps fly over 4 m (ADR-0023's band is 4 to 10 m).
- **A cloud's shade on the ground follows the film's box.** It was stated in metres, for a cloud 18 m high. Six numbers went.

## 3. The jets
Thirty thin threads of earth that leave at once; the air stops them within 2.4 to 7 m, and they are gone after 0.44 s. A TASTE, all of it.

- One thread is nine pieces that run into one another, drawn by the clods' own path with a vertex and a fragment of their own. The place of each follows from its age by the clods' law of flight.
- **The filler drives them, never the round's flight**: a solid shot has none, and a flat shell's do not lean.
- **Out of the ground alone.** Off a brick wall, drawn in its dust, two or three stood across the picture as brown beams, and that cloud has fingers of its own.
- They are a blast of their own that is over in half a second, as the flash is, and take no cloud's place.
- **Darker than the cloud**, 0.5 to 0.92 of its colour, and most end little past its outline. In the first pictures from the game both were off, and the cloud swallowed them.

## 4. Left out
- **Haze.** `DistanceFog` is not on main yet. The three effect shaders take it when the valley's sky lands (#626).
- **The guns' films** come out of the same simulation and the same shader, so they are poured with the pressure at rest when they land.
- **The mark on the ground** (#125).
