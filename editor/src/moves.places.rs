//! Locations, rects and regions, for the Console view, and the map's own:
//! its terrain's height, its regions (`gg_rct_...`), bounds, start
//! locations. As 1.26a has them (wc3-run's `tests/maps/code-places`): of
//! none, of one removed all is 0; one removed isn't null; what's ordered,
//! made or put at none isn't; a rect's sides are put in order; a region is
//! of 32 by 32 cells, all a rect touches.

use super::*;
use crate::console::Map;

/// A region's cell.
const CELL: f64 = 32.0;

type Point = [Option<f64>; 2];

/// A native and what it's given.
type Plain = (String, Vec<Option<Val>>);

#[derive(Debug, Default)]
pub(super) struct Places {
    /// The locations; None: removed. A number not known: None.
    points: Vec<Option<Point>>,
    /// Left, bottom, right, top; None: removed, not known.
    rects: Vec<Option<Option<[f64; 4]>>>,
    /// Their cells; None: not known.
    regions: Vec<Option<HashSet<[i64; 2]>>>,
    /// When each was last given cells, by the count of it.
    given: HashMap<usize, usize>,
    gives: usize,
    /// Those made as the globals are.
    early: HashSet<usize>,
    /// The map's own rects, made as they're asked for.
    own: HashMap<String, usize>,
}

/// What the map says of its places.
#[derive(Debug, Default)]
pub(crate) struct Grounds {
    pub(crate) terrain: Option<w3e_rs::Terrain>,
    pub(crate) pathing: Option<wpm_rs::Pathing>,
    /// By the variable's name.
    pub(crate) rects: HashMap<String, [f64; 4]>,
    /// The camera's: left, bottom, right, top.
    pub(crate) camera: Option<[f64; 4]>,
    pub(crate) starts: Vec<(i64, [f64; 2])>,
    /// Its editor's cameras, by the variable's name: where they look, their
    /// fields.
    pub(crate) cameras: HashMap<String, ([f64; 2], [f64; 7])>,
}

/// How far the camera's bounds are from the playable ones: left, right,
/// top, bottom.
const MARGINS: [f64; 4] = [512.0, 512.0, 256.0, 256.0];
/// How many start locations, players there are.
const STARTS: i64 = 12;

impl Grounds {
    pub(crate) fn read(game: &wc3_server::game::Game, info: Option<&w3i_rs::Info>) -> Grounds {
        let of = |r: &w3r_rs::Region| [r.left, r.bottom, r.right, r.top].map(f64::from);
        let rects = game.read("war3map.w3r").and_then(|(b, _)| w3r_rs::parse(&b).ok());
        let camera = info.map(|i| {
            let side = |k: usize, least: bool| (0..4).map(|c| f64::from(i.camera_bounds[c * 2 + k])).reduce(if least { f64::min } else { f64::max }).unwrap_or(0.0);
            [side(0, true), side(1, true), side(0, false), side(1, false)]
        });
        let cameras = game.read("war3map.w3c").and_then(|(b, _)| w3c_rs::parse_any(&b).ok());
        let fields = |c: &w3c_rs::Camera| [c.distance, c.far_z, c.angle_of_attack, c.field_of_view, c.roll, c.rotation, c.z_offset].map(f64::from);
        Grounds {
            cameras: cameras.iter().flat_map(|c| &c.cameras).map(|c| (format!("gg_cam_{}", c.name.replace(' ', "_")), ([c.target_x, c.target_y].map(f64::from), fields(c)))).collect(),
            terrain: game.read("war3map.w3e").and_then(|(b, _)| w3e_rs::parse(&b).ok()),
            pathing: game.read("war3map.wpm").and_then(|(b, _)| wpm_rs::parse(&b).ok()),
            rects: rects.iter().flat_map(|r| &r.regions).map(|r| (r.variable(), of(r))).collect(),
            camera,
            starts: info.iter().flat_map(|i| &i.players).map(|p| (i64::from(p.number), [p.start_x, p.start_y].map(f64::from))).collect(),
        }
    }

