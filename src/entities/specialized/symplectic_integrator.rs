use crate::{DcpError, Result as DcpResult};

pub trait Acceleration {
    fn accelerate(&self, step: i32, dimension: usize, positions: &[f64]) -> f64;
}

impl<F> Acceleration for F
where
    F: Fn(i32, usize, &[f64]) -> f64,
{
    fn accelerate(&self, step: i32, dimension: usize, positions: &[f64]) -> f64 {
        self(step, dimension, positions)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Result {
    positions: Vec<f64>,
    velocities: Vec<f64>,
    initial_energy: f64,
    final_energy: f64,
    initial_momentum: f64,
    final_momentum: f64,
}

impl Result {
    pub fn positions(&self) -> Vec<f64> {
        self.positions.clone()
    }

    pub fn velocities(&self) -> Vec<f64> {
        self.velocities.clone()
    }

    pub fn initial_energy(&self) -> f64 {
        self.initial_energy
    }

    pub fn final_energy(&self) -> f64 {
        self.final_energy
    }

    pub fn initial_momentum(&self) -> f64 {
        self.initial_momentum
    }

    pub fn final_momentum(&self) -> f64 {
        self.final_momentum
    }
}

pub fn simulate(
    initial_positions: &[f64],
    initial_velocities: &[f64],
    steps: i32,
    time_step: f64,
    acceleration: &dyn Acceleration,
) -> DcpResult<Result> {
    if initial_positions.len() != initial_velocities.len() {
        return Err(DcpError::invalid_argument(
            "Positions and velocities must have equal lengths.",
        ));
    }
    if steps < 0 {
        return Err(DcpError::invalid_argument("Steps must be non-negative."));
    }
    if !(time_step > 0.0) || time_step.is_infinite() {
        return Err(DcpError::invalid_argument(
            "Time step must be positive and finite.",
        ));
    }
    let dimensions = initial_positions.len();
    let mut positions = initial_positions.to_vec();
    let mut velocities = initial_velocities.to_vec();
    let initial_energy =
        kinetic_energy(&velocities) + potential_energy(&positions, acceleration, 0);
    let initial_momentum = momentum(&velocities);
    for step in 0..steps {
        for dimension in 0..dimensions {
            velocities[dimension] +=
                acceleration.accelerate(step, dimension, &positions) * time_step;
        }
        for dimension in 0..dimensions {
            positions[dimension] += velocities[dimension] * time_step;
        }
    }
    let final_energy =
        kinetic_energy(&velocities) + potential_energy(&positions, acceleration, steps);
    let final_momentum = momentum(&velocities);
    Ok(Result {
        positions,
        velocities,
        initial_energy,
        final_energy,
        initial_momentum,
        final_momentum,
    })
}

fn kinetic_energy(velocities: &[f64]) -> f64 {
    let mut energy = 0.0;
    for &velocity in velocities {
        energy += 0.5 * velocity * velocity;
    }
    energy
}

fn potential_energy(positions: &[f64], acceleration: &dyn Acceleration, step: i32) -> f64 {
    let mut energy = 0.0;
    for dimension in 0..positions.len() {
        energy += -0.5 * positions[dimension] * acceleration.accelerate(step, dimension, positions);
    }
    energy
}

fn momentum(velocities: &[f64]) -> f64 {
    let mut momentum = 0.0;
    for &velocity in velocities {
        momentum += velocity;
    }
    momentum
}
