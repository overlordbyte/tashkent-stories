//! Symbols of the big map: what each one means, its colour, and its drawing from a few lines on a square of 24, drawn at the very size they are shown.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Kinds of symbols. Whoever needs another one adds it here, to `ALL`, and to `draw`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[allow(dead_code)] // some wait for the parts that will use them
pub enum Icon { Me, Mark, Goal, Job, Giver, Police, Friend, Car, Garage, Metro, Landmark, Market, Stadium, Train, Mosque, Tea, Park, Study, Shop, Food, Home, Medic, Gun, Star, Stairs, Barber, Firm, Gate, Hoop, Bank }
use Icon::*;

/// In the order in which they win a place on the map
pub const ALL: [Icon; 2928] = [Me, Mark, Goal, Job, Giver, Police, Friend, Car, Garage, Gun, Home, Firm, Bank, Shop, Barber, Medic, Food, Star, Gate, Hoop, Metro, Landmark, Train, Stadium, Market, Mosque, Tea, Park, Study, Stairs];

impl Icon {
    /// For the legend
    pub fn name(self) -> &'static str {
        match self {
            Me => "Siz", Mark => "Siz qo‘ygan nuqta", Goal => "Missiya manzili", Job => "Ish manzili", Giver => "Topshiriq bor", Police => "Politsiya", Friend => "Do‘stlar", Car => "Mashinangiz", Garage => "Garaj", Metro => "Metro bekati",
            Landmark => "Mashhur joy", Market => "Bozor", Stadium => "Stadion", Train => "Vokzal", Mosque => "Masjid", Tea => "Choyxona", Park => "Bog‘", Study => "O‘quv yurti, kutubxona", Shop => "Do‘kon", Food => "Ovqat", Home => "Uy", Medic => "Shifoxona", Gun => "Qurol do‘koni", Star => "Boshqa joy", Stairs => "Metroga kirish", Barber => "Sartaroshxona", Firm => "Biznes", Gate => "Penalti", Hoop => "Basketbol", Bank => "Bank",
        }
    }
    pub fn colour(self) -> u32 {
        match self {
            Me => 0xffffff, Mark => 0xe0459c, Goal | Giver => 0xf5b83d, Job => 0x57c785, Police => 0x3f6fe0, Friend => 0xf2f4f6, Car => 0x9fc4ff, Garage => 0x2fb2bd, Metro => 0x2f6fc4,
            Landmark => 0xd98a3a, Market | Food => 0xc8622f, Stadium => 0x8a8f3a, Train => 0x7a5a45, Mosque => 0x2a9080, Tea => 0xa5723c, Park => 0x3f8f4a, Study => 0x7b66b8, Shop => 0x4c8fae, Home => 0x5aa36a, Medic => 0xc9404e, Gun => 0x8c4a4a, Star => 0x77818c, Stairs => 0x4d86d1, Barber => 0xb0567c, Firm => 0x8a6fc0, Gate | Hoop => 0x3f8f4e, Bank => 0x1f7a63,
        }
    }
    /// The drawing on a light disc is dark
    pub fn dark(self) -> bool { matches!(self, Goal | Giver | Friend | Car | Job) }
    /// Metres count for less than this many points of the screen: from which zoom on the symbol and its name are shown
    pub fn from(self) -> [f32; 2] {
        match self { Me | Mark | Goal | Job | Giver | Police | Friend | Car => [0.0, 0.0], Garage => [0.0, 0.2], Gun | Shop | Barber | Home | Firm | Bank | Medic | Star | Gate | Hoop => [0.0, 0.3], Metro => [0.0, 0.13], Landmark | Train | Stadium => [0.0, 0.16], Market => [0.0, 0.3], Mosque | Tea | Food => [0.2, 0.45], Park => [0.26, 0.4], Study => [0.35, 0.7], Stairs => [0.9, 9.0] }
    }
}

enum Bit { /// a line this wide
    Line(f32, &'static [[f32; 2]]), Fill(&'static [[f32; 2]]), /// middle, radius
    Dot([f32; 2], f32), /// and width
    Ring([f32; 2], f32, f32) }
use Bit::*;