    /// Is the map's own blight there (its nearest point's)?
    pub(crate) fn blighted(&self, at: [f64; 2]) -> bool {
        let point = self.terrain.as_ref().and_then(|t| {
            let [x, y] = [(at[0] - f64::from(t.offset_x), t.width), (at[1] - f64::from(t.offset_y), t.height)].map(|(v, most)| Some((v / 128.0).round() as i64).filter(|n| (0..i64::from(most)).contains(n)));
            Some(t.points.get((y? * i64::from(t.width) + x?) as usize)?.blight(t.flags_version()))
        });
        point.unwrap_or(false)
    }

    fn world(&self) -> Option<[f64; 4]> {
        let t = self.terrain.as_ref()?;
        let (x, y) = (f64::from(t.offset_x), f64::from(t.offset_y));
        Some([x, y, x + 128.0 * f64::from(t.width - 1), y + 128.0 * f64::from(t.height - 1)])
    }
}

fn ordered([a, b, c, d]: [f64; 4]) -> [f64; 4] {
    [a.min(c), b.min(d), a.max(c), b.max(d)].map(|v| f64::from(v as f32))
}

pub(super) fn cell(x: f64, y: f64) -> [i64; 2] {
    [x, y].map(|v| (v / CELL).floor() as i64)
}

/// Has a rect what stands there, for a group: its whole cell.
pub(super) fn within(r: [f64; 4], at: [f64; 2]) -> bool {
    (0..2).all(|k| {
        let c = (at[k] / CELL).floor() * CELL;
        r[k] < c && r[k + 2] >= c + CELL
    })
}

impl Places {
    pub(super) fn regions_made(&self) -> usize {
        self.regions.len()
    }

    /// Those made since are made as the globals are.
    pub(super) fn too_early(&mut self, since: usize) {
        self.early.extend(since..self.regions.len());
    }

    /// The regions that have one cell and not another, the last given
    /// cells first.
    pub(super) fn regions_at(&self, at: [i64; 2], not: Option<[i64; 2]>) -> Vec<usize> {
        let has = |r: &HashSet<[i64; 2]>| r.contains(&at) && not.is_none_or(|n| !r.contains(&n));
        let mut out: Vec<usize> = (0..self.regions.len()).filter(|i| self.regions[*i].as_ref().is_some_and(has)).collect();
        out.sort_by_key(|i| std::cmp::Reverse(self.given.get(i)));
        out
    }
}

