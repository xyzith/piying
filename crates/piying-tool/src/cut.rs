//! Cuts a piece out of its plain background.

use std::io::Cursor;
use std::path::Path;

use image::imageops::{self, FilterType};
use image::{ImageError, ImageFormat, ImageReader, Rgb, RgbImage, Rgba, Rgba32FImage, RgbaImage};

use crate::Failure;

/// So far from the background's colour, from 0 to 441, a pixel next to it still belongs to it.
const ALIKE: f32 = 22.0;
/// Inside the piece an area has to be closer, and not tiny: it may also be a colour of the piece.
const ALIKE_INSIDE: f32 = 10.0;
const TINY: usize = 40;
/// JPEG leaves noise around the piece. Where it is strong, more is alike, up to this.
const ALIKE_IN_NOISE: f32 = 60.0;
/// How many px on each side of an edge may be part background, part piece. JPEG and
/// WebP keep colours at half the size, which makes it that many.
const EDGE: usize = 4;
/// Going into the piece over its edge, each px is at least so much further from the
/// background's colour than the last. Where that ends, the piece's own colour is.
const RISE: f32 = 6.0;
/// And by so much of the biggest step on the way there: less is shading, unless it is
/// the last step.
const STEEP: f32 = 0.15;
/// How far a mix of two colours may be from where it should be.
const OFF: f32 = 14.0;
/// The same in JPEG and WebP, but not for the brightness: a blurred colour with the
/// brightness of its own pixel is often none that exists, and is cut off to one that does.
const OFF_IN_LOSSY: f32 = 30.0;
/// A pixel between two sides of the piece with no more of it than this is a gap.
const GAP: f32 = 0.9;
/// The ways across a pixel; each goes to both sides.
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
/// Less than this much of the piece, or of the background, is noise.
const NOISE: f32 = 0.03;

type Color = [f32; 3];

fn minus(a: Color, b: Color) -> Color {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: Color, b: Color) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// The picture with a transparent background, in the same size.
pub fn piece(path: &Path) -> Result<RgbaImage, String> {
    let decode = || -> Result<_, ImageError> {
        let reader = ImageReader::open(path)?.with_guessed_format()?;
        let off = match reader.format() {
            Some(ImageFormat::Png) => OFF,
            _ => OFF_IN_LOSSY,
        };
        Ok((reader.decode()?.into_rgba8(), off))
    };
    let (picture, off) = decode().map_err(|e| e.to_string())?;
    if picture.pixels().any(|p| p.0[3] < 255) {
        return Err("it is transparent already; expected a plain background".into());
    }
    Ok(cut(&image::DynamicImage::from(picture).into_rgb8(), off))
}