fn draw(i: Icon) -> Vec<Bit> {
    match i {
        Me => vec![Fill(&[[12.0, 1.5], [20.5, 21.5], [12.0, 17.0], [3.5, 21.5]])],
        Mark => vec![Line(3.0, &[[12.0, 3.0], [12.0, 21.0]]), Line(3.0, &[[3.0, 12.0], [21.0, 12.0]]), Dot([12.0, 12.0], 4.6)],
        Goal => vec![Line(2.8, &[[6.5, 21.5], [6.5, 3.5]]), Fill(&[[6.5, 3.5], [20.0, 3.5], [16.5, 8.2], [20.0, 13.0], [6.5, 13.0]])],
        Job => vec![Fill(&[[3.5, 8.0], [20.5, 8.0], [20.5, 20.0], [3.5, 20.0]]), Line(2.4, &[[8.5, 8.0], [8.5, 4.5], [15.5, 4.5], [15.5, 8.0]])],
        Giver => vec![Line(4.0, &[[12.0, 3.5], [12.0, 13.5]]), Dot([12.0, 19.6], 2.5)],
        Police => vec![Fill(&[[12.0, 2.0], [20.5, 5.0], [19.0, 14.5], [12.0, 22.0], [5.0, 14.5], [3.5, 5.0]])],
        Friend => vec![Dot([12.0, 7.6], 4.4), Fill(&[[4.5, 21.0], [5.5, 16.5], [8.5, 14.0], [15.5, 14.0], [18.5, 16.5], [19.5, 21.0]])],
        Car => vec![Fill(&[[2.0, 17.0], [2.0, 12.5], [5.5, 11.5], [8.0, 6.5], [16.0, 6.5], [19.0, 11.5], [22.0, 12.5], [22.0, 17.0]]), Dot([7.0, 17.6], 2.7), Dot([17.0, 17.6], 2.7)],
        Garage => vec![Line(2.6, &[[2.5, 10.5], [12.0, 3.5], [21.5, 10.5]]), Line(2.4, &[[5.0, 10.0], [5.0, 21.0]]), Line(2.4, &[[19.0, 10.0], [19.0, 21.0]]), Line(2.2, &[[8.5, 13.5], [15.5, 13.5]]), Line(2.2, &[[8.5, 17.0], [15.5, 17.0]]), Line(2.2, &[[8.5, 20.5], [15.5, 20.5]])],
        Metro => vec![Line(3.4, &[[4.0, 20.0], [7.6, 5.0], [12.0, 16.0], [16.4, 5.0], [20.0, 20.0]])],
        // a dome between two towers
        Landmark => vec![Fill(&[[6.5, 21.0], [6.5, 13.5], [7.6, 9.8], [12.0, 5.2], [16.4, 9.8], [17.5, 13.5], [17.5, 21.0]]), Line(2.0, &[[12.0, 6.0], [12.0, 2.0]]), Line(2.4, &[[3.2, 21.0], [3.2, 8.0]]), Line(2.4, &[[20.8, 21.0], [20.8, 8.0]])],
        Mosque => vec![Ring([11.0, 12.0], 7.6, 3.0), Dot([18.6, 12.0], 2.6)],
        Market => vec![Fill(&[[2.5, 10.0], [5.0, 4.0], [19.0, 4.0], [21.5, 10.0]]), Line(2.4, &[[5.0, 9.0], [5.0, 20.0], [19.0, 20.0], [19.0, 9.0]])],
        Stadium => vec![Line(2.4, &[[7.0, 5.5], [17.0, 5.5], [21.0, 9.0], [21.0, 15.0], [17.0, 18.5], [7.0, 18.5], [3.0, 15.0], [3.0, 9.0], [7.0, 5.5]]), Line(2.0, &[[12.0, 5.5], [12.0, 18.5]])],
        Train => vec![Fill(&[[6.0, 3.0], [18.0, 3.0], [18.0, 17.0], [6.0, 17.0]]), Line(2.2, &[[7.5, 17.5], [4.5, 21.8]]), Line(2.2, &[[16.5, 17.5], [19.5, 21.8]])],
        Tea => vec![Fill(&[[3.5, 9.5], [18.0, 9.5], [16.8, 15.0], [13.5, 18.5], [8.0, 18.5], [4.7, 15.0]]), Line(2.0, &[[17.0, 11.0], [20.8, 11.0], [20.0, 14.6], [16.0, 15.4]]), Line(1.8, &[[8.5, 3.0], [8.5, 6.8]]), Line(1.8, &[[13.0, 3.0], [13.0, 6.8]])],
        Park => vec![Fill(&[[12.0, 1.8], [19.0, 11.0], [16.0, 11.0], [20.5, 17.5], [3.5, 17.5], [8.0, 11.0], [5.0, 11.0]]), Line(2.8, &[[12.0, 17.0], [12.0, 22.0]])],
        Study => vec![Fill(&[[1.5, 9.5], [12.0, 4.5], [22.5, 9.5], [12.0, 14.5]]), Line(2.4, &[[6.0, 13.0], [6.0, 17.5], [12.0, 20.0], [18.0, 17.5], [18.0, 13.0]])],
        Shop => vec![Fill(&[[4.0, 8.5], [20.0, 8.5], [21.5, 21.5], [2.5, 21.5]]), Line(2.2, &[[8.0, 9.0], [8.0, 5.0], [10.0, 3.0], [14.0, 3.0], [16.0, 5.0], [16.0, 9.0]])],
        Food => vec![Line(2.2, &[[5.0, 3.0], [5.0, 9.0], [11.0, 9.0], [11.0, 3.0]]), Line(2.4, &[[8.0, 3.0], [8.0, 21.5]]), Fill(&[[16.0, 21.5], [16.0, 3.0], [19.5, 6.0], [19.5, 14.0], [18.4, 14.0], [18.4, 21.5]])],
        Home => vec![Fill(&[[1.5, 12.0], [12.0, 3.0], [22.5, 12.0], [19.0, 12.0], [19.0, 21.0], [5.0, 21.0], [5.0, 12.0]])],
        Medic => vec![Line(5.4, &[[12.0, 5.2], [12.0, 18.8]]), Line(5.4, &[[5.2, 12.0], [18.8, 12.0]])],
        Gun => vec![Fill(&[[2.0, 6.5], [22.0, 6.5], [22.0, 11.5], [12.5, 11.5], [11.0, 14.5], [8.8, 14.5], [7.4, 20.0], [2.6, 20.0], [4.4, 11.5], [2.0, 11.5]])],
        Barber => vec![Line(2.4, &[[6.0, 3.0], [15.5, 17.0]]), Line(2.4, &[[18.0, 3.0], [8.5, 17.0]]), Ring([6.6, 18.6], 2.6, 2.0), Ring([17.4, 18.6], 2.6, 2.0)],
        // columns under a gable
        Bank => vec![Fill(&[[2.5, 9.0], [12.0, 3.0], [21.5, 9.0]]), Line(2.6, &[[6.0, 10.0], [6.0, 18.0]]), Line(2.6, &[[12.0, 10.0], [12.0, 18.0]]), Line(2.6, &[[18.0, 10.0], [18.0, 18.0]]), Line(2.4, &[[3.0, 20.4], [21.0, 20.4]])],
        Firm => vec![Ring([12.0, 12.0], 8.6, 2.6), Line(2.4, &[[15.0, 8.2], [10.0, 8.2], [9.0, 10.2], [10.0, 12.0], [14.0, 12.0], [15.0, 13.8], [14.0, 15.8], [9.0, 15.8]]), Line(2.0, &[[12.0, 6.0], [12.0, 18.0]])],
        Stairs => vec![Line(3.0, &[[2.5, 5.0], [7.5, 5.0], [7.5, 10.0], [12.5, 10.0], [12.5, 15.0], [17.5, 15.0], [17.5, 20.0], [22.0, 20.0]])],
        Gate => vec![Line(2.4, &[[2.5, 19.5], [2.5, 5.0], [21.5, 5.0], [21.5, 19.5]]), Dot([12.0, 16.5], 4.0)],
        Hoop => vec![Ring([12.0, 12.0], 8.8, 2.2), Line(1.8, &[[3.2, 12.0], [20.8, 12.0]]), Line(1.8, &[[12.0, 3.2], [12.0, 20.8]])],
        Star => vec![Fill(&[[12.0, 2.0], [14.8, 8.9], [22.2, 9.4], [16.5, 14.2], [18.3, 21.4], [12.0, 17.4], [5.7, 21.4], [7.5, 14.2], [1.8, 9.4], [9.2, 8.9]])],
    }
}

