# Running the script ourselves

Two stages (decided 2026-12-02). Stage 1, a VM of ours in wc3-run that
runs the code maps have (JASS, vJASS, Zinc), exists. Stage 2, a language
of our own on the same VM, is only designed. Stage 1 makes all stage 2
needs at run time (VM, natives, callbacks, coroutines, saving,
determinism), proven on existing maps.

Code: the VM is the crate [jass-vm](../../jass-vm/README.md), its compiler
wc3-build's `bytecode`, its host in the game wc3-run's `src/jass`:
[docs/jass-vm.md](../../wc3-run/docs/jass-vm.md) says how it's put in the
game, what it keeps of the game's interpreter and what it doesn't, saves,
the debugger and what checks it. Here: what's decided, and wc3-rs's part.

## The VM: what's decided

- **Our VM instead of the game's** (Rust, in wc3-run): natives called
  directly with the game's signatures, the game's callbacks (`code`:
  timers, actions, filters) sent to it. Faster (our bytecode, registers),
  ours to debug ([Debug the Map](projects.md#debug-the-map)).
- **vJASS and Zinc run as they are**, from the IR: structs real objects,
  direct and dispatched methods, no field arrays, no `TriggerEvaluate`, no
  8190 limit; a struct as an integer still works through its family's
  table (as the AngelScript output). `ExecuteFunc` is the game's, by name.
- **Which VM runs is the map's** (its build's `vm`, into `war3map.bni`
  `[jass] vm`), never the player's: all players must run the same or they
  desync. A map that doesn't say runs on ours; `vm=0` the game's.
- **Saving:** our VM's state (every value, every waiting thread with its
  locals) goes into the save and comes back.
- **Deterministic:** reals as the game computes them (wc3-run's
  softfloat), fixed iteration order, nothing of host time or addresses.
- **Proven by replays:** a game played back by our VM keeps every turn's
  checksum (`WC3RUN_DESYNC`), the game's own `.ai` scripts on it too.
- **A sandbox, memory hacks impossible by construction** (2026-12-02):
  the game's VM lets a map reach any address (return-bug casts, `code` ↔
  integer, bytecode as numbers). Ours: every value its type, no
  conversions beyond the game's natives, bounded arrays, no bytecode or
  addresses nameable. Maps relying on memory-hack natives are to get them
  as wc3-run natives. In the end ours is the sandbox for every map.

## A build for it

- **`[build] script=jvm`**: the map has its program alone
  (`war3map.jvm`), no `war3map.j`: wc3-run gives the game the program's
  declarations ([Outputs](build.md#our-vms-program-jvm)). Built otherwise,
  the map's `war3map.j` is compiled as it loads.
- **jvm's natives declared by none** (`server/src/jvm.rs`): a project
  with a build for jvm has jvm's declarations (types, natives, constants:
  wc3-run's `jvm.j`, the one list of what jvm gives, which wc3-run's test
  holds its natives to; the site's posts only describe it) as one of the
  game's files, written to `.wc3/jvm.j` in its folder (hover, definition),
  those its game's `common.j` has left out.
- Its build puts them first among its code (not when the map's own script
  is kept: that declares its own). Declaring one in the code is a second
  declaration; a build for the game's JASS doesn't know them.

## Stage 2: a language of our own

Not begun: put off until stage 1 runs real maps. Decided so far:

- **C-like declarations** (`int i = 0;`, `int f(int x)`, `var i = 0;`
  where the type is known; not `var i: int`). The parser must know a name
  is a type: the program's types gathered first, bodies after.
- **Strict types, implicit only without loss** (`int` → `real`, `unit` →
  `widget`); lossy by a named function (`trunc`, `round`); checks narrow
  (`if (w is unit u)`); maybe-none is `unit?`, used once checked.
- **No magic access:** no names in strings (`ExecuteFunc("f")`), no
  number-keyed hashtables for objects; functions are values (closures),
  data on an object typed (`map<unit, Data>`).
- **Ownership, simpler than Rust's, no GC:** what must be destroyed
  (timer, group, effect, trigger, location) is owned by one variable,
  destroyed at scope end or when dropped, given by a move; lent (`&`) only
  to parameters, never stored: no lifetimes. What the game kills (units,
  items, destructables) is a reference checked for being alive.
- **Coroutines:** `wait(1.0)`, `await` an event, locals kept; nothing lent
  across a wait; a unit used after a wait must be checked alive again (a
  compile error otherwise).
- **JASS once, then never:** a one-time transpiler of JASS/vJASS/Zinc
  (via the IR) into the language; raw unowned handles (unsafe) for what
  JASS can't tell; rewritten to ownership bit by bit. No output back to
  JASS.
- **Open:** name and extension; methods, interfaces or traits, generics;
  which handle types are owned (`Create*`/`Destroy*`); events and
  triggers as functions and closures.

## Left

- A map trying a memory hack (a function returning another type than
  declared, known patterns) refused at load with what and where: now a
  script we can't compile runs on the game's VM, said in the log.
- Our own host bot (wc3-host): a game whose map asks for wc3-run's
  features takes only clients that have them.
- The language (stage 2).
