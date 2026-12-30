use std::collections::HashMap;

/// A tiny 2-D vector type keeps the simulation dependency-free.
#[derive(Clone, Copy, Debug, Default)]
struct Vec2 {
    x: f64,
    y: f64,
}

impl Vec2 {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    fn normalized(self) -> Self {
        let length = self.length();
        if length > 1.0e-9 {
            self * (1.0 / length)
        } else {
            Self::default()
        }
    }

    fn clamp_length(self, max_length: f64) -> Self {
        let length = self.length();
        if length > max_length && length > 1.0e-9 {
            self * (max_length / length)
        } else {
            self
        }
    }
}

use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Mul<f64> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self::Output {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

#[derive(Clone, Debug)]
struct Particle {
    position: Vec2,
    velocity: Vec2,
    density: f64,
    wall: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RenderCell {
    pub symbol: char,
    pub intensity: u16,
    pub wall: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub particles: usize,
    pub walls: usize,
    pub average_density: f64,
    pub max_speed: f64,
}

/// SPH-inspired particle simulation.
///
/// The pairwise kernel and force equation follow the readable structure of
/// Endoh's de-obfuscated IOCCC entry: density first, then gravity + pressure +
/// viscosity, then velocity/position integration. A small speed cap is used
/// as a safety valve for arbitrary user-provided text layouts.
pub struct Simulation {
    particles: Vec<Particle>,
    width: u16,
    height: u16,
    kernel_radius: f64,
    render_radius: f64,
}

impl Simulation {
    pub fn from_text(input: &str, width: u16, height: u16) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let lines: Vec<&str> = input.lines().collect();
        let source_height = lines.len().max(1) as f64;
        let source_width = lines
            .iter()
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(1)
            .max(1) as f64;

        // Keep one source character close to one terminal character unless
        // the input is larger than the available viewport.
        let scale = (width as f64 / source_width)
            .min(height as f64 / source_height)
            .min(1.0)
            .max(0.05);
        let offset_x = ((width as f64) - source_width * scale) * 0.5;
        let offset_y = ((height as f64) - source_height * scale) * 0.5;

        let mut particles = Vec::new();
        for (row, line) in lines.iter().enumerate() {
            for (column, ch) in line.chars().enumerate() {
                if ch.is_whitespace() {
                    continue;
                }

                particles.push(Particle {
                    position: Vec2::new(
                        (column as f64 + 0.5) * scale + offset_x,
                        (row as f64 + 0.5) * scale + offset_y,
                    ),
                    velocity: Vec2::default(),
                    density: 0.0,
                    wall: ch == '#',
                });
            }
        }

        Self {
            particles,
            width,
            height,
            kernel_radius: 4.0 * scale,
            render_radius: 0.40,
        }
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    pub fn stats(&self) -> Stats {
        let mut stats = Stats {
            particles: self.particles.len(),
            ..Stats::default()
        };
        let mut density_sum = 0.0;

        for particle in &self.particles {
            if particle.wall {
                stats.walls += 1;
            } else {
                density_sum += particle.density;
            }
            stats.max_speed = stats.max_speed.max(particle.velocity.length());
        }

        let fluid_count = stats.particles.saturating_sub(stats.walls);
        if fluid_count > 0 {
            stats.average_density = density_sum / fluid_count as f64;
        }
        stats
    }

    /// Rescale the world when the terminal is resized.
    pub fn resize(&mut self, new_width: u16, new_height: u16) {
        let new_width = new_width.max(1);
        let new_height = new_height.max(1);
        if new_width == self.width && new_height == self.height {
            return;
        }

        let sx = new_width as f64 / self.width.max(1) as f64;
        let sy = new_height as f64 / self.height.max(1) as f64;
        for particle in &mut self.particles {
            particle.position.x *= sx;
            particle.position.y *= sy;
            particle.velocity.x *= sx;
            particle.velocity.y *= sy;
        }

        let average_scale = ((sx * sy).abs()).sqrt();
        self.kernel_radius *= average_scale;
        self.render_radius *= average_scale;
        self.width = new_width;
        self.height = new_height;
    }

    /// Advance one simulation frame.
    ///
    /// The kernel is the same compact-support shape used in the original:
    /// w = distance / 2 - 1, with interactions inside distance < 4.
    /// Hash-grid bins avoid comparing every particle with every other particle.
    pub fn step(&mut self, gravity: f64, pressure: f64, viscosity: f64) {
        let particle_count = self.particles.len();
        if particle_count == 0 {
            return;
        }

        let cell_size = self.kernel_radius.max(0.5);
        let mut bins: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (index, particle) in self.particles.iter().enumerate() {
            let key = (
                (particle.position.x / cell_size).floor() as i32,
                (particle.position.y / cell_size).floor() as i32,
            );
            bins.entry(key).or_default().push(index);
        }

        // Pass 1: estimate local density from nearby particles.
        let mut densities = vec![0.0; particle_count];
        for (index, particle) in self.particles.iter().enumerate() {
            let center = (
                (particle.position.x / cell_size).floor() as i32,
                (particle.position.y / cell_size).floor() as i32,
            );
            let mut density = if particle.wall { 9.0 } else { 0.0 };

            for by in (center.1 - 1)..=(center.1 + 1) {
                for bx in (center.0 - 1)..=(center.0 + 1) {
                    if let Some(neighbors) = bins.get(&(bx, by)) {
                        for &other_index in neighbors {
                            let distance = (particle.position
                                - self.particles[other_index].position)
                                .length();
                            let weight = distance / (self.kernel_radius * 0.5) - 1.0;
                            if weight < 1.0 {
                                density += weight * weight;
                            }
                        }
                    }
                }
            }

            densities[index] = density.max(0.1);
        }

        // Pass 2: pressure, viscosity and external gravity.
        let mut forces = vec![Vec2::default(); particle_count];
        for (index, particle) in self.particles.iter().enumerate() {
            let center = (
                (particle.position.x / cell_size).floor() as i32,
                (particle.position.y / cell_size).floor() as i32,
            );
            let mut force = Vec2::new(0.0, gravity);
            let own_density = densities[index];

            for by in (center.1 - 1)..=(center.1 + 1) {
                for bx in (center.0 - 1)..=(center.0 + 1) {
                    if let Some(neighbors) = bins.get(&(bx, by)) {
                        for &other_index in neighbors {
                            if other_index == index {
                                continue;
                            }

                            let other = &self.particles[other_index];
                            let delta = particle.position - other.position;
                            let distance = delta.length();
                            let weight = distance / (self.kernel_radius * 0.5) - 1.0;
                            if weight < 1.0 {
                                // The pressure sign changes with the kernel's
                                // inner/outer region: close particles resist
                                // overlap while the outer region keeps the
                                // fluid cohesive, as in the IOCCC program.
                                let pressure_term =
                                    (3.0 - own_density - densities[other_index]) * pressure;
                                let pressure_force = delta * pressure_term;
                                let viscosity_force =
                                    (particle.velocity - other.velocity) * viscosity;
                                force += (pressure_force + viscosity_force)
                                    * (weight / own_density);
                            }
                        }
                    }
                }
            }

            forces[index] = force;
        }

        // Pass 3: update all free particles. Wall particles are fixed; there
        // is deliberately no `if y == floor` collision test anywhere.
        for (particle, force) in self.particles.iter_mut().zip(forces.into_iter()) {
            if particle.wall {
                continue;
            }

            // The original uses force / 10 as the velocity increment.
            particle.velocity += force * 0.1;
            particle.velocity = particle.velocity.clamp_length(2.75);
            particle.position += particle.velocity;

            // Keep invalid numerical values from poisoning subsequent frames.
            if !particle.position.x.is_finite() || !particle.position.y.is_finite() {
                particle.position = Vec2::new(self.width as f64 * 0.5, 0.0);
                particle.velocity = Vec2::default();
            }
        }

        for (particle, density) in self.particles.iter_mut().zip(densities.into_iter()) {
            particle.density = density;
        }
    }

    /// Convert particles into a 2x2 sub-cell bitmap, then map each bitmap to a
    /// block glyph. This gives the liquid a smoother contour than one char per
    /// particle while keeping everything in the terminal.
    pub fn render_grid(&self, width: u16, height: u16) -> Vec<Vec<RenderCell>> {
        let width = width as usize;
        let height = height as usize;
        let cell_count = width.saturating_mul(height);
        let mut masks = vec![0_u8; cell_count];
        let mut intensity = vec![0_u16; cell_count];
        let mut walls = vec![false; cell_count];

        for particle in &self.particles {
            if particle.wall {
                let x = particle.position.x.floor() as isize;
                let y = particle.position.y.floor() as isize;
                if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                    walls[y as usize * width + x as usize] = true;
                }
                continue;
            }

            let radius = self.render_radius;
            let min_x = ((particle.position.x - radius) * 2.0).floor() as isize;
            let max_x = ((particle.position.x + radius) * 2.0).ceil() as isize;
            let min_y = ((particle.position.y - radius) * 2.0).floor() as isize;
            let max_y = ((particle.position.y + radius) * 2.0).ceil() as isize;

            for sub_y in min_y..=max_y {
                for sub_x in min_x..=max_x {
                    if sub_x < 0 || sub_y < 0 {
                        continue;
                    }
                    let sample_x = sub_x as f64 * 0.5 + 0.25;
                    let sample_y = sub_y as f64 * 0.5 + 0.25;
                    let dx = sample_x - particle.position.x;
                    let dy = sample_y - particle.position.y;
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }

                    let cell_x = sub_x as usize / 2;
                    let cell_y = sub_y as usize / 2;
                    if cell_x >= width || cell_y >= height {
                        continue;
                    }
                    let quadrant = ((sub_y as usize % 2) * 2) + (sub_x as usize % 2);
                    let cell_index = cell_y * width + cell_x;
                    masks[cell_index] |= 1 << quadrant;
                    intensity[cell_index] = intensity[cell_index].saturating_add(1);
                }
            }
        }

        const BLOCKS: [char; 16] = [
            ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
        ];

        let mut rows = Vec::with_capacity(height);
        for y in 0..height {
            let mut row = Vec::with_capacity(width);
            for x in 0..width {
                let index = y * width + x;
                if walls[index] {
                    row.push(RenderCell {
                        symbol: '#',
                        intensity: u16::MAX,
                        wall: true,
                    });
                } else {
                    let mask = masks[index] as usize;
                    row.push(RenderCell {
                        symbol: BLOCKS[mask],
                        intensity: intensity[index],
                        wall: false,
                    });
                }
            }
            rows.push(row);
        }
        rows
    }
}
