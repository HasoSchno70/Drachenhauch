//! Modul `physics3d`: echte 3D-Starrkoerper-Physik via Rapier3D.
//!
//! Im Gegensatz zum `physics`-Modul (reine Kollisions-Helfer + Broadphase) ist
//! dies ein vollwertiger Solver: Schwerkraft, Integration, Kollisionsaufloesung,
//! Restitution/Reibung. Eine `Phys3dWorld` haelt die komplette Rapier-Pipeline;
//! Koerper werden ueber einen stabilen Integer-Index angesprochen (auch nach
//! `remove` bleiben kleinere Indizes gueltig -- Tombstone-Slots).

use rapier3d::prelude::*;

pub struct Phys3dWorld {
    bodies: RigidBodySet,
    colliders: ColliderSet,
    gravity: Vector,
    params: IntegrationParameters,
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: DefaultBroadPhase,
    narrow: NarrowPhase,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    ccd: CCDSolver,
    // Seit rapier 0.36 gibt es weiche Koerper; der Loeser und `remove`
    // wollen ihre Menge sehen, auch wenn Drachenhauch keine anlegt.
    soft_bodies: SoftBodySet,
    /// Koerper, die schlafen gelegt wurden, bevor ihre Kontakte bestanden.
    /// Seit rapier 0.36 weckt JEDER neu beginnende Kontakt ("starts wake
    /// unconditionally") -- ein schlafend angelegter Stapel wachte im ersten
    /// Schritt auf, weil seine Kontakte erst dort entstehen. Nach dem naechsten
    /// Schritt legt `step` sie wieder schlafen; ein echter Anstoss (Impuls,
    /// Tempo, Position, Wecken) nimmt den Koerper vorher aus der Liste.
    schlaf_offen: Vec<RigidBodyHandle>,
    handles: Vec<Option<RigidBodyHandle>>,
}

impl Phys3dWorld {
    pub fn new() -> Self {
        Phys3dWorld {
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            gravity: Vector::new(0.0, -9.81, 0.0),
            params: IntegrationParameters::default(),
            pipeline: PhysicsPipeline::new(),
            islands: IslandManager::new(),
            broad: DefaultBroadPhase::new(),
            narrow: NarrowPhase::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            soft_bodies: SoftBodySet::new(),
            schlaf_offen: Vec::new(),
            handles: Vec::new(),
        }
    }

    pub fn set_gravity(&mut self, x: f32, y: f32, z: f32) {
        self.gravity = Vector::new(x, y, z);
    }

    fn insert_body(&mut self, rb: RigidBody, collider: Collider) -> i64 {
        let h = self.bodies.insert(rb);
        self.colliders.insert_with_parent(collider, h, &mut self.bodies);
        self.handles.push(Some(h));
        (self.handles.len() - 1) as i64
    }