/// `off`: how far a mix of two colours may be from where it should be.
fn cut(picture: &RgbImage, off: f32) -> RgbaImage {
    let (width, height) = picture.dimensions();
    let plain = background(picture);
    let is_mix = |mix, own| is_mix(mix, own, off);
    // Every colour from now on is its difference from the background's.
    let color = |(x, y): (u32, u32)| minus(picture.get_pixel(x, y).0.map(f32::from), plain);
    let far = |at| size(color(at));
    let (mut outside, doubt) = outside(width, height, |x, y| far((x, y)));
    let index = |(x, y): (u32, u32)| (y * width + x) as usize;
    let around = |(x, y): (u32, u32)| {
        let xs = x.saturating_sub(1)..=(x + 1).min(width - 1);
        (y.saturating_sub(1)..=(y + 1).min(height - 1))
            .flat_map(move |v| xs.clone().map(move |u| (u, v)))
    };
    // Gaps too narrow for a pixel that is all background go on from the wider ones. On a
    // pale or grey background such a pixel may as well be of a line on the piece.
    let in_gap = |(x, y): (u32, u32)| {
        let here = color((x, y));
        // The furthest of the next two pixels that way is the piece beside the gap.
        let side = |dx: i32, dy: i32| {
            let next = (1..=2).filter_map(|n| {
                let u = x.checked_add_signed(dx * n).filter(|&u| u < width)?;
                let v = y.checked_add_signed(dy * n).filter(|&v| v < height)?;
                Some((u, v))
            });
            next.max_by(|&a, &b| far(a).total_cmp(&far(b)))
                .is_some_and(|at| {
                    let own = color(at);
                    far(at) >= far((x, y)) + RISE
                        && is_even_mix(here, own, off)
                        && share(here, own) <= GAP
                })
        };
        WAYS.iter().any(|&(dx, dy)| side(dx, dy) && side(-dx, -dy))
    };
    let all = || (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let mut open: Vec<_> = all()
        .filter(|&at| is_strong(plain) && outside[index(at)])
        .collect();
    while let Some(at) = open.pop() {
        for to in around(at) {
            if !outside[index(to)] && in_gap(to) {
                outside[index(to)] = true;
                open.push(to);
            }
        }
    }
    let depth = steps(width, height, 2 * EDGE, |i| outside[i]);
    // `steep`: the biggest step on the way to `from`.
    let rises = |from, to, steep: f32| {
        let step = far(to) - far(from);
        let flat = || {
            around(to)
                .filter(|&at| depth[index(at)] > depth[index(to)])
                .all(|at| far(at) - far(to) < RISE)
        };
        step >= RISE && (step >= STEEP * steep || flat())
    };
    // Where the way into the piece ends: most of what is further in does not rise.
    let is_end = |at: (u32, u32), steep| {
        let here = depth[index(at)];
        let deeper = || around(at).filter(|&to| depth[index(to)] > here);
        let up = deeper().filter(|&to| rises(at, to, steep)).count();
        here > 0 && up * 2 <= deeper().count() && deeper().count() > 0
    };
    // The edge: the pixels on such a way, each with the biggest step on it. What lies
    // behind an outline, or a dark spot behind a pale rim, is not part of it.
    let mut edge: Vec<_> = outside.iter().map(|&out| out.then_some(0.0)).collect();
    let mut last = Vec::new();
    for at in all() {
        if depth[index(at)] == 1 {
            let from = around(at).filter(|&from| outside[index(from)]).map(far);
            edge[index(at)] = Some(far(at) - from.fold(f32::MAX, f32::min));
            last.push(at);
        }
    }
    for _ in 1..EDGE {
        let mut next = Vec::new();
        for from in last {
            let steep = edge[index(from)].unwrap_or(0.0);
            if is_end(from, steep) {
                continue;
            }
            for to in around(from) {
                if edge[index(to)].is_none()
                    && rises(from, to, steep)
                    && is_mix(color(from), color(to))
                {
                    edge[index(to)] = Some(steep.max(far(to) - far(from)));
                    next.push(to);
                }
            }
        }
        last = next;
    }
    // A tip may be so thin that no pixel has the piece's own colour: it is the one of
    // where the piece is wider. As with the gaps, only on a strong colour.
    let is_thin = |(x, y): (u32, u32)| {
        let is_out = |dx: i32, dy: i32| {
            (1..=2).any(|n| {
                let u = x.checked_add_signed(dx * n).filter(|&u| u < width);
                let v = y.checked_add_signed(dy * n).filter(|&v| v < height);
                u.zip(v).is_none_or(|at| outside[index(at)])
            })
        };
        WAYS.iter()
            .any(|&(dx, dy)| is_out(dx, dy) && is_out(-dx, -dy))
    };
    let mut wider: Vec<Option<Color>> = vec![None; outside.len()];
    let mut open: Vec<_> = all()
        .filter(|&at| is_strong(plain) && !outside[index(at)])
        .collect();
    while let Some(at) = open.pop() {
        let own = wider[index(at)].unwrap_or(color(at));
        for to in around(at) {
            let known = wider[index(to)].unwrap_or(color(to));
            if !outside[index(to)]
                && size(own) >= size(known) + 1.0
                && is_thin(to)
                && is_even_mix(color(to), own, off)
            {
                wider[index(to)] = Some(own);
                open.push(to);
            }
        }
    }
    let mixed = |own: Color, alpha: f32| {
        let [r, g, b] = std::array::from_fn(|i| (own[i] + plain[i]).round() as u8);
        Rgba([r, g, b, (alpha * 255.0).round() as u8])
    };
    RgbaImage::from_fn(width, height, |x, y| {
        let out = outside[index((x, y))];
        let Rgb([r, g, b]) = *picture.get_pixel(x, y);
        let as_drawn = Rgba([r, g, b, if out { 0 } else { 255 }]);
        let Some(mut steep) = edge[index((x, y))] else {
            return as_drawn;
        };
        // On from here the same way, to the piece's own colour.
        let here = color((x, y));
        let mut at = (x, y);
        for _ in 0..EDGE {
            if is_end(at, steep) {
                break;
            }
            let next = around(at)
                .filter(|&to| {
                    let own = color(to);
                    rises(at, to, steep) && is_mix(here, own) && is_mix(color(at), own)
                })
                .max_by(|&a, &b| far(a).total_cmp(&far(b)));
            let Some(next) = next else { break };
            steep = steep.max(far(next) - far(at));
            at = next;
        }
        if let Some(own) = wider[index(at)].filter(|&own| size(own) > far(at) + RISE) {
            return mixed(own, share(here, own));
        }
        // No colour of the piece found, or one that may be noise.
        if at == (x, y) || outside[index(at)] || (out && far(at) <= doubt) {
            let is_noise = depth[index((x, y))] == 1 && far((x, y)) <= doubt;
            return if is_noise {
                Rgba([r, g, b, 0])
            } else {
                as_drawn
            };
        }
        let own = color(at);
        let alpha = match share(here, own) {
            a if a < NOISE => 0.0,
            a if a > 1.0 - NOISE => 1.0,
            a => a,
        };
        mixed(own, alpha)
    })
}

/// Whether it may be a mix of `own` with the background: between them in brightness,
/// and in colour. It need not be as much in one as in the other (see `EDGE`).
fn is_mix(mix: Color, own: Color, most_off: f32) -> bool {
    let split = |c: Color| {
        let bright = dot(c, [0.299, 0.587, 0.114]);
        (bright, c.map(|v| v - bright))
    };
    let ((bright, tint), (own_bright, own_tint)) = (split(mix), split(own));
    let off = minus(tint, own_tint.map(|v| v * share(tint, own_tint)));
    let (least, most) = (own_bright.min(0.0) - OFF, own_bright.max(0.0) + OFF);
    (least..=most).contains(&bright) && dot(off, off) <= most_off * most_off
}

/// Whether it is a mix of `own` with the background, as much in brightness as in colour.
fn is_even_mix(mix: Color, own: Color, most_off: f32) -> bool {
    let off = minus(mix, own.map(|v| v * share(mix, own)));
    dot(off, off) <= most_off * most_off
}

/// Whether a background is of a strong colour, as no shade of the piece is.
fn is_strong(plain: Color) -> bool {
    let most = plain.iter().copied().fold(0.0, f32::max);
    let least = plain.iter().copied().fold(255.0, f32::min);
    most - least > 120.0
}

/// How far a colour is from the background's.
fn size(c: Color) -> f32 {
    dot(c, c).sqrt()
}

/// How much of `own` there is in a mix with the background.
fn share(mix: Color, own: Color) -> f32 {
    (dot(mix, own) / dot(own, own).max(1e-6)).clamp(0.0, 1.0)
}

/// The middle value of each channel along the border.
fn background(picture: &RgbImage) -> Color {
    let (width, height) = picture.dimensions();
    let border: Vec<[u8; 3]> = picture
        .enumerate_pixels()
        .filter(|&(x, y, _)| x == 0 || y == 0 || x == width - 1 || y == height - 1)
        .map(|(_, _, pixel)| pixel.0)
        .collect();
    std::array::from_fn(|i| {
        let mut values: Vec<u8> = border.iter().map(|p| p[i]).collect();
        values.sort_unstable();
        f32::from(values[values.len() / 2])
    })
}

/// Which pixels are the background's: those that hang together with the border, and
/// the holes of the piece. `far` is how far each is from the background's colour.
/// Also how far a single pixel may be from it and still be noise, 0 in a clean picture.
fn outside(width: u32, height: u32, far: impl Fn(u32, u32) -> f32) -> (Vec<bool>, f32) {
    let clean = flood(width, height, ALIKE, &far);
    // Noise is what differs around the piece, but too far away to be part of its edge.
    let from_piece = steps(width, height, 8, |i| !clean[i]);
    let mut noise: Vec<f32> = (0..width * height)
        .filter(|&i| (3..=8).contains(&from_piece[i as usize]))
        .map(|i| {
            // From the next one, not from the background's colour: a soft gradient is no noise.
            let (x, y) = (i % width, i / width);
            let side = if x + 1 < width {
                x + 1
            } else {
                x.saturating_sub(1)
            };
            (far(x, y) - far(side, y)).abs()
        })
        .collect();
    noise.sort_unstable_by(f32::total_cmp);
    let noise = noise.get(noise.len() * 9 / 10).copied().unwrap_or(0.0);
    let alike = (7.0 * noise).min(ALIKE_IN_NOISE);
    if noise == 0.0 {
        return (clean, 0.0);
    }
    let is_noisy = alike > ALIKE;
    let doubt = 2.0 * alike.max(ALIKE);
    let mut outside = if is_noisy {
        flood(width, height, alike, &far)
    } else {
        clean
    };
    // Spots that touch no piece.
    let mut seen = outside.clone();
    for start in 0..seen.len() {
        let mut spot = Vec::new();
        let mut open = vec![start];
        while let Some(i) = open.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                spot.push(i);
                open.extend(beside(width as usize, height as usize, i));
            }
        }
        let is_noise = |&i: &usize| far(i as u32 % width, i as u32 / width) <= doubt;
        if spot.len() < TINY && spot.iter().all(is_noise) {
            spot.iter().for_each(|&i| outside[i] = true);
        }
    }
    (outside, if is_noisy { doubt } else { 0.0 })
}

