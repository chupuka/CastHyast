use egui::{Context, Id};

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
}

impl Spring {
    pub fn new(pos: f32) -> Self {
        Self {
            pos,
            vel: 0.0,
            target: pos,
        }
    }

    pub fn step(&mut self, dt: f32, stiffness: f32, damping: f32) {
        let force = (self.target - self.pos) * stiffness;
        self.vel = (self.vel + force * dt) * (-damping * dt).exp();
        self.pos += self.vel * dt;
    }

    pub fn impulse(&mut self, impulse: f32) {
        self.vel += impulse;
    }

    pub fn settled(&self, pos_eps: f32, vel_eps: f32) -> bool {
        (self.target - self.pos).abs() <= pos_eps && self.vel.abs() <= vel_eps
    }
}

pub fn spring_value(
    context: &Context,
    id: Id,
    target: f32,
    dt: f32,
    stiffness: f32,
    damping: f32,
    pos_eps: f32,
    vel_eps: f32,
) -> (f32, bool) {
    context.data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(id, || Spring::new(target));
        spring.target = target;
        spring.step(dt, stiffness, damping);
        (spring.pos, !spring.settled(pos_eps, vel_eps))
    })
}
