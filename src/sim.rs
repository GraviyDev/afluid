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
            kernel_radius: 2.0 * scale,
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
        self.width = new_width;
        self.height = new_height;
    }

    /// Advance one simulation frame.
    ///
    /// The kernel is the same compact-support shape used in the original:
    /// w = distance / support_radius - 1, with interactions only while
    /// w <= 0 (distance <= support_radius). The original reaches the same
    /// support because `x = 1 - w` is truncated to an integer before testing
    /// `0 < x`, so only w <= 0 passes.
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
                            let distance =
                                (particle.position - self.particles[other_index].position).length();
                            let weight = distance / self.kernel_radius - 1.0;
                            if weight <= 0.0 {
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
                            let weight = distance / self.kernel_radius - 1.0;
                            if weight <= 0.0 {
                                // Inside the compact kernel support, pressure
                                // resists overlap and keeps the fluid cohesive,
                                // as in the IOCCC program.
                                let pressure_term =
                                    (3.0 - own_density - densities[other_index]) * pressure;
                                let pressure_force = delta * pressure_term;
                                let viscosity_force =
                                    (particle.velocity - other.velocity) * viscosity;
                                force +=
                                    (pressure_force + viscosity_force) * (weight / own_density);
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

    /// Convert particles into the original Marching-squares-like ASCII
    /// contour. Each particle marks the four surrounding cells with the
    /// corner bits used by Endoh's IOCCC entry, and every cell is rendered
    /// with the same 16-character ASCII glyph table.
    pub fn render_grid(&self, width: u16, height: u16) -> Vec<Vec<RenderCell>> {
        let width = width as usize;
        let height = height as usize;
        let cell_count = width.saturating_mul(height);
        let mut masks = vec![0_u8; cell_count];
        let mut wall_cells = vec![false; cell_count];

        for particle in &self.particles {
            let x = particle.position.x.floor() as isize;
            let y = particle.position.y.floor() as isize;
            if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
                continue;
            }

            let x = x as usize;
            let y = y as usize;
            if particle.wall {
                // Walls are drawn directly as '#' in their own cell. Splatting
                // them into the marching-squares mask would create extra
                // punctuation glyphs around every wall edge.
                wall_cells[y * width + x] = true;
                continue;
            }

            let mut splat = |cx: usize, cy: usize, bit: u8| {
                if cx < width && cy < height {
                    let index = cy * width + cx;
                    masks[index] |= bit;
                }
            };

            splat(x, y, 8);
            splat(x + 1, y, 4);
            splat(x, y + 1, 2);
            splat(x + 1, y + 1, 1);
        }

        const GLYPHS: [char; 16] = [
            ' ', '\'', '`', '-', '.', '|', '/', '/', ',', '\\', '|', '\\', '_', '\\', '/', '#',
        ];

        let mut rows = Vec::with_capacity(height);
        for y in 0..height {
            let mut row = Vec::with_capacity(width);
            for x in 0..width {
                let index = y * width + x;
                let wall = wall_cells[index];
                let symbol = if wall {
                    '#'
                } else {
                    GLYPHS[masks[index] as usize]
                };
                row.push(RenderCell { symbol, wall });
            }
            rows.push(row);
        }
        rows
    }
}
