# One design for everything that breaks: what it starts from

The game's model of how buildings, trees and outside parts break; game state only. The owner's worry (28 December): "we're stacking custom systems without integrating them properly, such as the breaking external components, or destruction of materials". The promise: before any new kind of breaking is built, all plans are checked against each other once. This page lists what is known; the design decides.

## What we expect, of anything that breaks

- What has lost its support comes down, within a second or two. What still has support stays.
- Nothing leaves that was not touched and has not lost its support.
- A tank gets through, or stalls against a load greater than its push.
- Today's game and a count of roofs or tons are references, never a bar.

## Truths that are missing, each found by evidence

| Missing truth | Seen where | Evidence |
|---|---|---|
| A wall carries what has come to rest on it, with its true weight, not the solver's squeeze | The town house's gable hangs over a lost corner | #413, #575; push-law paper, section 10 |
| Timber snaps along its length | A 16 m wall plate sweeps the rafters off | Push-law paper, section 11 |
| A piece leaves only when the push reaches what it takes to move it with all it carries | Rafters leave at 5 kN where the law reckons hundreds | Push-law paper, section 11 |
| Wall and gable are one body of masonry, asked again when their load changes; a cracked seat bears at its edge | The gable's check asks 14 to 21 times too much | #413 |
| Lime mortar, a joint kind of its own | A house like the town house was probably laid in it | #413; needs the row above first, and the owner's word: it reverses "village bricks use cement-lime" |
| A hole is real: rounds pass, the section left bears | Shells through walls | #602; shells-on-walls paper, laws C and E first |
| Roots hold with a plate of earth, and it costs work to tear one out; twigs catch | Trees break loose for free once tipped | `assets/materials/attachments.ron`: a root plate has a measured overturning moment, and 1 J/m2 of separation work, a stand-in |
| Roof, ceiling and floor boards are separate, not one stiff sheet | The ceiling stays up over the lost corner | #413 |
| An outside part comes off by its own fastening | Marks paper, landing c, on hold | #593 |

Costs that already show: a sheet of 160 roof-board blocks breaking up as it lands takes 160 to 860 ms in one tick.

## What the design has to answer

1. Which of these are one law read at different places, and which code goes when it is said once?
2. Do buildings, trees, fences and a tank's outside parts use one kind of joint and one kind of break? Where not, why?
3. The order of landings, each playable by itself, each with what it deletes.
4. What each costs in the tick on two cores, and what is measured before the next one starts.
5. What we expect to see at each step, with absurd ends, written down before the run.