/// The four pixels next to one, without those that are not in the picture.
fn beside(width: usize, height: usize, i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % width, i / width);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < width).then(|| i + 1),
        (y > 0).then(|| i - width),
        (y + 1 < height).then(|| i + width),
    ]
    .into_iter()
    .flatten()
}

/// Areas no further than `alike` from the background's colour: at the border, or holes.
fn flood(width: u32, height: u32, alike: f32, far: impl Fn(u32, u32) -> f32) -> Vec<bool> {
    let mut outside = vec![false; (width * height) as usize];
    let mut seen = outside.clone();
    for start in 0..width * height {
        if seen[start as usize] {
            continue;
        }
        seen[start as usize] = true;
        let mut area = Vec::new();
        let mut open = vec![start];
        let (mut at_border, mut sum) = (false, 0.0);
        while let Some(i) = open.pop() {
            let (x, y) = (i % width, i / width);
            let distance = far(x, y);
            if distance > alike {
                continue;
            }
            area.push(i);
            sum += distance;
            at_border |= x == 0 || y == 0 || x == width - 1 || y == height - 1;
            for n in beside(width as usize, height as usize, i as usize) {
                if !seen[n] {
                    seen[n] = true;
                    open.push(n as u32);
                }
            }
        }
        let hole = area.len() >= TINY && sum / area.len() as f32 <= ALIKE_INSIDE * alike / ALIKE;
        if at_border || hole {
            area.iter().for_each(|&i| outside[i as usize] = true);
        }
    }
    outside
}

