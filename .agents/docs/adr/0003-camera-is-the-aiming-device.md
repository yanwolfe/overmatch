# The camera is the aiming device, so zoom never moves the aim

The third-person camera doubles as the gun sight — `aim` casts a ray through screen center — so the camera's look direction must stay the player's, and **zoom only changes the orbit distance**. Distance slides the camera along its own view axis, which provably cannot move the aim point (the screen-center ray is unchanged; only the eye slides along it).

We evaluated an authored "rail" camera that varies height/angle with the zoom level. It's incompatible with aiming for two reasons: moving the camera *off* the view axis shifts where the screen-center ray lands (parallax → the aim drifts as you zoom), and authoring the look *angle* seizes the very degree of freedom aiming needs. So the rig is a free-aim orbit, full stop.

A cinematic or commander's-hatch view can still exist later, but only as a **separate, non-aiming camera mode** — and a true aim-holding cinematic rail would require inverting control so the *aim point* is primary and the camera follows it (the DesiredAim inversion). Recorded so the rejected rail isn't re-proposed.

**Amended 2027-01-01 (#643).** The last 5 m of the way in leave the view axis and bend down to the commander's eyes, head out of the hatch. The rig stays a free-aim orbit: the look angle is the player's at every place on the way, and the parallax that the first reason above names is undone as it arises. As the orbit's centre slides off its pivot, the look turns by exactly what keeps the aim point under the mark (`camera::under_mark`); for an aim nearer than 50 m it turns as for one that far, so that a wall close ahead does not swing it. The cut back from the sight keeps the aim point itself, however near.
