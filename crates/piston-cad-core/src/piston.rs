use crate::error::{CadError, CadResult};
use crate::solid::{fragments, Solid};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PistonParams {
    pub bore: f64,
    pub piston_od: f64,
    pub skirt_height: f64,
    pub compression_height: f64,
    pub crown_thickness: f64,
    pub pin_bore: f64,
    pub ring_count: i32,
    pub ring_width: f64,
    pub ring_depth: f64,
    pub oil_ring_width: f64,
    pub oil_ring_depth: f64,
    pub top_land: f64,
    pub ring_land: f64,
    pub skirt_wall: f64,
    pub boss_diameter: f64,
    pub slipper_cutout: f64,
    pub bowl_depth: f64,
    pub bowl_radius: f64,
    pub valve_relief_depth: f64,
    pub valve_relief_radius: f64,
    pub crown_chamfer: f64,
    pub fn_segments: f64,
}

impl Default for PistonParams {
    fn default() -> Self {
        Self::mbd_86()
    }
}

impl PistonParams {
    pub fn mbd_86() -> Self {
        Self {
            bore: 86.0,
            piston_od: 85.9,
            skirt_height: 55.0,
            compression_height: 32.0,
            crown_thickness: 7.5,
            pin_bore: 20.0,
            ring_count: 3,
            ring_width: 1.2,
            ring_depth: 3.5,
            oil_ring_width: 2.8,
            oil_ring_depth: 3.6,
            top_land: 6.0,
            ring_land: 3.0,
            skirt_wall: 5.0,
            boss_diameter: 36.0,
            slipper_cutout: 15.0,
            bowl_depth: 1.2,
            bowl_radius: 28.0,
            valve_relief_depth: 1.6,
            valve_relief_radius: 13.5,
            crown_chamfer: 0.6,
            fn_segments: 64.0,
        }
    }

    pub fn racing_slipper() -> Self {
        Self {
            bore: 86.0,
            piston_od: 85.85,
            skirt_height: 46.0,
            compression_height: 28.5,
            crown_thickness: 6.2,
            pin_bore: 19.0,
            ring_count: 3,
            ring_width: 1.0,
            ring_depth: 3.2,
            oil_ring_width: 2.0,
            oil_ring_depth: 3.4,
            top_land: 5.0,
            ring_land: 2.6,
            skirt_wall: 4.4,
            boss_diameter: 32.0,
            slipper_cutout: 22.0,
            bowl_depth: 0.6,
            bowl_radius: 26.0,
            valve_relief_depth: 2.4,
            valve_relief_radius: 15.0,
            crown_chamfer: 0.5,
            fn_segments: 64.0,
        }
    }

    pub fn diesel_bowl() -> Self {
        Self {
            bore: 86.0,
            piston_od: 85.8,
            skirt_height: 62.0,
            compression_height: 38.0,
            crown_thickness: 12.5,
            pin_bore: 22.0,
            ring_count: 3,
            ring_width: 1.5,
            ring_depth: 3.8,
            oil_ring_width: 3.0,
            oil_ring_depth: 4.0,
            top_land: 8.0,
            ring_land: 3.4,
            skirt_wall: 5.0,
            boss_diameter: 40.0,
            slipper_cutout: 10.0,
            bowl_depth: 11.5,
            bowl_radius: 24.0,
            valve_relief_depth: 0.0,
            valve_relief_radius: 12.0,
            crown_chamfer: 0.8,
            fn_segments: 64.0,
        }
    }

    pub fn pin_center_z(&self) -> f64 {
        self.skirt_height - self.compression_height
    }

    pub fn validate(&self) -> CadResult<()> {
        if self.piston_od <= 10.0 || self.skirt_height <= 10.0 {
            return Err(CadError::at("piston envelope is too small"));
        }
        if self.crown_thickness <= 1.0 || self.crown_thickness >= self.skirt_height - 4.0 {
            return Err(CadError::at("crown_thickness is out of range"));
        }
        if self.compression_height <= self.crown_thickness
            || self.compression_height >= self.skirt_height - 2.0
        {
            return Err(CadError::at("compression_height must lie between crown and skirt"));
        }
        if self.pin_bore <= 4.0 || self.pin_bore >= self.boss_diameter - 2.0 {
            return Err(CadError::at("pin_bore must fit inside the pin bosses"));
        }
        if self.ring_count < 0 || self.ring_count > 5 {
            return Err(CadError::at("ring_count must be between 0 and 5"));
        }
        Ok(())
    }
}

