//! An image file read for playback: the beauty (RGBA) only, packed four
//! values a pixel ready for the GPU, made smaller by a whole factor as it is
//! read (proxy playback). OpenEXRs become half floats (8 bytes a pixel), 8-bit
//! files stay bytes (4); 16-bit and float ones become half floats. Values as
//! the file stores them, as `read` gives them.
//!
//! Decoding runs on the calling thread only (never rayon's pool), so the
//! playback cache's own threads decode frames side by side without taking
//! cores from anything else.

use std::path::Path;

/// RGBA, interleaved, a row after another from the top.
#[derive(Clone, Debug, PartialEq)]
pub enum Pixels {
    /// Half floats, as their bits.
    Half(Vec<u16>),
    Byte(Vec<u8>),
}

/// The beauty of an image file, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    /// Its pixels' size (made smaller by `div`).
    pub width: usize,
    pub height: usize,
    /// The size, data window corner and display window of the file's image
    /// at full size: shown where the full image would be.
    pub full: (usize, usize),
    pub origin: (i32, i32),
    pub frame: (i32, i32, usize, usize),
    pub pixels: Pixels,
}

impl Packed {
    /// What it takes in memory.
    pub fn bytes(&self) -> usize {
        match &self.pixels {
            Pixels::Half(v) => v.len() * 2,
            Pixels::Byte(v) => v.len(),
        }
    }
}

fn half(v: f32) -> u16 {
    exr::prelude::f16::from_f32(v).to_bits()
}

/// `path`'s beauty, each output pixel the mean of a `div` × `div` square of
/// the file's (1: as it is). A mipmapped EXR reads its level of that size
/// instead.
pub fn read_packed(path: &Path, div: usize) -> Result<Packed, String> {
    let div = div.max(1);
    let exr = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exr"));
    let r = if exr {
        read_exr(path, div)
    } else {
        read_other(path, div)
    };
    r.map_err(|e| format!("{}: {e}", path.display()))
}

