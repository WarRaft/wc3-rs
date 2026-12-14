//! The player's camera, for the Console view. As 1.26a has it (wc3-run's
//! `tests/maps/code-sight`): put or panned, where it looks and where it's
//! at are asked as of the last picture, its fields as they're now; panned,
//! a field changed in a time, it goes there evenly; within its bounds.
//! `GetCameraField`'s angles are in radians, a setup's in degrees.

use super::*;

/// How fast it's panned with no time said, a second.
const FAST: f64 = 3000.0;
/// `CAMERA_FIELD_...`: how far, how far it sees, its angle to the ground,
/// its width, its roll, its turn, over the ground.
const OWN: [f64; 7] = [1650.0, 5000.0, 304.0, 70.0, 0.0, 90.0, 0.0];
const OVER: usize = 6;

/// What goes evenly from one to another.
#[derive(Debug, Clone, Copy, Default)]
struct Glide {
    from: f64,
    to: f64,
    since: f64,
    over: f64,
}

impl Glide {
    fn at(v: f64) -> Glide {
        Glide { from: v, to: v, ..Glide::default() }
    }

    fn now(&self, clock: f64) -> f64 {
        if self.over <= 0.0 || clock >= self.since + self.over { self.to } else { self.from + (self.to - self.from) * (clock - self.since) / self.over }
    }

    fn go(&mut self, to: f64, over: f64, clock: f64) {
        *self = Glide { from: self.now(clock), to, since: clock, over };
    }
}

#[derive(Debug, Clone, Copy)]
struct View {
    at: [Glide; 2],
    fields: [Glide; 7],
    /// The unit it goes with, how far by it.
    with: Option<(usize, [f64; 2])>,
}

#[derive(Debug, Clone)]
struct Setup {
    at: [f64; 2],
    time: f64,
    /// Each with its time.
    fields: [[f64; 2]; 7],
}

#[derive(Debug, Default)]
pub(super) struct Camera {
    view: Option<View>,
    /// As it was before what's changed now, when that was.
    before: Option<(f64, View)>,
    pub(super) bounds: Option<[f64; 4]>,
    setups: Vec<Setup>,
    /// The map's own, made as they're asked for.
    own: HashMap<String, usize>,
}