/// How many steps each pixel is from the nearest of some others; `most` + 1 for more.
fn steps(width: u32, height: u32, most: usize, is_start: impl Fn(usize) -> bool) -> Vec<usize> {
    let (width, height) = (width as usize, height as usize);
    let none = most + 1;
    let mut steps = vec![none; width * height];
    let mut last: Vec<_> = (0..steps.len()).filter(|&i| is_start(i)).collect();
    last.iter().for_each(|&i| steps[i] = 0);
    for step in 1..=most {
        let mut next = Vec::new();
        for i in last {
            for to in beside(width, height, i) {
                if steps[to] == none {
                    steps[to] = step;
                    next.push(to);
                }
            }
        }
        last = next;
    }
    steps
}

/// The same shape, `shade` times as bright.
pub fn darker(mut piece: RgbaImage, shade: f64) -> RgbaImage {
    for Rgba([r, g, b, _]) in piece.pixels_mut() {
        for v in [r, g, b] {
            *v = (f64::from(*v) * shade).round() as u8;
        }
    }
    piece
}

pub fn scaled(piece: RgbaImage, scale: f64) -> RgbaImage {
    if scale == 1.0 {
        return piece;
    }
    let [width, height] = [piece.width(), piece.height()]
        .map(|side| (f64::from(side) * scale).round().max(1.0) as u32);
    // Colours count as much as they are seen, or those of the background would come back.
    // From 0 to 1: `resize` cuts off what is above.
    let seen = Rgba32FImage::from_fn(piece.width(), piece.height(), |x, y| {
        let [r, g, b, a] = piece.get_pixel(x, y).0.map(|v| f32::from(v) / 255.0);
        Rgba([r * a, g * a, b * a, a])
    });
    let seen = imageops::resize(&seen, width, height, FilterType::Triangle);
    RgbaImage::from_fn(width, height, |x, y| {
        let [r, g, b, a] = seen.get_pixel(x, y).0;
        let [r, g, b] = [r, g, b].map(|v| (v / a.max(1e-3) * 255.0).round() as u8);
        Rgba([r, g, b, (a * 255.0).round() as u8])
    })
}