/// The first part with R, G and B (else Y, as grey), its alpha if any, read
/// block by block: only that part's chunks, at the mip level of the size
/// asked when the file has one, else averaged down as each block arrives.
fn read_exr(path: &Path, div: usize) -> Result<Packed, String> {
    use exr::block::{self, reader::ChunksReader};
    use exr::meta::attribute::{LevelMode, SampleType};
    use exr::meta::BlockDescription;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let reader = block::read(std::io::BufReader::new(file), false).map_err(|e| e.to_string())?;
    let headers = reader.headers().to_vec();
    let named = |h: &exr::meta::header::Header, n: &str| h.channels.list.iter().position(|c| c.name.eq(n));
    let (layer, rgba) = headers
        .iter()
        .enumerate()
        .find_map(|(i, h)| {
            let (r, g, b) = (named(h, "R")?, named(h, "G")?, named(h, "B")?);
            Some((i, [Some(r), Some(g), Some(b), named(h, "A")]))
        })
        .or_else(|| {
            let h = headers.first()?;
            let y = named(h, "Y").unwrap_or(0);
            Some((0, [Some(y), Some(y), Some(y), named(h, "A")]))
        })
        .ok_or("no image in it")?;
    let header = &headers[layer];
    if header.deep {
        return Err("deep images are not played".into());
    }
    let full = header.layer_size;
    let pos = header.own_attributes.layer_position;
    let dw = headers[0].shared_attributes.display_window;
    // A mip level of the size asked, when there is one; else level 0
    // averaged down by `div`.
    let (level, size, k) = match header.blocks {
        BlockDescription::Tiles(t) if t.level_mode != LevelMode::Singular && div > 1 => {
            let want = div.trailing_zeros() as usize;
            let levels: Vec<(usize, exr::math::Vec2<usize>)> =
                exr::meta::mip_map_levels(t.rounding_mode, full).collect();
            match levels.iter().find(|(i, _)| *i == want) {
                Some(&(i, s)) => (exr::math::Vec2(i, i), s, 1),
                None => (exr::math::Vec2(0, 0), full, div),
            }
        }
        _ => (exr::math::Vec2(0, 0), full, div),
    };
    let (ow, oh) = (size.width().div_ceil(k), size.height().div_ceil(k));
    let types: Vec<SampleType> = header.channels.list.iter().map(|c| c.sample_type).collect();
    // Which of R, G, B, A each channel of the part is (Y is all three)
    let roles: Vec<[bool; 4]> = (0..types.len())
        .map(|c| std::array::from_fn(|s| rgba[s] == Some(c)))
        .collect();
    let alpha = rgba[3].is_some();
    let chunks = reader
        .filter_chunks(false, |_, _, b| b.layer == layer && b.level == level)
        .map_err(|e| e.to_string())?;
    let channels = header.channels.clone();
    let out = if k == 1 {
        // As it is: each sample written once, a half's bits as they are
        let mut out = vec![0u16; ow * oh * 4];
        if !alpha {
            let one = half(1.0);
            out.chunks_exact_mut(4).for_each(|p| p[3] = one);
        }
        chunks
            .decompress_sequential(false, |_, b| {
                for line in b.lines(&channels) {
                    let at = line.location;
                    let role = roles[at.channel];
                    if !role.iter().any(|r| *r) || at.position.y() >= oh {
                        continue;
                    }
                    let row = at.position.y() * ow + at.position.x();
                    let mut put = |i: usize, bits: u16| {
                        let px = (row + i) * 4;
                        for s in 0..4 {
                            if role[s] {
                                out[px + s] = bits;
                            }
                        }
                    };
                    match types[at.channel] {
                        SampleType::F16 => {
                            for (i, v) in line.read_samples::<exr::prelude::f16>().enumerate() {
                                put(i, v?.to_bits());
                            }
                        }
                        SampleType::F32 => {
                            for (i, v) in line.read_samples::<f32>().enumerate() {
                                put(i, half(v?));
                            }
                        }
                        SampleType::U32 => {
                            for (i, v) in line.read_samples::<u32>().enumerate() {
                                put(i, half(v? as f32));
                            }
                        }
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        out
    } else {
        // Averaged down: each output pixel the mean of the ones it covers
        let mut sum = vec![0f32; ow * oh * 4];
        let mut count = vec![0u16; ow * oh];
        chunks
            .decompress_sequential(false, |_, b| {
                for line in b.lines(&channels) {
                    let at = line.location;
                    let role = roles[at.channel];
                    let y = at.position.y() / k;
                    if !role.iter().any(|r| *r) || y >= oh {
                        continue;
                    }
                    let first = role[0];
                    let mut put = |i: usize, v: f32| {
                        let x = (at.position.x() + i) / k;
                        if x < ow {
                            let px = y * ow + x;
                            for s in 0..4 {
                                if role[s] {
                                    sum[px * 4 + s] += v;
                                }
                            }
                            if first {
                                count[px] += 1;
                            }
                        }
                    };
                    match types[at.channel] {
                        SampleType::F16 => {
                            for (i, v) in line.read_samples::<exr::prelude::f16>().enumerate() {
                                put(i, v?.to_f32());
                            }
                        }
                        SampleType::F32 => {
                            for (i, v) in line.read_samples::<f32>().enumerate() {
                                put(i, v?);
                            }
                        }
                        SampleType::U32 => {
                            for (i, v) in line.read_samples::<u32>().enumerate() {
                                put(i, v? as f32);
                            }
                        }
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        let mut out = vec![0u16; ow * oh * 4];
        for (px, n) in count.iter().enumerate() {
            let n = (*n).max(1) as f32;
            for c in 0..4 {
                let v = if c == 3 && !alpha { 1.0 } else { sum[px * 4 + c] / n };
                out[px * 4 + c] = half(v);
            }
        }
        out
    };
    Ok(Packed {
        width: ow,
        height: oh,
        full: (full.width(), full.height()),
        origin: (pos.x(), pos.y()),
        frame: (dw.position.x(), dw.position.y(), dw.size.width(), dw.size.height()),
        pixels: Pixels::Half(out),
    })
}

/// Another format: 8-bit ones as bytes, the rest as half floats, averaged
/// down by `div`.
fn read_other(path: &Path, div: usize) -> Result<Packed, String> {
    let img = ::image::open(path).map_err(|e| e.to_string())?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (ow, oh) = (w.div_ceil(div), h.div_ceil(div));
    let eight = matches!(
        img.color(),
        ::image::ColorType::L8 | ::image::ColorType::La8 | ::image::ColorType::Rgb8 | ::image::ColorType::Rgba8
    );
    let pixels = if eight {
        let src = img.to_rgba8().into_raw();
        if div == 1 {
            Pixels::Byte(src)
        } else {
            Pixels::Byte(shrink_bytes(&src, w, h, div))
        }
    } else {
        let src = img.to_rgba32f().into_raw();
        let v = if div == 1 { src } else { shrink(&src, w, h, div) };
        Pixels::Half(v.iter().map(|&x| half(x)).collect())
    };
    Ok(Packed {
        width: ow,
        height: oh,
        full: (w, h),
        origin: (0, 0),
        frame: (0, 0, w, h),
        pixels,
    })
}

/// RGBA bytes `w` × `h`, each output pixel the mean of a `div` square.
fn shrink_bytes(src: &[u8], w: usize, h: usize, div: usize) -> Vec<u8> {
    let (ow, oh) = (w.div_ceil(div), h.div_ceil(div));
    let mut sum = vec![0u32; ow * oh * 4];
    let mut n = vec![0u32; ow * oh];
    for y in 0..h {
        let (oy, row) = (y / div, &src[y * w * 4..(y + 1) * w * 4]);
        for (x, p) in row.chunks_exact(4).enumerate() {
            let o = oy * ow + x / div;
            for c in 0..4 {
                sum[o * 4 + c] += p[c] as u32;
            }
            n[o] += 1;
        }
    }
    sum.iter()
        .enumerate()
        .map(|(i, v)| ((v + n[i / 4] / 2) / n[i / 4].max(1)) as u8)
        .collect()
}

/// RGBA values `w` × `h`, each output pixel the mean of a `div` square.
fn shrink(src: &[f32], w: usize, h: usize, div: usize) -> Vec<f32> {
    let (ow, oh) = (w.div_ceil(div), h.div_ceil(div));
    let mut sum = vec![0f32; ow * oh * 4];
    let mut n = vec![0f32; ow * oh];
    for y in 0..h {
        let oy = y / div;
        for x in 0..w {
            let o = oy * ow + x / div;
            for c in 0..4 {
                sum[o * 4 + c] += src[(y * w + x) * 4 + c];
            }
            n[o] += 1.0;
        }
    }
    for (o, n) in n.iter().enumerate() {
        for c in 0..4 {
            sum[o * 4 + c] /= n.max(1.0);
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG read as bytes, and at ½ each pixel the mean of four.
    #[test]
    fn an_eight_bit_file_stays_bytes_and_shrinks_by_its_mean() {
        let dir = std::env::temp_dir().join(format!("xms-packed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("a.png");
        let img = ::image::RgbaImage::from_fn(4, 2, |x, _| {
            ::image::Rgba([if x % 2 == 0 { 0 } else { 200 }, 10, 20, 255])
        });
        img.save(&png).unwrap();
        let p = read_packed(&png, 1).unwrap();
        assert_eq!((p.width, p.height, p.full), (4, 2, (4, 2)));
        assert!(matches!(&p.pixels, Pixels::Byte(v) if v[..8] == [0, 10, 20, 255, 200, 10, 20, 255]));
        let q = read_packed(&png, 2).unwrap();
        assert_eq!((q.width, q.height, q.full), (2, 1, (4, 2)));
        assert!(matches!(&q.pixels, Pixels::Byte(v) if v[..4] == [100, 10, 20, 255]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An EXR as half floats, its display window kept, alpha 1 when it has
    /// none; at ½, the mean of each square.
    #[test]
    fn an_exr_becomes_half_floats() {
        use exr::prelude::*;
        let dir = std::env::temp_dir().join(format!("xms-packed-exr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.exr");
        write_rgb_file(&path, 4, 2, |x, _| (x as f32, 0.5, 0.25)).unwrap();
        let p = read_packed(&path, 1).unwrap();
        assert_eq!((p.width, p.height, p.frame), (4, 2, (0, 0, 4, 2)));
        let Pixels::Half(v) = &p.pixels else { panic!("half") };
        let at = |i: usize| f16::from_bits(v[i]).to_f32();
        assert_eq!([at(4), at(5), at(6), at(7)], [1.0, 0.5, 0.25, 1.0]);
        let q = read_packed(&path, 2).unwrap();
        let Pixels::Half(v) = &q.pixels else { panic!("half") };
        assert_eq!((q.width, q.height), (2, 1));
        assert_eq!(f16::from_bits(v[4]).to_f32(), 2.5, "the mean of x = 2 and 3");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