impl Run<'_> {
    fn view(&self) -> View {
        self.camera.view.unwrap_or_else(|| {
            let start = self.defs.viewer().zip(self.defs.map()).and_then(|(p, m)| m.grounds.starts.iter().find(|s| s.0 == p)).map_or([0.0; 2], |s| s.1);
            View { at: start.map(Glide::at), fields: OWN.map(Glide::at), with: None }
        })
    }

    /// Where a view looks, in its bounds.
    fn looks_to(&self, v: &View) -> [f64; 2] {
        let clock = self.timers.clock;
        let at = match v.with {
            Some((u, by)) => std::array::from_fn(|i| self.units.all[u].at[i] + by[i]),
            None => v.at.map(|g| g.now(clock)),
        };
        match self.camera.bounds.or_else(|| self.defs.map()?.grounds.camera) {
            Some(b) => std::array::from_fn(|i| at[i].min(b[i + 2]).max(b[i])),
            None => at,
        }
    }

    /// To be changed: from where it is.
    fn changed_view(&mut self) -> View {
        let (clock, view) = (self.timers.clock, self.view());
        if self.camera.before.is_none_or(|b| b.0 < clock) {
            self.camera.before = Some((clock, view));
        }
        view
    }

    fn pans(&mut self, to: [f64; 2], over: Option<f64>) {
        let (clock, mut v) = (self.timers.clock, self.changed_view());
        let from = self.looks_to(&v);
        let over = over.unwrap_or_else(|| (to[0] - from[0]).hypot(to[1] - from[1]) / FAST);
        v.with = None;
        v.at = std::array::from_fn(|i| Glide { from: from[i], to: to[i], since: clock, over });
        self.camera.view = Some(v);
    }

    fn fields(&mut self, all: impl IntoIterator<Item = (usize, f64, f64)>) {
        let (clock, mut v) = (self.timers.clock, self.changed_view());
        for (i, to, over) in all {
            v.fields[i].go(to, over, clock);
        }
        self.camera.view = Some(v);
    }

    /// Where it looks, where it's at, as of the last picture.
    fn pictured(&self) -> [[f64; 3]; 2] {
        let clock = self.timers.clock;
        let v = self.camera.before.filter(|b| b.0 >= clock).map_or_else(|| self.view(), |b| b.1);
        let f = v.fields.map(|g| g.now(clock));
        let at = self.looks_to(&v);
        let ground = self.defs.map().and_then(|m| m.grounds.terrain.as_ref()?.ground_z(at[0] as f32, at[1] as f32)).map_or(0.0, f64::from);
        let to = [at[0], at[1], ground + f[OVER]];
        let (up, turn) = (f[2].to_radians(), f[5].to_radians());
        [to, [to[0] - f[0] * up.cos() * turn.cos(), to[1] - f[0] * up.cos() * turn.sin(), to[2] - f[0] * up.sin()]]
    }

    /// A camera's variable World Editor makes.
    pub(super) fn own_camera(&mut self, name: &str) -> Option<Val> {
        if let Some(c) = self.camera.own.get(name) {
            return Some(Val::Camera(*c));
        }
        let (at, fields) = *self.defs.map()?.grounds.cameras.get(name)?;
        self.camera.setups.push(Setup { at, time: 0.0, fields: fields.map(|f| [f, 0.0]) });
        self.camera.own.insert(name.into(), self.camera.setups.len() - 1);
        Some(Val::Camera(self.camera.setups.len() - 1))
    }

    /// A native of these; None: it's none.
    pub(super) fn cameras(&mut self, name: &str, v: &[Option<Val>], line: usize) -> Option<Option<Val>> {
        if !name.contains("Camera") {
            return None;
        }
        let real = |i: usize| v.get(i).and_then(|v| v.as_ref()?.real());
        let on = |i: usize| matches!(v.get(i), Some(Some(Val::Bool(true))));
        let field = |i: usize| if let Some(Some(Val::Const(f))) = v.get(i) { usize::try_from(*f).ok().filter(|f| *f < OWN.len()) } else { None };
        let setup = || if let Some(Some(Val::Camera(c))) = v.first() { Some(*c) } else { None };
        let clock = self.timers.clock;
        let height = match name {
            "PanCameraToWithZ" | "PanCameraToTimedWithZ" => real(2),
            "CameraSetupApplyWithZ" | "CameraSetupApplyForceDurationWithZ" => real(1),
            _ => None,
        };
        if height.is_some_and(|z| z != 0.0) {
            self.note(line, "the camera's height as it's panned isn't followed here");
        }
        Some(match name {
            "ConvertCameraField" => if let Some(Some(Val::Int(i))) = v.first() { Some(Val::Const(*i)) } else { None },
            "SetCameraPosition" => {
                self.pans([real(0)?, real(1)?], Some(0.0));
                None
            }
            // (Only where the space bar takes to.)
            "SetCameraQuickPosition" => None,
            "PanCameraTo" | "PanCameraToWithZ" => {
                self.pans([real(0)?, real(1)?], None);
                None
            }
            "PanCameraToTimed" => {
                self.pans([real(0)?, real(1)?], Some(real(2)?));
                None
            }
            "PanCameraToTimedWithZ" => {
                self.pans([real(0)?, real(1)?], Some(real(3)?));
                None
            }
            "StopCamera" => {
                let mut now = self.changed_view();
                now.at = self.looks_to(&now).map(Glide::at);
                now.fields = now.fields.map(|g| Glide::at(g.now(clock)));
                self.camera.view = Some(now);
                None
            }
            "ResetToGameCamera" => {
                let over = real(0)?;
                let mut now = self.changed_view();
                if now.with.take().is_some() {
                    now.at = self.looks_to(&self.view()).map(Glide::at);
                }
                self.camera.view = Some(now);
                self.fields(OWN.into_iter().enumerate().map(|(i, f)| (i, f, over)));
                None
            }
            "SetCameraField" => {
                self.fields([(field(0)?, real(1)?, real(2)?)]);
                None
            }
            "AdjustCameraField" => {
                let i = field(0)?;
                let now = self.view().fields[i].now(clock);
                self.fields([(i, now + real(1)?, real(2)?)]);
                None
            }
            "SetCameraBounds" => {
                let at = |from: usize, most: bool| (0..4).map(|i| real(from + i * 2)).reduce(|a, b| a.zip(b).map(|(a, b)| if most { a.max(b) } else { a.min(b) })).flatten();
                self.camera.bounds = Some([at(0, false)?, at(1, false)?, at(0, true)?, at(1, true)?]);
                None
            }
            "SetCameraTargetController" => {
                let mut now = self.changed_view();
                now.at = self.looks_to(&now).map(Glide::at);
                now.with = if let Some(Some(Val::Unit(u))) = v.first() { Some((*u, [real(1)?, real(2)?])) } else { None };
                self.camera.view = Some(now);
                if on(3) {
                    self.note(line, "the camera isn't turned with the unit here");
                }
                None
            }
            "GetCameraField" => {
                let i = field(0)?;
                let now = self.view().fields[i].now(clock);
                Some(Val::Real(if matches!(i, 2..=5) { now.to_radians() } else { now }))
            }
            "GetCameraTargetPositionX" | "GetCameraTargetPositionY" | "GetCameraTargetPositionZ" | "GetCameraEyePositionX" | "GetCameraEyePositionY" | "GetCameraEyePositionZ" => {
                let of = self.pictured()[usize::from(name.contains("Eye"))];
                Some(Val::Real(of[if name.ends_with('X') { 0 } else if name.ends_with('Y') { 1 } else { 2 }]))
            }
            "GetCameraTargetPositionLoc" | "GetCameraEyePositionLoc" => {
                let [x, y, _] = self.pictured()[usize::from(name.contains("Eye"))];
                Some(self.location([Some(x), Some(y)]))
            }
            "CreateCameraSetup" => {
                self.camera.setups.push(Setup { at: [0.0; 2], time: 0.0, fields: OWN.map(|f| [f, 0.0]) });
                Some(Val::Camera(self.camera.setups.len() - 1))
            }
            "CameraSetupSetField" => {
                let (c, i) = (setup()?, field(1)?);
                self.camera.setups[c].fields[i] = [real(2)?, real(3)?];
                None
            }
            "CameraSetupGetField" => {
                let (c, i) = (setup()?, field(1)?);
                Some(Val::Real(self.camera.setups[c].fields[i][0]))
            }
            "CameraSetupSetDestPosition" => {
                let c = setup()?;
                let s = &mut self.camera.setups[c];
                (s.at, s.time) = ([real(1)?, real(2)?], real(3)?);
                None
            }
            "CameraSetupGetDestPositionX" | "CameraSetupGetDestPositionY" => Some(Val::Real(self.camera.setups[setup()?].at[usize::from(name.ends_with('Y'))])),
            "CameraSetupGetDestPositionLoc" => {
                let at = self.camera.setups[setup()?].at;
                Some(self.location(at.map(Some)))
            }
            "CameraSetupApply" | "CameraSetupApplyWithZ" | "CameraSetupApplyForceDuration" | "CameraSetupApplyForceDurationWithZ" => {
                let s = self.camera.setups[setup()?].clone();
                let forced = match name {
                    "CameraSetupApplyForceDuration" | "CameraSetupApplyForceDurationWithZ" => Some(real(2)?),
                    _ => None,
                };
                if name.ends_with("WithZ") || on(1) {
                    self.pans(s.at, if name == "CameraSetupApply" && !on(2) { None } else { Some(forced.unwrap_or(s.time)) });
                }
                self.fields(s.fields.into_iter().enumerate().map(|(i, [f, over])| (i, f, forced.unwrap_or(over))));
                None
            }
            _ if name.starts_with("SetCinematic") || name.contains("Noise") || matches!(name, "SetCameraRotateMode" | "SetCameraOrientController" | "CameraSetSmoothingFactor") => {
                self.note(line, &format!("{name} isn't followed here: the camera stays as it was"));
                None
            }
            _ => return None,
        })
    }
}