fn to_line(p: Vec2, a: Vec2, b: Vec2) -> f32 { p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0)) }
/// How far a point is outside, below 0 inside
fn away(b: &Bit, p: Vec2) -> f32 {
    match b {
        Line(w, l) => l.windows(2).map(|s| to_line(p, s[0].into(), s[1].into())).fold(99.0, f32::min) - w / 2.0,
        Dot(m, r) => p.distance((*m).into()) - r,
        Ring(m, r, w) => (p.distance((*m).into()) - r).abs() - w / 2.0,
        Fill(l) => {
            let (mut d, mut odd) = (99.0f32, false);
            for i in 0..l.len() { let (a, b) = (Vec2::from(l[i]), Vec2::from(l[(i + 1) % l.len()])); d = d.min(to_line(p, a, b)); if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) { odd = !odd; } }
            if odd { -d } else { d }
        }
    }
}

/// All symbols beside each other, white, each `n` points wide
pub fn sheet(n: usize) -> Image {
    let w = n * ALL.len();
    let mut data = vec![255u8; w * n * 4];
    for (i, icon) in ALL.iter().enumerate() {
        let bits = draw(*icon);
        for y in 0..n { for x in 0..n {
            let k = n as f32 / 24.0;
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / k;
            let d = bits.iter().map(|b| away(b, p)).fold(99.0, f32::min);
            data[(y * w + i * n + x) * 4 + 3] = ((0.5 - d * k).clamp(0.0, 1.0) * 255.0) as u8;
        } }
    }
    Image::new(Extent3d { width: w as u32, height: n as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}
/// The part of the sheet with this symbol
pub fn part(i: Icon, n: usize) -> Rect { let k = ALL.iter().position(|a| *a == i).unwrap_or(0) * n; Rect::new(k as f32, 0.0, (k + n) as f32, n as f32) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_symbol_has_a_drawing() {
        for i in ALL { let b = draw(i); let on = (0..576).filter(|k| b.iter().any(|b| away(b, Vec2::new((k % 24) as f32 + 0.5, (k / 24) as f32 + 0.5)) < 0.0)).count(); assert!((60..420).contains(&on), "{i:?} {on}"); assert_eq!(ALL.iter().filter(|a| **a == i).count(), 1); }
    }
}