    pub fn add_box(&mut self, x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32,
                   dynamic: bool, bounce: f32) -> i64 {
        let rb = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        }.translation(Vector::new(x, y, z)).build();
        let collider = ColliderBuilder::cuboid(hx.max(0.001), hy.max(0.001), hz.max(0.001))
            .restitution(bounce.clamp(0.0, 1.0))
            .friction(0.6)
            .build();
        self.insert_body(rb, collider)
    }

    pub fn add_sphere(&mut self, x: f32, y: f32, z: f32, r: f32,
                      dynamic: bool, bounce: f32) -> i64 {
        let rb = if dynamic {
            RigidBodyBuilder::dynamic()
        } else {
            RigidBodyBuilder::fixed()
        }.translation(Vector::new(x, y, z)).build();
        let collider = ColliderBuilder::ball(r.max(0.001))
            .restitution(bounce.clamp(0.0, 1.0))
            .friction(0.6)
            .build();
        self.insert_body(rb, collider)
    }

    pub fn step(&mut self, dt: f32) {
        // dt in sinnvollen Grenzen halten (Tunneln/Explosion vermeiden).
        self.params.dt = dt.clamp(0.0001, 0.05);
        self.pipeline.step(
            self.gravity, &self.params, &mut self.islands,
            &mut self.broad, &mut self.narrow,
            &mut self.bodies, &mut self.colliders,
            &mut self.impulse_joints, &mut self.multibody_joints,
            &mut self.soft_bodies, &mut self.ccd, &(), &(),
        );
        for h in std::mem::take(&mut self.schlaf_offen) {
            if let Some(rb) = self.bodies.get_mut(h) {
                if !rb.is_sleeping() { rb.sleep(); }
            }
        }
    }

    /// Ein Anstoss von aussen: der Koerper soll wach bleiben.
    fn angestossen(&mut self, h: RigidBodyHandle) {
        self.schlaf_offen.retain(|x| *x != h);
    }

    fn handle(&self, idx: i64) -> Option<RigidBodyHandle> {
        let i = idx as usize;
        if idx < 0 || i >= self.handles.len() { return None; }
        self.handles[i]
    }

    /// Gibt es den Koerper `idx` (angelegt und nicht entfernt)? Wie
    /// `Phys2dWorld::gibt_es` -- die Befehle pruefen damit vorher.
    pub fn gibt_es(&self, idx: i64) -> bool {
        self.handle(idx).is_some_and(|h| self.bodies.get(h).is_some())
    }

    /// Wurde diese Nummer je vergeben (auch wenn der Koerper inzwischen
    /// entfernt ist)? Trennt „nie angelegt“ von „entfernt“ in der Meldung.
    pub fn je_angelegt(&self, idx: i64) -> bool {
        idx >= 0 && (idx as usize) < self.handles.len()
    }

    /// Position (x,y,z) eines Koerpers, oder (0,0,0) bei ungueltigem Index.
    pub fn pos(&self, idx: i64) -> (f32, f32, f32) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get(h) {
                let t = rb.translation();
                return (t.x, t.y, t.z);
            }
        }
        (0.0, 0.0, 0.0)
    }

    /// Rotations-Quaternion (x,y,z,w) -- frueher i,j,k,w (nalgebra), dieselben Werte.
    pub fn rot(&self, idx: i64) -> (f32, f32, f32, f32) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get(h) {
                let q = rb.rotation();
                return (q.x, q.y, q.z, q.w);
            }
        }
        (0.0, 0.0, 0.0, 1.0)
    }

    pub fn set_vel(&mut self, idx: i64, vx: f32, vy: f32, vz: f32) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get_mut(h) {
                rb.set_linvel(Vector::new(vx, vy, vz), true);
            }
            self.angestossen(h);
        }
    }

    pub fn apply_impulse(&mut self, idx: i64, ix: f32, iy: f32, iz: f32) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get_mut(h) {
                rb.apply_impulse(Vector::new(ix, iy, iz), true);
            }
            self.angestossen(h);
        }
    }

    pub fn set_pos(&mut self, idx: i64, x: f32, y: f32, z: f32) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get_mut(h) {
                rb.set_translation(Vector::new(x, y, z), true);
            }
            self.angestossen(h);
        }
    }

    /// Schlafen legen (TRUE) oder wecken (FALSE). Ein schlafender Koerper
    /// kostet den Loeser nichts, bis ihn ein Stoss, ein neues Tempo oder ein
    /// wacher Koerper beruehrt -- ein frisch aufgebauter Stapel faengt so
    /// nicht mit voller Last an, nur um festzustellen, dass er ruht.
    pub fn sleep(&mut self, idx: i64, schlafen: bool) {
        if let Some(h) = self.handle(idx) {
            if let Some(rb) = self.bodies.get_mut(h) {
                if schlafen { rb.sleep(); } else { rb.wake_up(true); }
            }
            if schlafen {
                if !self.schlaf_offen.contains(&h) { self.schlaf_offen.push(h); }
            } else {
                self.angestossen(h);
            }
        }
    }

    /// Schlaeft der Koerper? (Ungueltiger Index und statische: FALSE.)
    pub fn is_sleeping(&self, idx: i64) -> bool {
        self.handle(idx)
            .and_then(|h| self.bodies.get(h))
            .map(|rb| rb.is_dynamic() && rb.is_sleeping())
            .unwrap_or(false)
    }

    /// Einen Koerper entfernen: doppelt still, eine Nummer, die es in dieser
    /// Welt nie gab, ist `false` (der Befehl meldet sie, die Handle-Regel).
    pub fn remove(&mut self, idx: i64) -> bool {
        let i = idx as usize;
        if idx < 0 || i >= self.handles.len() { return false; }
        if let Some(h) = self.handles[i].take() {
            self.bodies.remove(h, &mut self.islands, &mut self.colliders,
                               &mut self.impulse_joints, &mut self.multibody_joints,
                               &mut self.soft_bodies, true);
        }
        true
    }

    pub fn count(&self) -> i64 {
        self.handles.iter().filter(|h| h.is_some()).count() as i64
    }
}
