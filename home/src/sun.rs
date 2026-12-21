//! The sun on a house's walls, by GridLAB-D's climate module (`climate/solar_angles.cpp` and `tmy2_reader::calc_solar`
//! in `climate/climate.cpp`, version 5.3.0).
//!
//! Angles are in radians, times in hours, light in W/m². A day of the year counts from 1 on 1 January. Latitude is
//! north and longitude east, so Calgary's longitude is below zero.
//!
//! The mathematics is Duffie and Beckman's, *Solar Engineering of Thermal Processes*, chapter 1: the declination by
//! Cooper's formula, solar time from clock time, and the angle of the sun on a tilted surface. GridLAB-D's equation of
//! time is a Fourier fit that its code credits to Prof. Bill Murphy, Texas A&M. A wall gets the direct light times the
//! cosine of its angle, and all the diffuse light. GridLAB-D gives a wall no light reflected from the ground, and no
//! more than all the diffuse light of the sky: both are its method, and the port keeps them.

use std::f64::consts::PI;

/// The equation of time, hours: how far the sun runs ahead of a clock (`SolarAngles::eq_time`).
pub fn eq_time(day: i64) -> f64 {
    let rad = 2.0 * PI * day as f64 / 365.0;
    (0.5501 * rad.cos() - 3.0195 * (2.0 * rad).cos() - 0.0771 * (3.0 * rad).cos()
        - 7.3403 * rad.sin()
        - 9.4583 * (2.0 * rad).sin()
        - 0.3284 * (3.0 * rad).sin())
        / 60.0
}

/// The sun's declination, by Cooper's formula (`SolarAngles::declination`).
pub fn declination(day: i64) -> f64 {
    0.409280 * (2.0 * PI * (284.0 + day as f64) / 365.0).sin()
}

/// Hours of solar time, from hours of standard clock time at a longitude whose time zone keeps the clock of
/// `meridian` (`SolarAngles::solar_time`).
pub fn solar_time(clock: f64, day: i64, meridian: f64, longitude: f64) -> f64 {
    clock + eq_time(day) + (12.0 / PI) * (longitude - meridian)
}

/// The cosine of the angle between the sun and a surface's normal, or 0 when the sun is behind the surface
/// (`SolarAngles::cos_incident`). `slope` is the surface's tilt from the ground, and `azimuth` the way it faces,
/// from south, east positive.
pub fn cos_incident(latitude: f64, slope: f64, azimuth: f64, solar: f64, day: i64) -> f64 {
    let hour_angle = -(PI / 12.0) * (solar - 12.0);
    let d = declination(day);
    let answer = d.sin() * latitude.sin() * slope.cos() - d.sin() * latitude.cos() * slope.sin() * azimuth.cos()
        + d.cos() * latitude.cos() * slope.cos() * hour_angle.cos()
        + d.cos() * latitude.sin() * slope.sin() * azimuth.cos() * hour_angle.cos()
        + d.cos() * slope.sin() * azimuth.sin() * hour_angle.sin();
    if answer < 0.0 {
        0.0
    } else {
        answer
    }
}

/// The light on the house's walls, W/m²: the mean over eight walls facing north, north-east and so on round the
/// compass, each getting the direct light times its cosine and all the diffuse light. This is what GridLAB-D's house
/// takes when it counts the sun on the four quadrants N, E, S and W (`house_e.cpp`, lines 2205–2238).
pub fn on_walls(direct: f64, diffuse: f64, day: i64, clock: f64, latitude: f64, longitude: f64, meridian: f64) -> f64 {
    let solar = solar_time(clock, day, meridian, longitude);
    let mut sum = 0.0;
    let mut k = 0;
    while k < 8 {
        // North faces PI from south; each next wall is an eighth of a turn further round, to the east.
        let azimuth = PI - k as f64 * PI / 4.0;
        sum += direct * cos_incident(latitude, PI / 2.0, azimuth, solar, day) + diffuse;
        k += 1;
    }
    sum / 8.0
}

/// The day of the year of a date in a year of 365 days (`SolarAngles::day_of_yr`).
pub fn day_of_year(month: i64, day: i64) -> Result<i64, String> {
    let lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if month < 1 || month > 12 || day < 1 || day > lengths[(month - 1) as usize] {
        return Err(format!("{}-{} is not a day of a year of 365 days", month, day));
    }
    let mut n = day;
    let mut m = 1;
    while m < month {
        n += lengths[(m - 1) as usize];
        m += 1;
    }
    Ok(n)
}

/// One hour of sky, from second `from` of the run until the next: the light, and the moment at which the sun's place
/// is worked out for it.
#[derive(Clone, Copy)]
pub struct Sky {
    pub from: i64,
    /// Direct light on a surface square to the sun, W/m².
    pub direct: f64,
    /// Diffuse light on level ground, W/m².
    pub diffuse: f64,
    /// The day of the year, and the seconds of standard clock time into it, at which the sun's place is worked out.
    pub day: i64,
    pub clock: f64,
}

/// Where the house is, and its skies.
#[derive(Clone)]
pub struct Sun {
    /// Radians, north and east.
    pub latitude: f64,
    pub longitude: f64,
    /// The meridian whose mean solar time the clock keeps, radians east: the time zone's hours times a 24th of a turn.
    pub meridian: f64,
    pub skies: Vec<Sky>,
}

/// The light on the house's walls, W/m², from each sky's second until the next (`on_walls`).
pub fn series(sun: &Sun) -> Vec<(i64, f64)> {
    let mut out = Vec::new();
    for s in sun.skies.iter() {
        let light = on_walls(s.direct, s.diffuse, s.day, s.clock / 3600.0, sun.latitude, sun.longitude, sun.meridian);
        out.push((s.from, light));
    }
    out
}