pub fn build_piston(params: &PistonParams) -> CadResult<Solid> {
    params.validate()?;
    let segs = fragments(params.fn_segments, params.piston_od * 0.5, 12.0, 2.0);
    let profile = piston_profile(params)?;
    let mut body = Solid::revolve(&profile, segs)?;

    let od = params.piston_od;
    let height = params.skirt_height;
    let pin_z = params.pin_center_z();
    let boss_r = params.boss_diameter * 0.5;

    // Pin bosses: a transverse cylinder trimmed to the piston envelope.
    let boss_len = od - 0.8;
    let mut boss = Solid::cylinder(boss_len, boss_r, boss_r, true, segs)?;
    boss = boss.rotate_euler([0.0, 90.0, 0.0])?;
    boss = boss.translate([0.0, 0.0, pin_z])?;
    let envelope = Solid::cylinder(height, od * 0.5 - 0.15, od * 0.5 - 0.15, false, segs)?;
    boss = boss.intersection(&envelope)?;
    body = body.union(&boss)?;

    // Wrist-pin bore through the bosses and skirt.
    let pin_r = params.pin_bore * 0.5;
    let mut pin = Solid::cylinder(od + 8.0, pin_r, pin_r, true, segs)?;
    pin = pin.rotate_euler([0.0, 90.0, 0.0])?;
    pin = pin.translate([0.0, 0.0, pin_z])?;
    body = body.difference(&pin)?;

    // Slipper cutouts on the pin-axis sides, leaving the thrust skirts.
    if params.slipper_cutout > 0.4 {
        let cut_h = (pin_z - boss_r - 1.2).max(params.slipper_cutout * 0.35);
        let cut_h = cut_h.min(height * 0.55).max(4.0);
        let radial = params.slipper_cutout;
        let box_w = radial + 2.0;
        let box_d = od + 4.0;
        let cutter = Solid::cube([box_w, box_d, cut_h + 0.4], false)?;
        let x_pos = od * 0.5 - radial;
        let right = cutter.translate([x_pos, -box_d * 0.5, -0.2])?;
        let left = cutter.translate([-od * 0.5 - 2.0, -box_d * 0.5, -0.2])?;
        body = body.difference(&right)?;
        body = body.difference(&left)?;
    }

    // Combustion bowl or shallow dish in the crown.
    if params.bowl_depth > 0.05 && params.bowl_radius > 1.0 {
        let bowl_r = params.bowl_radius.min(od * 0.5 - params.ring_depth - 2.0);
        let bowl = Solid::cylinder(
            params.bowl_depth + 0.4,
            bowl_r,
            bowl_r * 0.92,
            false,
            segs,
        )?;
        let bowl = bowl.translate([0.0, 0.0, height - params.bowl_depth])?;
        body = body.difference(&bowl)?;
    }

    // Optional valve relief pockets.
    if params.valve_relief_depth > 0.05 && params.valve_relief_radius > 1.0 {
        let vr = params.valve_relief_radius;
        let pocket = Solid::cylinder(params.valve_relief_depth + 0.3, vr, vr, false, segs)?;
        let y = (od * 0.22).min(od * 0.5 - vr - 3.0).max(vr * 0.35);
        let z = height - params.valve_relief_depth;
        let a = pocket.translate([0.0, y, z])?;
        let b = pocket.translate([0.0, -y, z])?;
        body = body.difference(&a)?;
        body = body.difference(&b)?;
    }

    if body.manifold.is_empty() || body.kernel_volume() <= 0.0 {
        return Err(CadError::at("piston construction produced an empty solid"));
    }
    Ok(body)
}

fn piston_profile(params: &PistonParams) -> CadResult<Vec<[f64; 2]>> {
    let od_r = params.piston_od * 0.5;
    let h = params.skirt_height;
    let wall = params.skirt_wall.max(2.0);
    let inner_r = (od_r - wall).max(params.pin_bore * 0.5 + 4.0);
    if inner_r >= od_r - 1.2 {
        return Err(CadError::at("skirt_wall leaves no outer land"));
    }
    let crown_z = h - params.crown_thickness;
    if crown_z <= 4.0 {
        return Err(CadError::at("under-crown cavity is too shallow"));
    }

    let mut outer: Vec<[f64; 2]> = Vec::new();
    outer.push([od_r - 0.35, 0.0]);
    outer.push([od_r, 0.45]);

    let grooves = ring_grooves(params);
    let mut z_cursor = h;
    // Build grooves from the crown downward, then emit from the skirt upward.
    let mut groove_pts: Vec<(f64, f64, f64)> = grooves; // z_bottom, width, depth
    groove_pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    for (z_bot, width, depth) in &groove_pts {
        let z_top = z_bot + width;
        if *z_bot <= 2.0 || z_top >= h - 0.8 {
            return Err(CadError::at("ring groove lies outside the piston wall"));
        }
        if od_r - depth <= inner_r + 0.35 {
            return Err(CadError::at("ring groove is deeper than the remaining wall"));
        }
        outer.push([od_r, *z_bot]);
        outer.push([od_r - depth, *z_bot]);
        outer.push([od_r - depth, z_top]);
        outer.push([od_r, z_top]);
        z_cursor = z_top;
    }
    let _ = z_cursor;

    let chamfer = params.crown_chamfer.clamp(0.0, 2.0);
    if chamfer > 0.05 {
        outer.push([od_r, h - chamfer]);
        outer.push([od_r - chamfer, h]);
    } else {
        outer.push([od_r, h]);
    }

    // Closed meridional section, CCW in (r, z):
    // skirt OD -> crown -> axis -> under-crown -> inner wall -> close.
    let mut profile = Vec::new();
    profile.push([inner_r, 0.0]);
    profile.extend(outer);
    profile.push([0.0, h]);
    profile.push([0.0, crown_z]);
    profile.push([inner_r, crown_z]);
    // Drop duplicate consecutive points.
    profile.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9);
    if profile.len() < 4 {
        return Err(CadError::at("piston profile collapsed"));
    }
    Ok(profile)
}

fn ring_grooves(params: &PistonParams) -> Vec<(f64, f64, f64)> {
    let mut grooves = Vec::new();
    let count = params.ring_count.max(0) as usize;
    if count == 0 {
        return grooves;
    }
    let mut z_top = params.skirt_height - params.top_land;
    for i in 0..count {
        let oil = i + 1 == count && count >= 3;
        let width = if oil {
            params.oil_ring_width
        } else {
            params.ring_width
        };
        let depth = if oil {
            params.oil_ring_depth
        } else {
            params.ring_depth
        };
        let z_bot = z_top - width;
        grooves.push((z_bot, width, depth));
        z_top = z_bot - params.ring_land;
    }
    grooves
}