pub fn png(piece: &RgbaImage) -> Result<Vec<u8>, Failure> {
    let mut out = Cursor::new(Vec::new());
    let done = piece.write_to(&mut out, ImageFormat::Png);
    done.map_err(|e| Failure(e.to_string()))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: [u8; 3] = [30, 210, 90];
    const PIECE: [u8; 3] = [230, 190, 150];

    /// A square with a half covered column on its left, and a tiny spot of the
    /// background's colour and a hole inside.
    fn square() -> RgbImage {
        RgbImage::from_fn(60, 60, |x, y| {
            let hole = (20..30).contains(&x) && (20..30).contains(&y);
            let spot = (40..43).contains(&x) && (40..43).contains(&y);
            let half: [u8; 3] = std::array::from_fn(|i| GROUND[i].midpoint(PIECE[i]));
            Rgb(match x {
                _ if !(5..55).contains(&y) || hole || spot => GROUND,
                5 => half,
                6..55 => PIECE,
                _ => GROUND,
            })
        })
    }

    #[test]
    fn edges_get_the_color_of_the_piece() {
        let piece = cut(&square(), OFF);
        let at = |x, y| piece.get_pixel(x, y).0;
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(4, 30)[3], 0);
        let [r, g, b, a] = at(5, 30);
        assert_eq!([r, g, b], PIECE);
        assert!((127..=128).contains(&a), "{a}");
        assert_eq!(at(6, 30), [230, 190, 150, 255]);
        assert_eq!(at(25, 25)[3], 0, "hole");
        assert_eq!(at(41, 41)[3], 255, "spot");
    }

    #[test]
    fn what_lies_behind_a_thin_outline_stays() {
        for (fill, outline, ground) in [
            ([200; 3], [0; 3], [255; 3]),
            ([0, 120, 0], [0; 3], [0, 255, 0]),
            ([255, 180, 180], [255, 0, 0], [255; 3]),
        ] {
            let picture = RgbImage::from_fn(40, 40, |x, y| {
                let deep = x.min(y).min(39 - x).min(39 - y);
                Rgb(match deep {
                    0..5 => ground,
                    5 => outline,
                    _ => fill,
                })
            });
            let piece = cut(&picture, OFF);
            for (x, y) in [(6, 20), (20, 33), (6, 6), (7, 20), (20, 20)] {
                let [r, g, b, a] = piece.get_pixel(x, y).0;
                assert_eq!(([r, g, b], a), (fill, 255), "{x}, {y}");
            }
        }
    }

    /// Pale, with a dark line 3 px inside.
    #[test]
    fn a_pale_rim_stays() {
        let picture = RgbImage::from_fn(40, 40, |x, y| {
            Rgb(match x.min(y).min(39 - x).min(39 - y) {
                0..5 => [255; 3],
                8..10 => [0; 3],
                _ => [200; 3],
            })
        });
        let piece = cut(&picture, OFF);
        for x in 5..20 {
            let Rgba([r, g, b, a]) = *piece.get_pixel(x, 20);
            assert_eq!(([r, g, b], a), (picture.get_pixel(x, 20).0, 255), "{x}");
        }
    }

    /// A circle with a smooth edge, and how much of each pixel it covers.
    fn smooth(ground: impl Fn(u32) -> [u8; 3], own: [u8; 3]) -> (RgbImage, Vec<f32>) {
        let cover = |x: u32, y: u32| {
            let inside = |i: u32| {
                let [dx, dy] = [(x, i % 4), (y, i / 4)]
                    .map(|(v, part)| v as f32 + (part as f32 + 0.5) / 4.0 - 50.0);
                dx.hypot(dy) <= 30.0
            };
            (0..16).filter(|&i| inside(i)).count() as f32 / 16.0
        };
        let picture = RgbImage::from_fn(100, 100, |x, y| {
            let (ground, much) = (ground(x), cover(x, y));
            Rgb(std::array::from_fn(|i| {
                let [own, ground] = [own[i], ground[i]].map(f32::from);
                (own * much + ground * (1.0 - much)).round() as u8
            }))
        });
        let covers = (0..100 * 100).map(|i| cover(i % 100, i / 100)).collect();
        (picture, covers)
    }

    #[test]
    fn a_smooth_edge_keeps_nothing_of_the_background() {
        for (ground, own) in [
            ([0, 255, 0], PIECE),
            ([12, 10, 20], PIECE),
            ([0, 255, 0], [255; 3]),
            ([255; 3], [40, 30, 60]),
        ] {
            let (picture, covers) = smooth(|_| ground, own);
            for (pixel, cover) in cut(&picture, OFF).pixels().zip(covers) {
                let Rgba([r, g, b, a]) = *pixel;
                let off = (f32::from(a) / 255.0 - cover).abs();
                assert!(off < 0.15, "{ground:?}: {cover} {pixel:?}");
                if a > 60 {
                    let near = |(v, own): (u8, u8)| v.abs_diff(own) <= 25;
                    assert!(
                        [r, g, b].into_iter().zip(own).all(near),
                        "{ground:?}: {cover} {pixel:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_thin_line_up_to_the_edge_stays() {
        for (fill, line) in [([230, 190, 150], [180, 140, 110]), ([250; 3], [180; 3])] {
            for wide in 1..=3 {
                let picture = RgbImage::from_fn(60, 60, |x, y| {
                    Rgb(match (x, y) {
                        (30.., 10..40) if x < 30 + wide => line,
                        (10..50, 10..50) => fill,
                        _ => [0, 255, 0],
                    })
                });
                let piece = cut(&picture, OFF);
                for (x, y) in (30..30 + wide).flat_map(|x| (14..40).map(move |y| (x, y))) {
                    let [r, g, b] = line;
                    assert_eq!(piece.get_pixel(x, y).0, [r, g, b, 255], "{x}, {y}");
                }
            }
        }
    }

    #[test]
    fn a_pointed_tip_keeps_nothing_of_the_background() {
        // A strand that ends in a point, slanted, and how much of each pixel it covers.
        let own = [90.0, 50.0, 30.0];
        let covered = |x: u32, y: u32| {
            let middle = 20.0 + y as f32 / 4.0;
            let half = (90.0 - y as f32) / 50.0;
            let [from, to] = [middle - half, middle + half];
            (to.min(x as f32 + 1.0) - from.max(x as f32)).clamp(0.0, 1.0)
        };
        for plain in [[0.0, 255.0, 0.0], [255.0, 0.0, 255.0]] {
            let picture = RgbImage::from_fn(70, 100, |x, y| {
                let part = if y < 10 { 0.0 } else { covered(x, y) };
                let mix = |i| f32::round(plain[i] + (own[i] - plain[i]) * part) as u8;
                Rgb(std::array::from_fn(mix))
            });
            for (x, y, &Rgba([r, g, b, a])) in cut(&picture, OFF).enumerate_pixels() {
                let off = minus([r, g, b].map(f32::from), own);
                let part = if y < 10 { 0.0 } else { covered(x, y) };
                assert!(a < 40 || size(off) < 30.0, "{x}, {y}: {r} {g} {b} {a}");
                assert!(
                    (f32::from(a) / 255.0 - part).abs() < 0.2,
                    "{x}, {y}: {a} {part}"
                );
            }
        }
    }

    #[test]
    fn single_specks_of_a_faint_noise_go() {
        // Most of the noise is faint, but a few pixels differ by more than is alike.
        let picture = RgbImage::from_fn(60, 60, |x, y| {
            Rgb(match (x, y) {
                (20..40, 20..40) => [230, 190, 150],
                // Not beside the piece, where they may be part of its edge.
                (..16 | 44.., _) if x % 9 == 5 && y % 7 == 5 => [25, 232, 15],
                _ => [0, 255 - (x + y) as u8 % 2, 0],
            })
        });
        for (x, y, pixel) in cut(&picture, OFF_IN_LOSSY).enumerate_pixels() {
            let inside = (20..40).contains(&x) && (20..40).contains(&y);
            assert_eq!(pixel.0[3], if inside { 255 } else { 0 }, "{x}, {y}");
        }
    }

    #[test]
    fn a_narrow_gap_keeps_nothing_of_the_background() {
        // How much of a pixel lies in a gap from the top, slanted and ever narrower.
        let gap = |x: u32, y: u32| {
            let [middle, wide] = [30.0 + y as f32 / 9.0, 2.6 - y as f32 / 25.0];
            let [from, to] = [middle - wide / 2.0, middle + wide / 2.0];
            (to.min(x as f32 + 1.0) - from.max(x as f32)).clamp(0.0, 1.0)
        };
        let ground = [0, 255, 0];
        let picture = RgbImage::from_fn(70, 90, |x, y| {
            let inside = (5..65).contains(&x) && (5..85).contains(&y);
            let much = if inside { 1.0 - gap(x, y) } else { 0.0 };
            Rgb(std::array::from_fn(|i| {
                let [own, ground] = [PIECE[i], ground[i]].map(f32::from);
                (own * much + ground * (1.0 - much)).round() as u8
            }))
        });
        for (x, y, &Rgba([r, g, b, a])) in cut(&picture, OFF).enumerate_pixels() {
            let near = |(v, own): (u8, u8)| v.abs_diff(own) <= 30;
            let is_own = [r, g, b].into_iter().zip(PIECE).all(near);
            assert!(a < 60 || is_own, "{x}, {y}: {r} {g} {b} {a}");
        }
    }

    #[test]
    fn a_soft_gradient_behind_it_takes_nothing_off_a_piece() {
        for own in [PIECE, [228, 214, 200]] {
            let (picture, covers) = smooth(|x| [239 + (x * 4 / 25) as u8; 3], own);
            for (pixel, cover) in cut(&picture, OFF).pixels().zip(covers) {
                assert!(cover < 1.0 || pixel[3] > 200, "{pixel:?}");
                assert!(cover > 0.0 || pixel[3] < 50, "{pixel:?}");
            }
        }
    }

    #[test]
    fn a_shaded_rim_stays() {
        let round = |ground: u8, rim: f32, middle: f32| {
            RgbImage::from_fn(80, 80, |x, y| {
                let [dx, dy] = [x, y].map(|v| v as f32 - 39.5);
                let far = dx.hypot(dy) / 30.0;
                let high = (1.0 - far * far).max(0.0).sqrt();
                let value = (rim + (middle - rim) * high) as u8;
                Rgb([if far < 1.0 { value } else { ground }; 3])
            })
        };
        for picture in [round(255, 200.0, 110.0), round(0, 90.0, 230.0)] {
            let piece = cut(&picture, OFF);
            for (x, y, &Rgba([r, .., a])) in piece.enumerate_pixels() {
                let [dx, dy] = [x, y].map(|v| v as f32 - 39.5);
                let inside = dx.hypot(dy) < 30.0;
                assert!(if inside { a > 190 } else { a == 0 }, "{x}, {y}: {r} {a}");
            }
        }
    }

    #[test]
    fn noise_of_a_jpeg_is_no_piece() {
        let limb = RgbImage::from_fn(120, 120, |x, y| {
            let [dx, dy] = [x, y].map(|v| v as f32 - 59.5);
            let far = (dx + dy / 3.0).hypot(dy);
            Rgb(match far {
                0.0..8.0 | 40.0.. => GROUND,
                8.0..36.0 => PIECE,
                _ => [45, 30, 60],
            })
        });
        let mut bytes = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 70);
        limb.write_with_encoder(encoder).unwrap();
        let piece = cut(
            &image::load_from_memory(&bytes).unwrap().into_rgb8(),
            OFF_IN_LOSSY,
        );
        for (x, y, pixel) in piece.enumerate_pixels() {
            let [dx, dy] = [x, y].map(|v| v as f32 - 59.5);
            let far = (dx + dy / 3.0).hypot(dy);
            match far {
                0.0..4.0 | 46.0.. => assert!(pixel[3] < 30, "{x}, {y}: {pixel:?}"),
                12.0..32.0 => assert_eq!(pixel[3], 255, "{x}, {y}"),
                _ => {}
            }
        }
    }

    /// As in a JPEG: each pixel has its own brightness, but the tint of a larger spot.
    fn blurred(sharp: &RgbImage) -> RgbImage {
        let bright = |[r, g, b]: [u8; 3]| dot([r, g, b].map(f32::from), [0.299, 0.587, 0.114]);
        let (width, height) = sharp.dimensions();
        RgbImage::from_fn(width, height, |x, y| {
            let mut mean = [0.0; 3];
            for (dx, dy) in (0..3).flat_map(|dy| (0..3).map(move |dx| (dx, dy))) {
                let u = (x + dx).saturating_sub(1).min(width - 1);
                let v = (y + dy).saturating_sub(1).min(height - 1);
                let near = sharp.get_pixel(u, v).0;
                (0..3).for_each(|i| mean[i] += f32::from(near[i]) / 9.0);
            }
            let more = bright(sharp.get_pixel(x, y).0) - dot(mean, [0.299, 0.587, 0.114]);
            Rgb(mean.map(|v| (v + more).round() as u8))
        })
    }

    #[test]
    fn colors_cut_off_by_a_jpeg_leave_no_specks() {
        let own = [240, 200, 170];
        let (picture, _) = smooth(|_| [255, 0, 255], own);
        let picture = blurred(&picture);
        let specks = |off| {
            let piece = cut(&picture, off);
            let is_speck = |p: &&Rgba<u8>| p[3] > 200 && p[1] < 170;
            piece.pixels().filter(is_speck).count()
        };
        assert!(specks(OFF) > 10, "{}", specks(OFF));
        assert!(specks(OFF_IN_LOSSY) < 3, "{}", specks(OFF_IN_LOSSY));
    }

    #[test]
    fn a_black_outline_stays_in_a_jpeg_on_blue() {
        let far = |x: u32, y: u32| (x as f32 - 39.5).hypot(y as f32 - 39.5);
        let sharp = RgbImage::from_fn(80, 80, |x, y| {
            Rgb(match far(x, y) {
                ..28.0 => [232, 190, 150],
                28.0..31.0 => [0; 3],
                _ => [0, 0, 255],
            })
        });
        let piece = cut(&blurred(&sharp), OFF_IN_LOSSY);
        for (x, y, pixel) in piece.enumerate_pixels() {
            if (29.0..30.0).contains(&far(x, y)) {
                assert!(pixel[3] > 150 && pixel[0] < 130, "{x}, {y}: {pixel:?}");
            }
        }
    }

    #[test]
    fn blurred_colors_leave_no_fringe() {
        let piece = cut(&blurred(&square()), OFF_IN_LOSSY);
        assert_eq!(piece.get_pixel(0, 30)[3], 0);
        assert_eq!(piece.get_pixel(12, 30).0, [230, 190, 150, 255]);
        for (x, y, &Rgba([r, g, b, a])) in piece.enumerate_pixels() {
            // The spot is part of the piece.
            if a > 60 && !((36..47).contains(&x) && (36..47).contains(&y)) {
                let off = [r, g, b].into_iter().zip(PIECE).map(|(v, w)| v.abs_diff(w));
                assert!(off.max() <= Some(45), "{x}, {y}: {r} {g} {b} {a}");
            }
        }
    }

    #[test]
    fn a_smaller_piece_keeps_its_colors() {
        let small = scaled(cut(&square(), OFF), 0.25);
        assert_eq!(small.dimensions(), (15, 15));
        assert_eq!(small.get_pixel(3, 11).0, [230, 190, 150, 255]);
        for Rgba([r, g, b, a]) in small.pixels() {
            if *a > 8 {
                let off = [*r, *g, *b]
                    .into_iter()
                    .zip(PIECE)
                    .map(|(v, w)| v.abs_diff(w));
                // The spot is part of the piece.
                assert!(off.max() <= Some(90), "{r} {g} {b} {a}");
            }
        }
    }

    #[test]
    fn the_far_copy_has_the_same_shape_and_is_darker() {
        let piece = cut(&square(), OFF);
        let far = darker(piece.clone(), 0.5);
        for (Rgba(near), Rgba(far)) in piece.pixels().zip(far.pixels()) {
            assert_eq!(near[3], far[3]);
            for i in 0..3 {
                assert_eq!(far[i], near[i].div_ceil(2));
            }
        }
    }
}
