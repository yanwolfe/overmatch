# Where the game's sounds could come from (2026-12-25)

Research for the game's audio. Nothing was bought, downloaded, signed up for or listened to: every
judgement about a recording comes from its published file list and description, not from hearing it.
Prices exclude tax and were read on 2026-12-25 on the maker's own page unless marked *(second-hand)*,
which means a search summary or a third party.

## Decisions

1. **Buy first: Pole Position Production, Panther Ausf. A, 299 USD.** It has the powered turret
   traverse, the tracks on their own microphones, and the whole engine from start to shutdown.
2. **Try two AI tools: ElevenLabs SFX v3 and Stable Audio 3.0.** The same 32-clip test on both costs
   3.56 USD.
3. **Public repository:** commit a raw clip only when its licence lets anyone pass the file on. In
   practice that is CC0, CC BY with credit, our own recordings, and Stable Audio output.
4. **Builds:** pack bought clips and ElevenLabs clips into one file before they ship. Today's builds
   carry loose `.ogg` files, which some of these licences forbid.
5. **Register:** one entry a clip in `assets/sfx/register.ron`, replacing `assets/sfx/cc.txt`.

## 1. The first four sounds

### Turret traverse

| Candidate | What the file list shows | Price |
|---|---|---|
| **[Pole Position, Panther Ausf. A](https://pole.se/product/panther-ausf-a-1943/)** (best) | Real Panther. "Turret, Start Rotate Steady", 4:48, and "Turret, Rotate, Off", 0:15, each from 4 stereo microphones, one at the driver's seat | 299 USD |
| [Pole Position, T-34-85](https://pole.se/product/t-34-85-russian-world-war-ii-tank/) | Real T-34-85. Powered traverse in three takes of 27 to 34 s (one a full circle); hand traverse, 2:28; 3 microphones | 449 USD |
| [BOOM, World War 2 Tanks](https://www.boomlibrary.com/sound-effects/ww2-tanks/) | Three powered and one hand traverse file from a T-34, plus gun elevation by hand | 329 USD |
| [Pole Position, M24 Chaffee](https://pole.se/product/chaffee-m24-medium-tank/) | "Hydraulic Traverse", 0:47, exterior only, 4 files | 299 USD |
| [Pole Position, Tiger II](https://pole.se/product/tiger-ii/) | Hand traverse only, about 1:07 | 449 USD |
| [Freesound 438133](https://freesound.org/people/craigsmith/sounds/438133/) | Old film-studio recording of a factory overhead crane: steady whine, motors start and stop, 2:09, 48 kHz/24-bit mono | free, CC0 |

The Panther wins because it is long enough to cut a clean loop and has a start, a steady run and a
stop. Forum posts citing Jentz give the Panther A an engine-driven hydraulic traverse, and other
secondary sources describe the Tiger's as the same family; that is not confirmed. One risk follows:
if the engine drives the traverse, engine noise is probably in the recording. Play the page's demo
before paying.

The two popular free "tank turret" clips are not tanks: [607310](https://freesound.org/people/lorefold/sounds/607310/)
is a kitchen blender pitched down, and [418881](https://freesound.org/people/KieranKeegan/sounds/418881/)
is a printer.

### Breech

| Candidate | What the file list shows | Price |
|---|---|---|
| **[Airborne Sound, Artillery Fire + Outtakes](https://www.airbornesound.com/downloads/artillery-fire-sound-effects/)** (best) | 21 clips of loading and ejecting on real howitzers: 4 breech movements, each with a near recording | 99 USD (79 USD without the breech clips) |
| [Pole Position, 105mm Howitzer](https://pole.se/product/105mm-howitzer-cannon/) | Second World War gun. "Bridge Open Close" (evidently *breech*), one 5.5 s take on 3 microphones, plus two dry-fire takes | 149 USD |
| [Pole Position, Warfare Library 3](https://pole.se/product/warfare-3-bombardment-sound/) | Performed loading on a 105 mm gun, 2:36, on microphones at 0, 1, 3 and 5 m; also a 57 mm naval gun | 199 USD |
| [Pole Position, Sherman M4A1](https://pole.se/product/sherman-m4a1-medium-tank/) | "Main gun loading" and "main gun open" in a real tank | 299 USD |
| BOOM, World War 2 Tanks | One Sherman loading file | 329 USD |
| [Bluezone, Tank - Explosion](https://www.bluezone-corporation.com/packs/tank-explosion-sound-effects) | Turret, breech and shell-loading sounds; the page does not say from what | 22.95 EUR |

Airborne wins on price and on what else it brings; Warfare Library 3 has the longer, closer loading
recording if the breech needs more. The Airborne pack also covers the cannon near and far: a 25-pounder (87.6 mm) and a 105 mm firing
blanks, recorded from 3 m to about 150 m. It was recorded outdoors, so the closed-in slam of a turret
has to be added. The [Sherman M4A3 pack](https://pole.se/product/sherman-m4a3-medium-tank/) (299 USD)
includes an echo profile measured inside the tank.

### Tracks

| Candidate | What the file list shows | Price |
|---|---|---|
| **Pole Position, Panther Ausf. A** (best) | Left and right track microphones, two sets, at slow, medium and fast; 25 synchronised channels, 10 takes, 252 files, 96 kHz/24-bit | 299 USD, same pack |
| Pole Position, Tiger II | The only running Tiger II, per the seller. 22 takes, 16 onboard and 12 exterior positions, 634 files | 449 USD |
| BOOM, World War 2 Tanks | A separate track recording for each of 8 tanks, Panther included; 395 files, 27.1 GB | 329 USD |
| [Freesound 329800](https://freesound.org/people/greatmganga/sounds/329800/) | Real T-26 driving at a Finnish museum, 14 s, camera microphone | free, CC0 |

None of the lists I read names the ground under the tracks. Different ground needs a second layer
(gravel, mud, paving) over the link and squeal recording.

### Brick and timber wall coming down

| Candidate | What the file list shows | Price |
|---|---|---|
| **[BOOM, Debris](https://www.boomlibrary.com/sound-effects/debris/)** (best) | Building collapses in three sizes; bricks dropping, skidding and trickling; dozens of wood entries | 139 to 269 USD by edition |
| [Bluezone, Building Collapse](https://www.bluezone-corporation.com/packs/building-collapse-sound-effects) | 94 sounds recorded in abandoned buildings, factories and quarries; no timber listed | 10.95 EUR |
| [Freesound 693376](https://freesound.org/people/SieuAmThanh/sounds/693376/) and [693397](https://freesound.org/people/SieuAmThanh/sounds/693397/) | 693376 is a brick wall pushed over by an excavator, 2.9 s, phone recording; 693397 is a similar 3.5 s take | free, CC0 |
| [Freesound 852221](https://freesound.org/people/SoundsLikeYukon/sounds/852221/), [635479](https://freesound.org/people/kyles/sounds/635479/), [542330](https://freesound.org/people/JamesCato101/sounds/542330/) | Excavator tearing into a building, 1:56; apartment walls knocked out, 2:00; bricks on bricks, 3.5 s | free, CC0 |

Debris wins because it offers separate bricks, planks and dust, which suits a wall that breaks into
pieces. Start with the free clips and the 10.95 EUR pack; buy Debris if they sound thin.

## 2. The rest of the list

| Need | Best source found |
|---|---|
| Engine start, idle, load, shutdown | Panther Ausf. A, take 7: start, idle, revs, steady speeds, off, 4:40, on 20 onboard and 6 exterior files. Its Maybach HL 230 is the same model as the Tiger II's |
| Cannon outside and far | Airborne Artillery Fire, above |
| Cannon from inside | Nothing buyable found. IWM catalogues a [1952 BBC recording of a Centurion](https://www.iwm.org.uk/collections/item/object/80004580) with the gun heard from inside *(second-hand; page blocked)*; it needs a paid licence. Otherwise build it from the outside shot, the Sherman echo profile and the breech |
| Tinnitus | Make it ourselves: a quiet high tone while everything else is muffled |
| Machine guns | [Pole Position MG 42](https://pole.se/product/mg-42-machine-gun/), 149 USD, 183 files, 24 perspectives. No MG 34 library found |
| Rain | [Sonniss GDC 2026 bundle](https://gdc.sonniss.com/), free, 7.47 GB: rain on windows, storms, city rain |
| Boots in mud | [Freesound 816760](https://freesound.org/people/YannSauvin/sounds/816760/), 0:53, 48 kHz/24-bit; [670850](https://freesound.org/people/bruno.auzet/sounds/670850/), 1:28; CC0 |
| Radio | Sonniss GDC 2026 has radio static, tuning and switch clicks |
| Crew voices | Record the owner and friends first: it costs nothing, we own it, and the owner knows the real commands. AI voices are the second choice |

**Other places checked**

- **Pole Position** has the deepest catalogue of real tanks I found: about 30 tracked vehicles, most
  at 299 USD. Gaijin's 2013 recording sessions for War Thunder covered several of the same vehicles
  ([Gaijin](https://warthunder.com/en/news/295--en), [Pole Position](https://pole.se/the-war-thunder-diaries/)).
- **Tiger I:** no library found. Tiger 131 now runs on an HL 230 from a Tiger II *(second-hand)*, so
  the Tiger II pack is the closest thing on sale.
- **BBC archive:** free for personal, educational and research use only; commercial use is cleared
  through Pro Sound Effects, about 5 USD a sound in 2024 *(second-hand)*.
- **Soundly:** 14.99 USD a month billed yearly. After cancelling, its Pro sounds may not go into new
  versions of a project *(second-hand)*, which is a bad fit for a game that keeps updating.
- **A Sound Effect** and the **Sonniss** shop resell many of these packs. Their pages blocked reading;
  buy from the maker.
- **Sound Ideas** resells the BOOM tank pack at 309 USD *(second-hand)*; its own catalogue was not
  searched further.

## 3. What each licence allows

| Source | Raw file in a public repository | Inside a build | Owed at release |
|---|---|---|---|
| CC0 (Freesound) | Yes | Yes | Nothing |
| CC BY | Yes, with credit | Yes, with credit | The credit line |
| Our own recordings | Yes | Yes | Nothing; keep a voice's written consent |
| [Pole Position](https://pole.se/shop/eula/) | **No** | Yes, as part of the game | Nothing. One user; more people need a multi-user licence |
| [BOOM](https://www.boomlibrary.com/terms-conditions-regular/) | **No**, processed files included | Yes, combined with other elements | Nothing. One user |
| [Airborne](https://www.airbornesound.com/user-licence/) | **No** | Yes, but players must not be able to reach it as a separate file | Nothing. One user, not a company |
| [Bluezone](https://www.bluezone-corporation.com/license-agreement) | **No** | Yes | Nothing. One user or workstation |
| [Sonniss GDC](https://sonniss.com/gdc-bundle-license/) | **No**, edited files included | Yes | Nothing |
| BBC archive, free download | **No** | **No** for a commercial game | A paid licence |
| [ElevenLabs effects](https://elevenlabs.io/sound-effects-terms) | **No**: never as isolated files | Yes, combined, made on a paid plan | Nothing after the plan |
| [Stable Audio](https://docs.stability.ai/stable-audio) | Yes: "You own your outputs, and can distribute and commercialize them freely" | Yes | Nothing |

Three clauses that are easy to miss:

- **No AI on bought clips.** Pole Position, BOOM, Airborne and Sonniss forbid AI training. Airborne's
  wording is broader and also covers uses that "support" AI. Rule: only our own or CC0 recordings go
  into an AI tool.
- **One disk and one backup.** Pole Position and Airborne forbid putting the files on a server or
  network drive.
- **BOOM's price label.** The page shows 329 USD with "/ year" beside it, yet promises a perpetual
  licence. Its terms describe both a perpetual buy-out and a subscription of at least 3 years. Check
  which one is in the basket. A banner offers up to 30 % off until 10 January.

## 4. AI tools

Quality remarks are expectations, not test results.

| Tool | Good for, bad for | Reached by | Price | Terms |
|---|---|---|---|---|
| **[ElevenLabs SFX v3](https://elevenlabs.io/docs/overview/capabilities/sound-effects)** | Short single sounds, 0.5 to 30 s, 48 kHz WAV; can make loops, but not as WAV. Its docs say exact repeat counts are not always followed. Text only: no recording as input | API | 0.12 USD a minute; Starter plan 6 USD a month | Commercial use on paid plans only. You keep your rights in the output. Your content trains their models unless you opt out |
| **[Stable Audio 3.0](https://docs.stability.ai/stable-audio)** | Text to sound **and sound to sound**: feed it our own recording and reshape it. Built mainly for music | API | 0.08 USD a clip; 25 free credits, worth 0.25 USD | You own the output. Opt-out from training. The maker says its training data is fully licensed |
| [Stable Audio 3 Small SFX](https://huggingface.co/stabilityai/stable-audio-3-small-sfx) | The effects-only version, run on our own machine | Download after accepting terms | Free under 1M USD yearly revenue | You own the output |
| [MOSS-SoundEffect v2.0](https://huggingface.co/OpenMOSS-Team/MOSS-SoundEffect-v2.0) | Text to sound, up to 30 s, 48 kHz mono | Download | Free | Apache 2.0 |
| Adobe Firefly | Follows a sound you perform by voice | App; no public effects API found | from 9.99 USD a month | *(second-hand)* |
| Sony Woosh | Effects model | Download | Free | Non-commercial: unusable |
| [GameSynth + Engines](https://tsugi-studio.com/web/en/products-gamesynth.html) | Not AI: builds engine sounds from parts and covers the Tiger I | Desktop app | 390 + 159 USD *(second-hand)* | Commercial games allowed |

**Crew and radio voices.** [ElevenLabs speech](https://elevenlabs.io/pricing/api) costs 0.08 USD per
1,000 characters, covers 90+ languages and takes acting directions. Its voice changer, 0.12 USD a
minute, turns our own acting into another voice, which keeps the timing of real commands. The radio
effect itself is a filter plus static.

**Separating and extending recordings.** [Meta's SAM Audio](https://github.com/facebookresearch/sam-audio)
pulls a described sound out of a mix, which could lift track squeal off engine noise. Its licence bars
"military or warfare purposes" and does not mention games, so leave it alone without advice.
[AudioSep](https://github.com/Audio-AGI/AudioSep) does a similar job under the MIT licence. Stable
Audio's inpainting can extend a clip.

### The test

Eight prompts, two for each of the first four sounds, four takes each: 32 clips of 8 seconds a tool.
The owner listens blind and marks each clip *use*, *use as a layer* or *no*.

| Tool | Sum | Cost |
|---|---|---|
| ElevenLabs SFX v3 | 32 x 8 s x 40 credits = 10,240 of Starter's 30,000 credits | 1.00 USD: first-month offer until 12 January, then 6 USD. Cancel, or it renews at 6 USD |
| Stable Audio 3.0 | 32 x 0.08 USD; 24 from text, 8 from a phone recording of our own (a heavy gate, a winch) | 2.56 USD; the smallest top-up was not stated on the pages I read |
| **Both** | | **3.56 USD** |

I expect single hits (breech, bricks) to pass more often than the traverse, which has to loop and
follow a changing speed. If so, AI fills the gaps around recordings and does not replace them.

## 5. How others did it

- **Record a tank in layers.** For Call of Duty: WWII the team wanted engine, treads and "metal groans"
  apart. On real tanks they could not isolate the engine, so they recorded a similar engine running on
  blocks. ([interview](https://www.asoundeffect.com/call-duty-wwii-sound/))
- **Load matters as much as engine speed.** The same revs under load and coasting sound different, so
  blend on two axes, speed and load, with intake, block and exhaust as separate layers.
  ([Arcella Sound](https://www.arcellasound.com/post/the-vacuum-cleaner-problem-architecting-aaa-vehicle-audio-in-wwise-and-fmod))
  Our loop follows crank speed only (`src/sfx/mod.rs`).
- **Run inside and outside together.** A War Thunder modder asks for both versions of the engine to play
  at once, so that changing camera blends them instead of restarting the sound, and for reload sounds
  split by gun size. ([request](https://github.com/GaijinEntertainment/fmod_studio_warthunder_for_modders/issues/142))
- **Distance changes the sound, not only its volume.** A recordist with a Centurion and a Sherman heard
  mostly track squeal from a tank coming closer and low exhaust rumble from one driving away.
  ([Schuetze](https://www.stephanschutze.com/listen-blog/tanks)) That is a cue players could use.
- **Make the cannon humbling by quieting the rest.** DICE gives every sound a real-world loudness, and
  the loudest one pushes quiet ones out of a moving window.
  ([GDC 2009 slides](https://media.gdcvault.com/gdc09/slides/GDC09_Clerwall_HDRAudio.pdf)) War Thunder
  also lowers other sounds near an explosion and varies the shot with the terrain.
  ([post](https://warthunder.com/en/news/6372-development-new-soundscape-tools-in-war-thunder-en))
- **Engines can be synthesised.** World of Tanks: HEAT built several tank engines from analysed
  reference recordings, without field recording. ([AK Audio](https://akaudio.com/en/portfolio/wot-heat.html))

## 6. The register, and where private files live

**What the project does today**

- The seven sound files are ordinary git files, not LFS: `.gitattributes` has no audio rule. A clip
  committed by mistake stays in the public history.
- LFS files sit in a Cloudflare R2 bucket whose read key is committed, so LFS is public too.
- `release.yml` puts the `assets/` folder beside the program, so players get loose `.ogg` files.
- The game stops at startup if a sound named in the data is missing (`src/sfx/mod.rs`).
- **All seven current clips have no recorded source or licence**, and they are already public.

**The register:** one entry a clip.

```ron
(
    clip: "sfx/turret/traverse_loop.ogg",
    sha256: "...",
    made_from: "Panther, t10, Var SFX, Turret, Start Rotate Steady, Interior, Driver, RSM191.wav",
    source: "Pole Position Production, Panther Ausf. A, https://pole.se/product/panther-ausf-a-1943/",
    licence: "Pole Position single-user EULA, read 2026-12-25, https://pole.se/shop/eula/",
    raw_public: false,
    ship: Packed,      // Loose | Packed | No
    owed: Nothing,     // Nothing | Credit("...") | Pay("...") | Ask("...")
)
```

For an AI clip, `made_from` holds the model, prompt and date. Two checks make it work:

1. Every sound file in git has an entry with `raw_public: true`.
2. A public release refuses any entry with `ship: No`, or with `Pay` or `Ask` still open.

The seven current clips start as `owed: Ask("source unknown")`.

**Private clips:** a second R2 bucket with no public key, separate from the LFS one. A script fetches
the clips the register names into a git-ignored `assets/sfx/private/` and checks each `sha256`. The
release workflow and CI get the key as a GitHub secret. Only the finished game clips go there; the
bought libraries stay on the buyer's disk with one backup.

**What this costs**

- A clone without the key will not start once the game's data names a private clip. I would accept
  that, and prefer a public clip wherever it sounds as good.
- Pole Position's and Airborne's "no server" wording may cover even the finished clips in a private
  bucket. Ask the seller in writing before the first purchase.

## 7. Left for the owner

- Where the seven current clips came from.
- Any purchase, sign-up or email to a seller.
- Whether a stranger's clone must still run.