impl Run<'_> {
    pub(super) fn location(&mut self, at: Point) -> Val {
        // (The game's reals.)
        self.places.points.push(Some(at.map(|v| v.map(|v| f64::from(v as f32)))));
        Val::Location(self.places.points.len() - 1)
    }

    fn rect(&mut self, r: Option<[f64; 4]>) -> Val {
        self.places.rects.push(Some(r.map(ordered)));
        Val::Rect(self.places.rects.len() - 1)
    }

    /// A location, a rect removed: kept in a hashtable, it's null.
    pub(super) fn place_gone(&self, v: &Val) -> bool {
        match v {
            Val::Location(l) => self.places.points[*l].is_none(),
            Val::Rect(r) => self.places.rects[*r].is_none(),
            _ => false,
        }
    }

    /// A rect's sides; None: not known (none's, a removed one's are 0).
    pub(super) fn sides(&self, v: Option<&Option<Val>>) -> Option<[f64; 4]> {
        match v? {
            Some(Val::Rect(r)) => self.places.rects[*r].unwrap_or(Some([0.0; 4])),
            Some(Val::Null) => Some([0.0; 4]),
            _ => None,
        }
    }

    /// A rect of the map's: a region of its editor's, its bounds as
    /// Blizzard.j keeps them.
    pub(super) fn own_rect(&mut self, name: &str) -> Option<Val> {
        if let Some(r) = self.places.own.get(name) {
            return Some(Val::Rect(*r));
        }
        let ground = &self.defs.map()?.grounds;
        let sides = match name {
            "bj_mapInitialCameraBounds" => ground.camera?,
            "bj_mapInitialPlayableArea" => {
                let [l, b, r, t] = ground.camera?;
                [l - MARGINS[0], b - MARGINS[3], r + MARGINS[1], t + MARGINS[2]]
            }
            _ => *ground.rects.get(name)?,
        };
        let v = self.rect(Some(sides));
        if let Val::Rect(r) = v {
            self.places.own.insert(name.into(), r);
        }
        Some(v)
    }

    /// Where one put there is: in the map's last pathing cell, put past it.
    pub(super) fn in_map(&self, p: [f64; 2]) -> [f64; 2] {
        let Some(w) = self.defs.map().and_then(|m| m.grounds.world()) else { return p };
        std::array::from_fn(|i| p[i].min(w[i + 2] - 32.0).max(w[i] + 32.0))
    }

    /// The nearest place there one can go to: not the map's last cells.
    pub(super) fn on_map(&self, p: [f64; 2]) -> [f64; 2] {
        let Some(w) = self.defs.map().and_then(|m| m.grounds.world()) else { return p };
        std::array::from_fn(|i| p[i].min(w[i + 2] - 128.0).max(w[i] + 128.0))
    }

    /// A native given a location as its `...XY` one, with its numbers;
    /// what one of no location gives.
    pub(super) fn by_numbers(&mut self, name: &str, v: &[Option<Val>]) -> Option<Result<Plain, Option<Val>>> {
        // (How many at most is asked in vain: 1.26a puts in all.)
        if let Some(plain) = name.strip_suffix("Counted").filter(|n| n.starts_with("GroupEnumUnits")) {
            let v = v[..v.len().saturating_sub(1)].to_vec();
            return self.by_numbers(plain, &v).or_else(|| Some(Ok((plain.into(), v))));
        }
        let (plain, at) = match name {
            "GroupEnumUnitsInRangeOfLoc" => ("GroupEnumUnitsInRange", 1),
            "GroupPointOrderLoc" => ("GroupPointOrder", 2),
            "GroupPointOrderByIdLoc" => ("GroupPointOrderById", 2),
            "IssuePointOrderLoc" => ("IssuePointOrder", 2),
            "IssuePointOrderByIdLoc" => ("IssuePointOrderById", 2),
            "MoveRectToLoc" => ("MoveRectTo", 1),
            "RegionAddCellAtLoc" => ("RegionAddCell", 1),
            "RegionClearCellAtLoc" => ("RegionClearCell", 1),
            "IsLocationInRegion" => ("IsPointInRegion", 1),
            "CreateUnitAtLoc" => ("CreateUnit", 2),
            "SetUnitPositionLoc" => ("SetUnitPosition", 1),
            "ReviveHeroLoc" => ("ReviveHero", 1),
            "IsUnitInRangeLoc" => ("IsUnitInRangeXY", 1),
            "IsLocationVisibleToPlayer" => ("IsVisibleToPlayer", 0),
            "IsLocationFoggedToPlayer" => ("IsFoggedToPlayer", 0),
            "IsLocationMaskedToPlayer" => ("IsMaskedToPlayer", 0),
            "SetFogStateRadiusLoc" => ("SetFogStateRadius", 2),
            "CreateFogModifierRadiusLoc" => ("CreateFogModifierRadius", 2),
            _ => return None,
        };
        let point = match v.get(at)? {
            Some(Val::Location(l)) => self.places.points[*l],
            Some(Val::Null) => None,
            _ => Some([None; 2]),
        };
        let Some(point) = point else {
            return Some(Err(match plain {
                "CreateUnit" | "CreateFogModifierRadius" => Some(Val::Null),
                "GroupEnumUnitsInRange" => {
                    self.group_cleared(v.first());
                    None
                }
                _ if plain.contains("Order") || plain.starts_with("Is") || plain == "ReviveHero" => Some(Val::Bool(false)),
                _ => None,
            }));
        };
        let mut v = v.to_vec();
        v.splice(at..=at, point.map(|p| p.map(Val::Real)));
        Some(Ok((plain.into(), v)))
    }

    /// A native of these; None: it's none.
    pub(super) fn ground(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        let first = v.first().cloned().flatten();
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let int = |i: usize| if let Some(Some(Val::Int(n))) = v.get(i) { Some(*n) } else { None };
        let four = |at: usize| Some([real(at)?, real(at + 1)?, real(at + 2)?, real(at + 3)?]);
        let map = self.defs.map();
        let grounds = || map.map(|m| &m.grounds);
        Some(match name {
            "Location" => Some(self.location([real(0), real(1)])),
            "RemoveLocation" | "MoveLocation" => {
                if let Some(Val::Location(l)) = first {
                    let at = &mut self.places.points[l];
                    *at = at.filter(|_| name == "MoveLocation").map(|_| [real(1), real(2)].map(|v| v.map(|v| f64::from(v as f32))));
                }
                None
            }
            "GetLocationX" | "GetLocationY" | "GetLocationZ" => {
                let at = match first? {
                    Val::Location(l) => self.places.points[l],
                    Val::Null => None,
                    _ => return Some(None),
                };
                match (at, name) {
                    (None, _) => Some(Val::Real(0.0)),
                    (Some(at), "GetLocationX") => at[0].map(Val::Real),
                    (Some(at), "GetLocationY") => at[1].map(Val::Real),
                    // (Out of the map 0.)
                    (Some([x, y]), _) => {
                        let z = grounds()?.terrain.as_ref()?.ground_z(x? as f32, y? as f32);
                        Some(Val::Real(z.map_or(0.0, f64::from)))
                    }
                }
            }
            "GetStartLocationLoc" | "GetStartLocationX" | "GetStartLocationY" => {
                let i = int(0)?;
                let at = grounds()?.starts.iter().find(|s| s.0 == i).map_or([0.0; 2], |s| s.1);
                match name {
                    "GetStartLocationLoc" if !(0..STARTS).contains(&i) => Some(Val::Null),
                    "GetStartLocationLoc" => Some(self.location(at.map(Some))),
                    _ => Some(Val::Real(at[usize::from(name == "GetStartLocationY")])),
                }
            }
            "GetPlayerStartLocation" => if let Some(Val::Player(p)) = first { Some(Val::Int(p)) } else { None },
            "GetUnitLoc" => match first? {
                Val::Unit(u) if !self.units.all[u].gone => {
                    let at = self.units.all[u].at;
                    Some(self.location(at.map(Some)))
                }
                Val::Unit(_) | Val::Null => Some(Val::Null),
                _ => None,
            },
            "Rect" => {
                let r = four(0);
                Some(self.rect(r))
            }
            "RectFromLoc" | "SetRectFromLoc" => {
                let from = usize::from(name == "SetRectFromLoc");
                let at = |i: usize| match v.get(i) {
                    Some(Some(Val::Location(l))) => self.places.points[*l].map(|p| p[0].zip(p[1])),
                    Some(Some(Val::Null)) => None,
                    _ => Some(None),
                };
                let (Some(a), Some(b)) = (at(from), at(from + 1)) else { return Some((from == 0).then_some(Val::Null)) };
                let r = a.zip(b).map(|(a, b)| [a.0, a.1, b.0, b.1]);
                if from == 0 {
                    return Some(Some(self.rect(r)));
                }
                self.set_rect(first, r);
                None
            }
            "SetRect" => {
                self.set_rect(first, four(1));
                None
            }
            "MoveRectTo" => {
                let was = self.sides(v.first());
                let to = real(1).zip(real(2));
                self.set_rect(first, was.zip(to).map(|([l, b, r, t], (x, y))| {
                    let half = [(r - l) / 2.0, (t - b) / 2.0];
                    [x - half[0], y - half[1], x + half[0], y + half[1]]
                }));
                None
            }
            "RemoveRect" => {
                if let Some(Val::Rect(r)) = first {
                    self.places.rects[r] = None;
                }
                None
            }
            "GetRectMinX" | "GetRectMinY" | "GetRectMaxX" | "GetRectMaxY" | "GetRectCenterX" | "GetRectCenterY" => {
                let r = self.sides(v.first())?;
                let k = usize::from(name.ends_with('Y'));
                Some(Val::Real(if name.contains("Min") {
                    r[k]
                } else if name.contains("Max") {
                    r[k + 2]
                } else {
                    (r[k] + r[k + 2]) / 2.0
                }))
            }
            "GetWorldBounds" => {
                let r = grounds().and_then(Grounds::world);
                Some(self.rect(r))
            }
            "GetCameraMargin" => MARGINS.get(int(0)? as usize).map(|m| Val::Real(*m)),
            "GetCameraBoundMinX" | "GetCameraBoundMinY" | "GetCameraBoundMaxX" | "GetCameraBoundMaxY" => {
                let k = usize::from(name.ends_with('Y')) + if name.contains("Max") { 2 } else { 0 };
                self.camera.bounds.or(grounds()?.camera).map(|c| Val::Real(c[k]))
            }
            "CreateRegion" => {
                self.places.regions.push(Some(HashSet::new()));
                Some(Val::Region(self.places.regions.len() - 1))
            }
            "RegionAddRect" | "RegionClearRect" | "RegionAddCell" | "RegionClearCell" | "RemoveRegion" => {
                let Some(Val::Region(g)) = first else { return Some(None) };
                if name == "RegionAddRect" && self.places.early.contains(&g) {
                    self.note(line, "its region is made in globals: 1.26a crashes here (make it in a function)");
                }
                if name.contains("Add") {
                    self.places.gives += 1;
                    self.places.given.insert(g, self.places.gives);
                }
                let cells: Option<Vec<[i64; 2]>> = match name {
                    _ if name.ends_with("Cell") => real(1).zip(real(2)).map(|(x, y)| vec![cell(x, y)]),
                    "RemoveRegion" => None,
                    _ if matches!(v.get(1), Some(Some(Val::Null))) => Some(Vec::new()),
                    _ => self.sides(v.get(1)).map(|r| {
                        // (Not past the world there is.)
                        let r = grounds().and_then(Grounds::world).map_or(r, |w| [r[0].max(w[0]), r[1].max(w[1]), r[2].min(w[2]), r[3].min(w[3])]);
                        let ([l, b], [r, t]) = (cell(r[0], r[1]), cell(r[2], r[3]));
                        (b..=t).flat_map(|y| (l..=r).map(move |x| [x, y])).collect()
                    }),
                };
                let region = &mut self.places.regions[g];
                match (region.as_mut(), cells) {
                    _ if name == "RemoveRegion" => *region = Some(HashSet::new()),
                    (Some(has), Some(cells)) if name.contains("Add") => has.extend(cells),
                    (Some(has), Some(cells)) => cells.iter().for_each(|c| _ = has.remove(c)),
                    _ => {
                        *region = None;
                        self.note(line, "which place isn't known without the game: nor what the region has after");
                    }
                }
                None
            }
            "IsPointInRegion" | "IsUnitInRegion" => {
                let at = match v.get(1)? {
                    Some(Val::Unit(u)) if !self.units.all[*u].gone => Some(self.units.all[*u].at),
                    Some(Val::Unit(_) | Val::Null) => return Some(Some(Val::Bool(false))),
                    _ => real(1).zip(real(2)).map(|(x, y)| [x, y]),
                };
                match first? {
                    Val::Region(g) => self.places.regions[g].as_ref().zip(at).map(|(has, [x, y])| Val::Bool(has.contains(&cell(x, y)))),
                    Val::Null => Some(Val::Bool(false)),
                    _ => None,
                }
            }
            // (By the unit's edge.)
            "IsUnitInRangeXY" => {
                let u = match first? {
                    Val::Unit(u) if !self.units.all[u].gone => &self.units.all[u],
                    Val::Unit(_) | Val::Null => return Some(Some(Val::Bool(false))),
                    _ => return Some(None),
                };
                let ([x, y, r], map) = ([real(1)?, real(2)?, real(3)?], self.defs.map()?);
                Some(Val::Bool((u.at[0] - x).hypot(u.at[1] - y) - map.collision(u) <= r))
            }
            "GetUnitRallyPoint" | "GetUnitRallyUnit" => match first? {
                Val::Unit(u) => self.rally(u, name == "GetUnitRallyUnit"),
                Val::Null => Some(Val::Null),
                _ => None,
            },
            _ => return None,
        })
    }

    fn set_rect(&mut self, of: Option<Val>, to: Option<[f64; 4]>) {
        if let Some(Val::Rect(r)) = of
            && let Some(r) = &mut self.places.rects[r]
        {
            *r = to.map(ordered);
        }
    }

    /// Where a building's units go as they're made: itself, till it's
    /// told; of another unit none.
    fn rally(&mut self, u: usize, unit: bool) -> Option<Val> {
        let map: &Map = self.defs.map()?;
        let me = &self.units.all[u];
        if me.gone || !map.rallies(me) {
            return Some(Val::Null);
        }
        let to = self.orders.rallied(u);
        Some(match (to, unit) {
            (None, true) => Val::Unit(u),
            (None, false) => Val::Null,
            (Some(Err(w)), true) => Val::Unit(w),
            (Some(Ok(_)), true) => Val::Null,
            (Some(Err(w)), false) => {
                let at = self.units.all[w].at;
                self.location(at.map(Some))
            }
            (Some(Ok(at)), false) => self.location(at.map(Some)),
        })
    }
}
