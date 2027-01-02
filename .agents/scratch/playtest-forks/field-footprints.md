# Pen cam: field footprints on the surfaces a field meets

**Status:** closed. Settled 2026-12-29 (#619) as none; no view draws a field as a volume since #645, so nothing is left to
tint with.

Subject: Overmatch's damage model, a video game. A field (a spall cone's or a burst's dose
distribution) is game state, which the pen cam drew as a translucent volume in potency bands;
components and crew are HP pools.

**The question.** Should a field, besides its own volume, also tint the surfaces it meets (the
body's glass, the components and their state fills) in its potency band, and by which rule?

**Settled: none.** The trial of 2026-10-25 painted grey components. Every view now draws the tank viewer's
damage model, whose parts wear their state in colours of their own: a band over them would cover the
outcome, which already says what the hit did.

**Rejected.** Painting the components alone by role: a hard one where a field meets a face turned to its
origin, a crew station, a witness (ADR-0040), wherever its surface lies inside a field. And painting every
surface by the hard rule, the armour included, which covered the tank in the bands.

**Lives in.** Design doc §5, "How a hit is drawn" (`.agents/docs/design/armor-penetration-and-damage.md`).
