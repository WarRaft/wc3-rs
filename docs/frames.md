# Interface frames: FDF and the Console

`UI\FrameDef\*.fdf` read as text, drawn as the game draws it, and the
Console: a page that runs a map's interface code without the game. The FDF
grammar, names and layout are [fdf-rs](../../fdf-rs/README.md)'s; the pages
are `extension/fdf-view.js`, `console-view.js` and `editor/src/` (`frames.rs`,
`console*.rs`, `made.rs`, `moves*.rs`). How the game itself draws and reads
frames, measured: [UI's README](../../UI/README.md).

## FDF as text

The editor's game interface reads `StringList`s with the same parser.

- **One grammar for every statement** (a name, values, an optional `{ }`):
  nothing knows `Frame` from `Width`, so anything the game reads parses
  (its 84 files: no problem). Colours by shape: a name with a block a
  keyword, without one a property; strings, numbers (`-0.002f`), bare
  words, comments. Problems: a missing `,`, an unclosed `{`, a stray `}`.
- **Names** ([fdf-rs](../../fdf-rs/README.md#reference-names)): a block
  declares the last string of its header before a bare word
  (`Frame "BACKDROP" "Name" INHERITS "T" {` declares `Name`); a top-level
  table (`StringList {`) its keys; every other string refers by its text.
  Seen: the project's frame files and the game's (what
  `UI\FrameDef\FrameDef.toc` lists and the `.fdf` paths their strings name,
  through `game=`).
- **Code links softly, by text alone:** a string literal in any code
  language whose text is a declared frame or key is a reference to it,
  whatever it's passed to; no function is named. The names are a set per
  project (O(1) lookup), rebuilt when code or frame files change. What a
  literal means by its parameter is the extended declarations' (`@frame`,
  [warraft-and-models.md](warraft-and-models.md)).
- **In `.fdf`:** go to definition (into the game's archive), references,
  hover (line, place, enclosing frame), rename (the project's frames and
  keys, not the game's); outline as a tree; workspace symbols; completion
  in a string (`"` starts it); a path string links to its file (`IncludeFile
  "UI\FrameDef\UI\EscMenuTemplates.fdf"`); an inherited frame declared
  nowhere: `unknown-name`, once the game's files are seen.
- **From code:** F12, references and rename through such strings;
  Ctrl+Space in any string offers frames and keys (not on `"`); `"` closes
  itself in JASS.
- **`.toc`:** a frame file a line (the game's `FrameDef.toc` in the model
  with its files; a map's via `BlzLoadTOCFile("war3mapImported\\Menu.toc")`,
  which may list the game's). Lines coloured, each a link (the project's
  over the game's); warnings `missing-file` (neither the project's nor the
  game's; an FDF string naming a `.fdf` too) and `toc-last-line` (no line
  break after the last: the game doesn't read it). A string in code naming
  a file the project sees links to it.

## Frames view

`wc3.fdf.view`, the button in an `.fdf`'s title (`extension/fdf-view.js`,
`webview/fdf-view.js`, `editor/src/frames.rs`): beside the text, one of the
file's frames as the game lays it out in its 0.8 × 0.6 screen, without the
game.

- fdf-rs's definitions and layout (checked against Game.dll's), textures by
  the skin chosen (`UI\war3skins.txt`, the map's `war3mapSkin.txt` over it),
  texts in the game's fonts. The files read: the game's `FrameDef.toc`'s,
  then the `.toc` beside the file that lists it, up to it.
- It follows the unsaved text; what the game would stop at is said.
- The tree has every frame, those hidden at first and those nowhere greyed,
  why in their tooltip. One picked shows its inheritance, size, points and
  the code that reaches it, and is found in the text (the text's cursor
  picks too).
- Dragged, resized by a handle, moved by the arrows (Shift: ten times) or
  given numbers, a frame's own `SetPoint`, `Width`, `Height` change in the
  text (fdf-rs's `edit.rs`), undone as typing is. A frame whose place code
  says is drawn in the middle.
- The models it names are drawn and played as the game does
  (`editor/src/sprites.rs`, `webview/console-models.js`; the rules: UI's
  README, [models in an FDF](../../UI/README.md#reference-models-in-an-fdf-gamedll-126a)).
  One picked says what's played, and why it's black or over the whole
  screen. Grey: a model code says, or one not found.
- Checked against the game's picture and frames of wc3-run's
  `tests/maps/fdf-models.sh` (`frames.test.rs`, env `FDF_MODELS`,
  `FDF_MODELS_TREE`). Not compared with the game's picture: how a backdrop's
  background and edge are tiled, a text's exact place.

## Console

`wc3.console.view`, "Console of the Map's Units", the button over a
`wc3.bni` (`extension/console-view.js`, the Frames view's page,
`editor/src/console.rs`): the game's whole console as a unit of the
project's map has it when the map starts, without the game.

- A unit picked in the bar: its name, life, mana, damage, armor, inventory
  and command card from the map's object data; the building menu and a
  hero's skills opened by a double click on their buttons. A button picked
  shows the object, its tips, its `Buttonpos`, what it lacks; a frame, the
  code that reaches it. Two buttons that want one place are said.
- The project's files saved, it's made anew (unsaved changes of object data
  aren't seen; code, FDF files and TOCs are read as they're typed).
- The portrait plays through its model's camera, in its owner's colour, and
  the clock shows the bar's Time of day, as the game draws both (UI's
  README, [the portrait and the clock](../../UI/README.md#reference-the-portrait-and-the-clock-gamedll-126a)).
- Simple frames are drawn as the game does, all together by their levels and
  layers (`console::levels`; UI's README); two textures over each other of
  one level and layer are said: the game draws either on top.
- A text's width is the game's within 4% (its advances are whole pixels by
  the font's hints), so a line that just fits may break otherwise.

## Frames moved by code

`editor/src/moves.rs`. The bar's "Frames by" picks a function of the
project's `.j` files that places frames (or makes one, in a library run as
the map starts).

- Its calls (`BlzFrameSetPoint`, `BlzFrameSetAbsPoint`,
  `BlzFrameSetAllPoints`, `BlzFrameClearAllPoints`, `BlzFrameSetSize`,
  `BlzFrameSetVisible`, `FrameHold`) are run as far as they're known without
  the game (locals, arrays, loops, constants, the functions it calls; a
  condition or a value that isn't is said, with its line), and the console
  is laid out with them, as the text is typed.
- A frame dragged, resized, moved by the arrows, given numbers, hidden, put
  back changes that text: the numbers of the call that alone says it, else
  calls at the function's end.
- What the game sets again whenever a unit's selected (the command and hero
  buttons, the info panel's icons: their place; those, the item slots, the
  heroes' bars: whether shown) is written with the jvm's `FrameHold`, and
  shown at the game's place without it; for a script without `FrameHold`
  (not jvm) it's said that it may not stay.
- The functions of the project's other files are followed (a private one
  only in its library), with their libraries' constants; a number written
  there isn't changed from here: calls are put in the function shown.
- The game's `common.j` and `Blizzard.j` are read after the project's code
  (`Map::scripts`), so constants and the `...BJ`s are the game's.
- A global or a static field other code sets too is taken as it's declared,
  said so; one declared with no value isn't known then.
- Not compared with the game: which of two frames moved over each other is
  drawn on top.

## Frames made by code

`editor/src/made.rs`; the game's rules: UI's README,
[frames made by code](../../UI/README.md#reference-frames-made-by-code-gamedll-126a-wc3-run).

- What the function makes (`BlzCreateFrame`, `BlzCreateSimpleFrame`,
  `BlzCreateFrameByType`, of the game's FDF files and the TOCs the project's
  code loads by a path written in it) is in the tree and on the screen, as
  it sets them: texts, fonts, textures, models, scale, opacity, colours,
  bars' values, enabled, tooltips (hidden), parents, destroyed, and the
  lights of wc3-run's `FrameSetLight`.
- Moved, the number changed is the one that says it, given to a helper too
  (`Button("x", 0.1, 0.2)`); else calls put where the function last changes
  it, by its variable or its name.
- Nothing made is said, with why (no definition in the TOCs, a simple frame
  by the other native).
- A text area is scrolled by the code (`BlzFrameSetValue` of it) and by the
  wheel over it or its bar pulled or pressed, a slider by its thumb
  (elsewhere it's picked and moved): the view's alone, till the code says
  another.
- Two of one name and context are two frames; `BlzGetFrameByName` gives the
  last there is.

**Asked of a frame** (`moves.frames.rs`: `BlzFrameGetParent`, `GetName`,
`GetWidth`, `GetHeight`, `GetText`, `GetValue`, `GetAlpha`, `GetEnable`,
`IsVisible`): what the code has set, or what its definition says; a frame's
made with it too, by its name or as a child (`BlzFrameGetChild`,
`GetChildrenCount`, the nameless ones the game makes in a control among
them). Of the game's own frames, what they are as a map starts
(`editor/src/game-frames.txt`, read from 1.26a by wc3-run's
`tests/maps/game-frames.sh` and `.py`, then `GAME_FRAMES_RAW=<it> cargo test
games_frames_are_marked -- --ignored`; sizes and texts of the FDF files are
read there, the map's too). Not known:

- what changes with what's picked (the info panel's, the command buttons'
  and the hero bar's shown, enabled, values);
- texts the game's code sets;
- how many are in the GameUI and ConsoleUI (the game adds its own later).

Dialogs (LogDialog, AllianceDialog, EscMenu...) aren't there in the map's
initialization: said.

## Structs

`moves.structs.rs`: as JassHelper makes them: instances, `create` (a child's
by its parent's) and `allocate` with the fields' defaults, static fields and
arrays, `super`, `stub` methods and interfaces' by the instance's struct,
operators, delegates, modules taken in, array structs, `S.m.exists`.

- "Frames by" lists their methods too, and whatever calls a function that
  makes or moves frames (`create` is matched by its name, so one too many
  may be listed).
- A method of an instance is shown with a `this` nothing is known of; a
  module's is shown by the structs' that call it.
- A frame a field has is said by it (`icon.frame`, `this.text`), a private
  one's only in its struct.

## Events and time

**Frames' events** (`moves.events.rs`): the triggers the function makes and
registers (`BlzTriggerRegisterFrameEvent`, actions, conditions,
`BlzGetTriggerFrame`, `...Value`, `...Text`, `BlzFrameClick`) run as its
frames are clicked, turned, typed in.

- With "Play" in the bar the mouse is the player's (it comes to the last
  drawn control: a TEXT hides a button, a BACKDROP doesn't); without it a
  picked frame's panel has its events and buttons that make them.
- What's done is kept as a list (none picked: the panel has it, what each
  ran) and done again after the function at each change of the text, a frame
  known by its name and which of those of the name; "Start over" forgets it.
- What's told runs after what runs now is done, as it comes back in a turn
  in the game.
- A number an event's trigger says is changed where it's written; what it
  says by no number is refused, with the line.
- `GetLocalPlayer` is the player whose console it is.

**Timers** (`moves.timers.rs`): those of 0 fire as the function's done, the
others as the time goes on ("Run timers", or "Next timer" to the next one);
the time is one of the things done, kept and done again as the clicks; 5000
fire at most, said. As 1.26a: of one time in the order they're started, a
timer's triggers before its function; a periodic one of 0 fires each 0.0001;
one let go after a pause fires at what was left, once more after its whole
time, and stops, periodic or not.

**Waits** (`moves.waits.rs`): `TriggerSleepAction`, `PolledWait` stop a
trigger's action where it is (in a loop, an expression, a function it
called), the function shown too, and it goes on as the time does. As 1.26a:

- on at the network's first turn (0.1) after the time; who ran it goes on at
  once (`TriggerExecuteWait` too), the trigger's next action once it's done;
- in a timer's function, a condition, `evaluate` a wait ends it, said
  (`ExecuteFunc` and `execute` can);
- `BlzGetTriggerFrame` and the like tell nothing after it, said.

**Other events** (`moves.told.rs`): keys (Esc, the arrows: pressed with
Play, or by the panel's buttons), chat, a dialog's buttons, a variable set
(its triggers run there, each time it's another and the limit holds), all as
1.26a tells them. Any other (units, regions ...) is made to come by its
button: who it's of isn't known but for the unit it's registered for or the
one selected, its filter isn't asked, a condition not known is taken as true,
said.

**Dialogs** are drawn, the game's own `ScriptDialog.fdf` frames
(`Made::dialog`), their buttons clicked with Play or in the panel. The window
is made with the first message or button, its buttons' frames as it's shown,
all gone as it's hidden, so `BlzGetFrameByName("ScriptDialogButton", 1)` is
the first button of the first one shown. It's as high as its content takes,
in steps of 0.048; a message isn't broken into lines, however long. One's
shown at a time. Not shown: the game greys the rest, and with one player its
time stands till it's closed (here the time goes as you say).

**Hashtables** (`moves.tables.rs`), by `GetHandleId`, `StringHash` and
vJASS's `key`s. As 1.26a: one of each type at a place; a null handle isn't
kept, what was there stays; a handle asked as another type's, or destroyed,
is null; one flushed whole keeps nothing more. Saved where isn't known:
what's there isn't known after, said; what only other code saves is said
too. A handle's number is ours, not the game's (said when it's made text).

## Units, selection, players

**Units** (`moves.units.rs`, what the map says of one: `console.units.rs`):
the map's (`gg_unit_...`) and those of `CreateUnit`, asked their names,
types, life, mana, stats, items, places, owners; groups (of a player, in a
range, selected; in 1.26a's order: heroes first). A unit picked in the list
is selected as the player would (the one before told deselected first), one
the code selects is shown.

- What the code sets of them is followed and the whole console shows it:
  life, mana, owner, place, user data, speed, a hero's level, experience,
  stats, skill points and skills, abilities given and taken, items (made,
  given, dropped, their charges).
- The list has the units made, not the dead, the food and the heroes' bar
  too; with no one selected the console is empty, as the game's.
- As 1.26a counts: a level or a lasting stat adds to the life there is as
  much as to the most it can be, an item or a passing one keeps its part.
- `UnitAddType`, `UnitRemoveType`, `ShowUnit` aren't followed, said.

**Several selected**: twelve at most, by the code (`SelectUnit`, the BJs) or
here: "and with them…" (Shift and a click), a button of the panel (its
kind's turn, then it alone), Tab with Play. No one is selected, as the code
has it, till it or the player does: the bar's unit is only shown till then.
The panel: by `prio`, then by type, those whose turn it is bigger and lit,
each hero apart; the face, the commands, the items are the first's of them.
A selection asked by the code is done and told in a turn; of several only
the player's and passive allies' stay; the dead are let go untold.

**Gold, lumber, food** (`moves.players.rs`): 0 at first (the map's melee
start isn't run), as the code sets them (0 to 1000000); food goes on from
what it's set to as units come and go, red over the cap; upkeep by
`UpkeepUsage` (50, 80); `TriggerRegisterPlayerStateEvent` runs where the
state's set.

## Orders and spells

**Orders** (`moves.orders.rs`, `console.orders.rs`): `Issue...Order`,
`Group...Order`, `GetUnitCurrentOrder`, `PauseUnit`, the three
`..._ISSUED_..._ORDER` events; the card lights what the unit's at. By hand
with Play: the card's buttons (the right one: cast by itself or not), what
one's pointed at asked in the panel (a unit, "x, y"), "right click…". As
1.26a:

- told where it's given, before the native comes back; one with nothing to
  go for is done at once (`GetUnitCurrentOrder` 0), hold stays lit;
- `IssuePointOrder` of "smart" gives false though it's done; a spell for a
  target given with none is taken and does nothing;
- what's turned on or off, `SetUnitPosition` (told as "stop") end what it
  was at;
- needs are asked: mana, cooldown, research (`SetPlayerTechResearched` too),
  targets (`targs`), gold.

What an ability is ordered with no table says: `ability-orders.txt`,
measured (wc3-run's `tests/maps/abilities.py`); the orders' numbers,
`orders.txt`, are Game.dll's.

**Spells** (`moves.spells.rs`): `..._SPELL_CHANNEL`, `CAST`, `EFFECT`,
`FINISH`, `ENDCAST`, `GetSpellAbilityId`, `GetSpellTarget...`; a unit's
death is told too. As 1.26a:

- There and faced (0.03 s and its `turnrate`), CHANNEL and CAST together (in
  the order's native, if it's faced already), EFFECT a casting point later,
  the mana and cooldown after it (a stop in EFFECT doesn't save them);
  FINISH, ENDCAST at the end, the target let go by then (null, 0,0). What's
  done at once has all five in the order.
- Broken off: ENDCAST alone, the target still there, before the new order is
  told; stopped in CHANNEL or CAST itself FINISH comes after it; the target
  dead before the effect: FINISH, ENDCAST, no mana spent.
- An order right after `UnitResetCooldown` still finds the cooldown: the
  reset isn't there yet.
- A paused unit takes only "stop"; let go, its order is given again, told.
- One for a place ordered on a unit is told as an order to a place.
- Channel (`ANcl`): its data says its target, its order, how long it's held;
  "Disable Other Abilities" locks it.

Each ability's own way (`now`, `self`, `quiet`, `+time`) is in
`ability-orders.txt`.

**What a spell does** (`moves.casts.rs`, `console.casts.rs`): by what its
ability works by (`code`) and its data, at its level; so a custom ability
made of one has it too, an item's as well. What isn't followed is noted as
it's cast. As 1.26a:

- At once or as what's thrown comes (`Missilespeed`): damage (spells',
  magic's, by the armor), healing (on one ethereal 1.66 of it), mana burned;
  a wave reaches each as it comes there; a chain goes on each 0.25 s, the
  healing one to the most hurt.
- Left on a unit: one of an ability at a time, its buff (what
  `GetUnitAbilityLevel` answers to), for its `Dur`, a hero `HeroDur`: slower
  (from 150) and quicker (to 400), stunned, held, silenced, an animal (its
  speed), ethereal, safe, unseen till it attacks or casts; damage each
  second, the first at once or a second on. Shadow Strike's slow wears off
  each second, Doom's is till death and makes its demon, one asleep wakes as
  it's hurt.
- Held (Blizzard, Earthquake, Drain Life): over with what's cast.
- Summoned: told (`..._SUMMON`), in front of its caster by the ability's
  area where it's free, or where it's told; it dies as its time's over
  (`UnitApplyTimedLife` too). An infernal lands 1 s after it's told.
- Another shape (Metamorphosis, Chemical Rage, Robo-Goblin): another type
  after `Dur`, for `HeroDur` if it has one; Chemical Rage's EFFECT is told
  again as it's over.
- An ability's order isn't always what `Order` says: the Lava Spawn's is
  `lavamonster`, Inferno's `dreadlordinferno`, Drain Life's `drain`.
- Of two abilities with one order it's the one given last.

The rest of them (`moves.powers.rs`):

- Purged: off with its buffs, then slow, a part less each (`DataA`); one
  summoned is hurt by what dispels. Spell Steal: the buff goes to the nearest
  of the other side. Voodoo takes off what's bad.
- Another's unit is taken (Charm, Possession, Control Magic, of one summoned
  only): not one with a cargo hold (`Abun`). A banshee flies into it,
  stunned, and dies. Dark Conversion makes it a zombie, whose it was still,
  told as summoned to its caster's owner.
- Arrows (`AHfa`, `ANba` ...): one is an attack (its point, its cooldown),
  turned on it's each attack while there's mana. One killed under Black
  Arrow is a minion, told before the death.
- The dead: raised whole, told as summoned; a ghoul eats till it's whole.
- An upgrade's life and mana (`rhpx`, `rhpo`, `rmnx`) is its units' at once,
  as great a part as there was.

The game's dice, each in turn here, noted: where a star or a lightning
falls, where a volcano's rocks, a stampede, locusts strike.

**By themselves** (`moves.autos.rs`). As 1.26a:

- One stunned or asleep is told 851973, as paused; what it was at (a spell
  not yet cast too) is kept, what it's ordered meanwhile is taken untold, the
  last of it; 0.01 s after it's itself again that's ordered, told. Silenced:
  an ability's order isn't taken; an animal attacks and goes. Held: its way
  is over, another is taken and waits. What fights one made ethereal: that
  one's told to stop.
- Cast by itself (Heal, Inner Fire, Bloodlust, Slow, Curse, Faerie Fire,
  Cripple): with nothing to do it looks round as it's made, as it's done, as
  it's hit, else each 3 s; heals whoever's hurt, the rest go on those that
  fight. Which of several isn't known: the nearest here.
- One that can't fight, hit by an attack, runs 300 from it, told 851983 (a
  worker 851986). One unseen attacks no one unless told.
- A phoenix with no life left is told 852482 and its spell's events, an egg
  1 s after; 10 s later itself again. Its egg killed is dead.
- Militia: to the nearest hall, there another type for 45 s; the bell
  (`townbellon`) tells all in its area, the last first. Of several timed
  lives the shortest counts (`BTLF` has a level then).
- The panel's icons: the buffs by their ids, the last first, 8 at most.

## Places and regions

**Places** (`moves.places.rs`): locations, rects, regions, the map's own
`gg_rct_...`, bounds, start locations, `GetLocationZ` by its terrain, and
every `...Loc` native that's followed as its x, y one; a building's rally
point. As 1.26a:

- one removed isn't null, all it's asked is 0; what's made, put or ordered
  at none isn't; a spell's target let go is a place at 0,0, a spell with none
  has null;
- `GroupEnumUnits...Counted` puts in all, whatever it's told;
- a rect has a unit if it has its whole 32 by 32 cell, a region is of such
  cells, all a rect touches; `IsUnitInRange` counts to the unit's edge,
  `GroupEnumUnitsInRange` to its middle.

Blizzard.j's filters are there (`GetUnitsInRectOfPlayer`,
`GetUnitsOfTypeIdAll`). Trigonometry, roots and powers too: a last digit can
differ (the game has its own tables).

**Regions' events** (`moves.regions.rs`): `TriggerRegisterEnterRegion`,
`LeaveRegion` (the BJs and GUI's too), `TriggerRegisterUnitInRange`, as units
walk, are put, made, revived. As 1.26a:

- a unit come to another cell leaves the regions that have the old and not
  the new, then enters those the other way, the region last given cells
  first; the filter's asked in the native itself (no `GetTriggerUnit` yet),
  the triggers run once what runs is done, so the unit may be elsewhere by
  then; `GetTriggerPlayer` is null;
- nothing's told of cells changed under a unit, a death, a removal;
- a unit's range is looked at every 0.125 s from when it's registered, to the
  other's edge; those in it already are told the first time;
- a region made in `globals` crashes the game at `RegionAddRect`: said.

## Items and shops

**Items** (`moves.items.rs`): taken, dropped, given, moved, used, by the code
and the player (with Play: a click on one uses it, a place or a unit asked if
it needs one; a right click takes it up, then a slot, a place, a unit). As
1.26a:

- PICKUP_ITEM and DROP_ITEM are told in the native (as a unit comes there, if
  it walks), the item its by then, its still; one of another's is dropped,
  then taken; one there's no place for stays on the ground.
- Used: an order (852008 and its slot), all five spell events at once,
  USE_ITEM with the charge spent, DROP_ITEM as the last is, then it's gone; a
  town portal is cast its time first. `UnitUseItem` of one for a target is
  true and does nothing; `UnitUseItemPoint` is always false.
- Put down (852001) no order is told, moved to a slot (852002 and it) one is.
- A tome or a rune is taken and dropped, not used: it works with the slots
  full.
- Cooldowns are by group (`cooldownID`), kept for those taken later;
  `UnitResetCooldown` resets only what's held.

What's done: life, mana, stats, levels, experience, gold, lumber; else said.
What each is used with no table says: `item-orders.txt`, measured (wc3-run's
`tests/maps/items.py`).

**Shops** (`moves.shops.rs`, `console.shops.rs`): bought of by the code
(`IssueNeutralImmediateOrder(ById)`, one's own by `IssueImmediateOrderById`;
at a target it's always false) and the player, a click on the goods. As
1.26a, all in the native:

- the order told of the shop, SELL_ITEM or SELL (the trigger player the
  shop's, the item no one's yet, the unit its buyer's already), PICKUP_ITEM;
  not with the slots full, the gold or the food short;
- who buys: of those in range (`Aneu`'s first data) the most to the north,
  not the nearest; one who's come is seen at the shops' next look (each 2 s,
  the first at 2.05 s);
- stock: full from the start, with a `stockStart` one then, one more each
  `stockRegen`; the card shows it;
- `AddItemToStock` and its like work only where there's `Asid` (`Asud` for
  units): a marketplace, not a goblin merchant;
- an item given to a shop with `Apit`: PAWN_ITEM, DROP_ITEM, half its gold
  (`PawnItemRate`);
- `SetUnitOwner` to another: CHANGE_OWNER, what it did over;
- a town portal takes him and his near to the hall's right bottom corner;
  scrolls raise the dead (Animate Dead anyone's, Resurrection his own); with
  none near they aren't used.

## Sight and destructables

**Sight** (`moves.sight.rs`, `console.sight.rs`): `IsVisibleToPlayer`,
`IsFoggedToPlayer`, `IsMaskedToPlayer`, `IsUnitVisible` and its like, fog
modifiers, `SetFogState...`, `FogEnable`, shared vision. Kept only when the
project's code asks of it. As 1.26a:

- Cells of 128, masked, fogged or seen, looked at anew each 0.4 s; the fog's
  state, a modifier as it's made (not as it's started) and a unit made show
  at once.
- A unit sees a circle round its cell, `sight` by day, `nsight` by night,
  changing by 200 a second; a modifier's circle has its radius in whole
  cells, none to the north's last row. The units (not the buildings) of a
  player the map hasn't see 4 cells.
- `IsUnitInvisible` is true of any not seen.
- **In its way** (Game.dll 0x6F409E00, taken cell by cell): a cell's height
  is the highest of its corners' cliff levels, 128 each, or what stands in
  it: a tree's, a gate's, a creeps' building's `occH` over the cliff level at
  its place (that one cell alone, however wide it is). The circle's cells go
  from the middle out, each past two nearer ones: one higher than the unit's
  own level is seen and hides what's past it. The 3×3 round it is always
  seen; who flies sees over all.
- Kept as the game has them: one killed or removed clears its cell for others
  as high there too; a bridge's middle cell stays high after it; at the map's
  edge the middle's cells are taken out of their order.

**Destructables** (`moves.trees.rs`, `console.trees.rs`): those of
`war3map.doo` (`gg_dest_...`, their life) and those the code makes, dead ones
too: put on the grid by their pathing's sides, life and its most, killed,
restored, removed, `TriggerRegisterDeathEvent` (told within the call, once
more as one's removed), `EnumDestructablesInRect` in the game's order, the
occluder's height; hidden they're in sight's way still. One removed takes the
cells it does dead till the time goes on. Their looks aren't drawn.

## How units go

**Ways** (`moves.cells.rs`: the cells and the searches, Game.dll's own read;
`moves.ways.rs`, `console.ground.rs`): units go round `war3map.wpm`'s cells,
the destructables', the buildings' `pathTex`, those who stand. A cell is 32;
a unit takes a square of 1 to 4 a side by its collision (under 16, 32, 48).
As 1.26a:

- First a wide search (0x6F49A640) over free squares of 64 to 512, without
  units, 400 looked at; its points are cells' middles. Then cell by cell
  (0x6F4A3CC0, 700 looked at) to a place some 640 along it; the next part's
  looked for within 0.98 of a cell of this one's end.
- At each turn straight on as far as nothing's between (0x6F49BEE0), looked
  for again from each corner, with those who stand there then.
- What can't be come to: as near as it can, the order's done then. Something
  new across the way: up to it, then another way.
- Made, put (`SetUnitPosition`, summoned) where there's no room
  (0x6F4A3FF0): the first cell with room in rings round it (bottom row to the
  right, up, top row, down), at its middle, as high as the place given (a
  bridge's deck counts); `SetUnitX`, who flies, buildings aren't moved. One
  told to go from inside a tree is put out of it first.
- One follows another to `FollowRange` from side to side.

**Turning** (`moves.turns.rs`, `moves.soft.rs`): a tick (0.03 s, the game's
clock of sums truncated) at a time, in Game.dll's software floats, bit for
bit (now and then, some 327 ticks apart, less later, a tick lasts 0.035 s by
those sums): the velocity kept, its way turned by `turnRate` at most,
standing while it has more than `propWin` to turn; there within 0.49 of a
cell. The body after it by `orientInterp`.

**Those who meet** (`moves.meets.rs`), a tick at a time while any two are
near: each looks at the cells one cell ahead (0x6F49D8D0).

- One who goes is there (0x6F49D770): it waits 5 ticks for it; unless that
  one's the same player's and slower: then that one's told to wait 20, and it
  goes round it. Who waits still turns to where it's told to go.
- One who stands, waits, turns is there: another way's looked for, round all
  who don't go just then (after a long search, 10 ticks between two). Some 8
  such tries without coming to a turn of its way, 2 within 12 cells of the
  end: the order's over there. A wall or a tree it would touch is as one who
  stands.
- Those told last are moved first; those just told, not yet gone, stand for
  the ones before them. Turned over 60 degrees, it turns where it stands.
- A player's searches have 1100 looks in two ticks, who's over waits in line.

**Groups** (`moves.groups.rs`, Game.dll's `CPrCluster`, 0x6F490FC0): the
first 12 of a group told to go to a place. Those within 40 cells of one
another by the way go together, at the slowest's pace, to places in rows by
their types' `formation`; those who belong behind are held till the ones
before them are ahead, 99 ticks at most. On a long way the whole row goes by
its points. They don't see one another as they set off (65 ticks), and wait
for one another when they meet, never go round. A patrol has no formation:
each by itself. `GroupAddUnit`'s order there: heroes first, by type, then as
made.

**Changing how units meet:** check with all of `code-ways`, `code-crowds`,
`code-turns`, `code-formation`, `code-fights`, `code-spells` together: one
alone can be right by what breaks another. To find a difference: the game's
events by wc3-run's `tests/maps/moves-trace.py`, ours printed in the same
form where `moves.meets.rs` searches, waits, tries again; the first tick they
differ at. The units' numbers differ, as each counts them as they come. The
running game's numbers: wc3-run's `WC3RUN_PROBE` (`6f494179:7` for the
turns).

## The camera

`moves.camera.rs`: put, panned, its fields, bounds, setups (`gg_cam_...` of
`war3map.w3c` too), after a unit; where it looks, where it's at. As 1.26a:
places are asked as of the last picture, fields as they're now (angles in
radians, a setup's in degrees); all goes evenly; with no time said 3000 a
second; `SetCameraQuickPosition` moves nothing.

## Life, damage, attacks

**Healing** (`moves.healing.rs`): life and mana come back as the time goes on
("Run timers" runs while there's some to come). As 1.26a:

- all the time, not in steps; by `regenHP` when `regenType` says (night,
  blight: the map's and `SetBlight`'s), `regenMana`, a hero's strength and
  intelligence (0.05 a point; none of it while it's paused; the 0.01 of mana
  most heroes have isn't there), items (two rings add);
- an aura gives a buff of 4 s each 2 s, the first 0.5 s on (its owner has its
  own at once); a fountain's two at a time add up, so it's twice as fast
  after 2.5 s; potions over a while give each second, the last one drunk
  only;
- with 0.405 life or less a unit's dead;
- `TriggerRegisterUnitStateEvent` is told as the limit is come to, in the
  native that does it or by the time, the last registered first; one that
  holds already isn't, EQUAL and NOT_EQUAL never are (said);
- the time of the day goes on too (`SetFloatGameState`, `SuspendTimeOfDay`,
  `SetTimeOfDayScale`), 0 at first.

**Damage** (`moves.fights.rs`, `console.fights.rs`): of the attack's kind by
the armor's (`DamageBonus...`), then, of `DAMAGE_TYPE_NORMAL` alone,
1 / (1 + 0.06 × armor) (a hero's agility, items, upgrades in it); none to one
invulnerable, of magic to one immune. As 1.26a:

- `EVENT_UNIT_DAMAGED` is told in the native with what's done of it, the life
  taken after (of what it is then); 0 or less is told too.
- Killed: the experience (a level told), then its death, its killer said.
- Experience is shared by the player's heroes within 1200, each by its own
  level (`HeroFactorXP` of creeps); none there: by all of them. One removed
  has its part till the turn's over; `SuspendHeroXP`, `SetPlayerHandicapXP`.
- The creeps give a bounty, others as `PLAYER_STATE_GIVES_BOUNTY` says.
- `SetHeroLevel(h, 1)` of a new hero makes it the second level.

**Attacks** (`moves.attacks.rs`):

- In range (from edge to edge) it swings (`..._UNIT_ATTACKED`), hits at its
  damage point or shoots, waits its cooldown (a hero's agility, items);
  stopped before the hit it has none.
- One with nothing to do looks for the nearest (buildings that don't fight
  last), on its way by "attack" or a patrol too; one hit goes for who did it,
  with those of its side within 600; a peon runs; a creep's camp comes with
  it. After, it's back within 50 of where it was; 1000 from there and long
  unhurt it's told to go back (a creep in any case).
- An order to attack one invulnerable is one to its place.
- Mortars hit all round by their areas, their own too. Immolation burns each
  second (a paused one once) for its mana, out with it.
- Dice are the game's: the middle of them here, said.

## Making units and buildings

`moves.making.rs`, `console.making.rs`: units, upgrades, heroes made alive,
buildings made another, seven asked at once. As 1.26a:

- The order's told, then paid, the first starts (`..._START`) if there's food
  for it (else it waits), the next as it's done; a timer due then comes
  before.
- Let go (851976, the last asked): units and upgrades told, then given back,
  a building's price (0.75 of it) back, then told; all of it back as the
  building dies.
- A hero's alive again 3 s after its death's over (`HERO_REVIVABLE`), its
  price and time in fives.
- A building made another is it at once, its greatest life the old till it's
  done; it costs the whole of its price or what's over the old by
  `RelativeUpgradeCost`.
- Built: the price is taken as it's ordered, the place on the grid of 64 and
  free (on blight, if it says so), there with a tenth of its life as the
  worker comes, the rest as it goes on: by a human's beside it (each more 0.6
  as fast, 0.15 of the price), an orc's or elf's in it (an ancient takes it),
  an undead's by itself.
- Mending takes 1.5 of the time, 0.35 of the price, a piece of gold as it's
  begun.
- The panel of a building at work has its queue.

## Not as the game

Differences known and left so (what's planned: [Left](#left)):

- a unit removed is gone at once; there it still answers (its place, its
  regions) till the turn's over;
- `EnumItemsInRect`'s order (few seen);
- where by its building one trained with a rally point comes out (the side
  nearest it here);
- where those a town portal takes or a scroll raises stand (within a cell or
  two);
- the camera's height (the game smooths the ground's);
- the ways are within a cell or so of the game's, the time within 0.4 s (each
  place come to is the same); of the 24 scenes of `code-crowds` 12 are the
  game's all along, 8 more within 3 units; fights' events within half a second (the game
  begins when it picks).

Not known, to be measured if it matters:

- why a peasant killed as the map starts keeps the idle workers' button;
- why a hero with its levels taken keeps the skills' button with no points;
- the order in a group of units selected as they're made (the first few are
  the other way round), and of the map's units and the code's once they've
  moved;
- the order of a neutral camp's units that want one place;
- why the goblin laboratory's Reveal is grey with units near.

## Checks of the Console

Each records the game in wc3-run's `tests/maps/<map>` and is compared by
`console.test.rs` or `made.test.rs` with what the env variable names; without
it the test is skipped. The test's comment has the command
(`tests/maps/fdf-models.sh` or `steps.sh <game> <out> <map>`).

| Map | Env | Topic |
|---|---|---|
| UI's `tests/consoles.sh` | `CONSOLE_GAME_TREES` | 55 consoles and menus |
| UI's `tests/moved.sh` | `CONSOLE_GAME_MOVED` | the same with 89 frames moved by code |
| `code-frames` | `CODE_FRAMES_TREE` | frames made, asked |
| `code-events` | `CODE_EVENTS_TREE` | frames' events |
| `code-timers` | `CODE_TIMERS_TREE` | timers |
| `code-waits` | `CODE_WAITS_TREE` | waits |
| `code-player` | `CODE_PLAYER_TREE` | keys, chat, variables |
| `code-dialog` | `CODE_DIALOG_TREES` | dialogs |
| `code-hashtables` | `CODE_HASHTABLES_TREE` | hashtables |
| `code-units` | `CODE_UNITS_TREE` | what units answer |
| `code-panel` | `CODE_PANEL_TREES` | whole consoles of units changed |
| `code-group` | `CODE_GROUP_TREES` | several selected |
| `code-resources` | `CODE_RESOURCES_TREES` | gold, lumber, food |
| `code-orders` | `CODE_ORDERS_TREES` | orders (what's not compared is named there) |
| `code-spells` | `CODE_SPELLS_TREES` | spells' events |
| `code-casts` | `CODE_CASTS_TREES` | what 60 abilities do |
| `code-powers` | `CODE_POWERS_TREES` | the rest of them |
| `code-buffs` | `CODE_BUFFS_TREES` | units by themselves, buffs |
| `code-places` | `CODE_PLACES_TREES` | locations, rects, regions |
| `code-regions` | `CODE_REGIONS_TREES` | regions' events |
| `code-items` | `CODE_ITEMS_TREES` | items |
| `code-shops` | `CODE_SHOPS_TREES` | shops |
| `code-sight` | `CODE_SIGHT_TREES` | sight, cell by cell; the camera |
| `code-trees` | `CODE_TREES_TREES` | destructables, sight past them |
| `code-ways` | `CODE_WAYS_TREES` | ways |
| `code-turns` | `CODE_TURNS_TREES` | turning, tick by tick |
| `code-crowds` | `CODE_CROWDS_TREES` | those who meet: when and where each ends, none through another; three against three only that they end |
| `code-formation` | `CODE_FORMATION_TREES` | groups, each unit within 12 all along |
| `code-healing` | `CODE_HEALING_TREES` | healing, the time of day |
| `code-damage` | `CODE_DAMAGE_TREES` | damage, experience, bounty |
| `code-fights` | `CODE_FIGHTS_TREES` | attacks: who does what, when |
| `code-making` | `CODE_MAKING_TREES` | training, building, mending |
| `code-queue` | `CODE_QUEUE_TREES` | the queue's panel |

Looser than they were before groups went in formation: `code-spells`' step 2
(whom one waits for in the crowd: a cast 0.97 s later, 1 s allowed),
`code-crowds` (two 31.8 apart in one picture, 30 allowed; the game's nearest
are 35.6).

## Screen Transitions

`wc3.transitions.open` (`extension/transitions.js`, `webview/transitions/`,
`server/src/transitions.rs`): the 501 transitions of wc3-run's
`ScreenTransitionName` native (gl-transitions'), a card each, playing under
the mouse, found by words or a tag. The one picked plays from one picture of
the game to another with its parameters (a slider by its `@range`, a colour,
a texture of the map or the game), and its script in JASS or Zinc is copied
or inserted where the cursor was. What was set is kept between runs.

The list, the shaders (GLSL ES 3.00, drawn by one WebGL 2 context) and the
script are `wc3 transitions`'s, the script MCP's too (`screen_transitions`,
`screen_transition_code`). The crate's version is the one wc3-run has: change
both. Checked: e2e `transitions`.

## An agent's tools by hand

`extension/agent-tools.js`: what an agent does by MCP a person does by a
command, by the same code; `wc3 tool <name>` runs a tool (arguments JSON on
stdin, the answer JSON). Checked: e2e `agent-tools`.

- **Take Code out of Triggers…** (a map's Explorer menu; `wct_extract`):
  which ones is picked, `sources=src` added when there's none.
- **Run a Scenario in the Game** (`game_play`): a `.scenario` file, a lens
  over it; elsewhere a new one with an example; the pictures on a page,
  `.wc3/play/result.md`.
- **Run the Map's Script without the Game…**: `jass_state` of the map built.
- **Set Up AI Agents for Every Folder** (`wc3 install --user`:
  `claude mcp add --scope user`, so an agent has the server where there's no
  project yet; without Claude Code, the command to copy).

## Left

Of the Console, in the order proposed:

1. A building made on another put aside; waygates in the search for a way.
2. Trees: chopped, harmed by units; orders on destructables; what they drop.
3. Fights: missed and critical hits, bounces and lines of missiles, auras on
   attack; sleeping creeps; only those seen attacked (the fog).
4. Abilities: Raise Dead, devouring, spirit link, mana flare, a tornado's
   slow, sentinels, entangled and haunted mines, mana regenerated by
   upgrades, Cluster Rockets' and such ends by their data (seconds measured
   now).
5. Sight: ships' height over the water, forces' shared vision of the map's
   info, the naga's stairs as a slope (one's as high as their `cliffHeight`
   now), detecting in 0.6 s (at once now).
6. The camera: shakes, `SetCameraRotateMode`, cinematic models, turned with
   the unit, a pan's height (`...WithZ`).
7. Small natives: `SetItemTypeSlots`, `SetUnitTypeSlots`, `GetSpellAbility`;
   a click on one of the queue.
8. Four on patrol through one another (scene 16 of `code-formation`): the
   same to tick 205, but for the third, which turns back at about -470, 6
   (tick 199, as many cells looked at, 19): the game's goes, by where it's
   seen at (told each 0.1 s), by about the first cell's middle, 50.5, 64.5,
   ours straight on to the part's end, as nothing's between. Perhaps
   `Path_Visible` sees something in the way there; not checked. Next: a probe
   in it (0x6F49BEE0) at that tick.
