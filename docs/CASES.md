# Case files

[Architecture](ARCHITECTURE.md) · [Developing](DEVELOP.md)

Every map in Cutaway is a case, and every case can be played in several modes. The catalogue is
[`sim/src/cases.rs`](../sim/src/cases.rs). **The Tuesday Protocol** in **Story shift** is playable. Everything else on
this page is a design: the menu shows it as a blueprint with a lock, and the game and the server refuse to start it.

## Rules every case keeps

- Two eras, seventy years apart. Each side sees only its own rooms, and every lock needs something from the other side.
- Wrong answers cost dignity, never progress. Nothing can be used up before it has done its job.
- Nothing depends on colour or sound alone.
- Three chapters, then a finale that needs everybody at once.
- With three or four players, people share an era. They share its inventory and journal too, so extra hands help
  but no puzzle needs more people than the case's smallest crew.

## The Tuesday Protocol (open)

The Horological Estate, 1924 and 1994. 2 to 4 players online, or one alone. The Study, the Clocktower, the Observatory; 14 enigmas.

## The Midnight Sleeper

![Blueprint of a night train](cases/sleeper.svg)

A night train, 1931 and 2001. 2 to 3 players, 12 enigmas.

**The idea.** The past can shunt carriages. Reorder them in 1931 and the train in 2001 has always been that way round, so
the way through the present is a sorting puzzle solved in the past.

1. **The Dining Car.** Place cards in 1931 become stains on the tablecloths of 2001. Seat eight guests by what the stains
   say they will spill. The menu is the cipher: each course stands for a carriage.
2. **The Mail Van.** 2001 finds seventy-year-old letters and reads out postmarks. 1931 sorts the same letters into pigeonholes, which
   decides which ones are ever delivered. One of them is addressed to the goose.
3. **The Engine.** 1931 holds steam pressure while 2001 throws the points from a dead signal box. Whistle codes are the only thing that crosses.

**Finale.** Arrive exactly on time, seventy years late: both stop the train on the same mark.
**Third player.** The guard, free to walk between carriages of one era while the others stay at their posts.

## Low Tide at Gull Rock

![Blueprint of a lighthouse](cases/gull-rock.svg)

A lighthouse, 1908 and 1978. 2 to 4 players, 13 enigmas.

**The idea.** The tide runs opposite ways. When 1908 is dry, 1978 is flooded. Either side can turn the tide wheel, which helps one
and soaks the other, so each move is agreed first.

1. **The Boathouse.** Things left on the 1908 sand wash up in 1978, further along by the current drawn on the chart.
2. **The Spiral Stair.** Six landings, half of them under water at any time. Climb by taking turns to be the one who waits.
3. **The Lamp Room.** 1908 grinds and turns the lens. 1978 sees where the beam lands and reads the flashes back as an answer.

**Finale.** Guide a ship in fog: one side has the chart, the other has the light.
**More players.** One pair on the tide wheel, one pair on the stairs.

## The Grand Pigeon Hotel

![Blueprint of a hotel](cases/pigeon.svg)

A hotel, 1955 and 2025. 3 to 4 players, 15 enigmas.

**The idea.** One lift serves both eras. Whoever rides it changes sides, and it only moves while somebody holds a door. Who is
where is the puzzle.

1. **The Lobby.** Every room has the same key. Guests in the 1955 register sign with habits, and 2025 has the complaints they left.
2. **The Thirteenth Floor.** It exists in one era at a time. Carry a room's worth of clues across before it goes.
3. **The Roof Coop.** Pigeons carry one item each between the eras and always fly home. Work out where each one thinks home is.

**Finale.** Check everybody out: all players in the lift, both doors held by things rather than people.
**Why three.** One rides, one holds, one reads the bell panel.

## The Carousel Never Closed

![Blueprint of a carousel](cases/carousel.svg)

A pier funfair, 1938 and 2008. 2 to 4 players, 12 enigmas.

**The idea.** Mirrors show the other era. Players see each other's room in reflection, reversed, but only from the right spot.

1. **The Midway.** Rigged stalls. 2008 has the inspector's report on how each one cheats; 1938 has to win anyway.
2. **The Hall of Mirrors.** Turn mirrors to pass a view through four rooms. What one side points at, the other can finally see.
3. **The Carousel.** Horses in 1938 are missing in 2008. Put the riders in order from the tune, played forwards on one side and backwards on the other.

**Finale.** Stop the music on the right horse in both eras in the same bar.
**More players.** One points, one looks.

## Moonbase Marmalade

![Blueprint of a moon base](cases/marmalade.svg)

The Sea of Tranquillity, 1969 and 2039. 3 to 4 players, 16 enigmas.

**The idea.** Everything sent across takes four seconds to arrive. Warnings have to be early, and orders have to be about the future.

1. **The Airlock.** Three doors, never two open. Call the sequence far enough ahead that it lands on time.
2. **The Greenhouse.** 1969 plants, 2039 harvests. Orange trees in the wrong beds block the corridors seventy years later.
3. **Mission Control.** A console for each player, with labels that belong to somebody else's.

**Finale.** A countdown said together, by people who hear each other four seconds late.
**Why three.** Two at the eras' controls, one as mission control with both clocks.

## Modes

| Mode | Idea | Needs |
|---|---|---|
| **Story shift** (open) | The whole case at your own pace. | |
| **Switcheroo** | The clock strikes every five minutes and everybody changes era. Leave notes for whoever inherits your desk. | Seats that change era during a game; a warning a minute before |
| **Goose loose** | The goose hides one tool per chapter and honks from its hiding place, sometimes in the other era. | Hiding places in every room; a caption and an on-screen arrow for each honk |
| **Beat the kettle** | A kettle comes to the boil. Each solved enigma takes it off for a while. Boiling over costs a biscuit, not the game. | A timer in the rules; off when relaxed mode is on |
| **Quiet carriage** | No chat. Pings, chalk marks and meaningful looks. | The server drops chat; enough ping kinds to manage |
| **Daily shift** | One seed a day, the same for everyone, with a time to compare. | A date from the server, so clocks at home do not matter |

## Opening a case

1. Write its rules as chapters in `sim/src` with a solver, like `study.rs`. `Game::apply` picks the chapter by `Game::case`.
2. Build two dioramas per chapter in `src/rooms`.
3. Test a full campaign for the smallest and the largest crew.
4. Replace the blueprint `assets/ui/case-*.png` with a colour picture and set `open: true`. The menu, the lobby and the server follow that flag.

`docs/cases/render.py` draws the blueprints. `python3 docs/cases/render.py --png` also writes the menu pictures and needs Google Chrome.
