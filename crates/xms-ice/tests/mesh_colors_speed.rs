//! How long Mesh Colors' pieces take on a 160 by 160 grid, 20 across, at
//! density 10, and its paint read on an 80 by 80 one. Timed, so ignored:
//! `cargo test -p xms-ice --release --test mesh_colors_speed -- --ignored --nocapture`.

use std::sync::Arc;
use std::time::Instant;
use xms_geo::mesh_colors::{level_for, Layout, MeshColors};
use xms_geo::Geo;

fn grid(n: usize, size: f32) -> Geo {
    let mut pts = vec![];
    for j in 0..=n {
        for i in 0..=n {
            pts.push([i as f32 * size / n as f32, 0.0, j as f32 * size / n as f32]);
        }
    }
    let (mut counts, mut idx) = (vec![], vec![]);
    for j in 0..n {
        for i in 0..n {
            let a = (j * (n + 1) + i) as u32;
            counts.push(4);
            idx.extend([a, a + n as u32 + 1, a + n as u32 + 2, a + 1]);
        }
    }
    Geo::from_polygons(pts, counts, idx)
}

fn levels(g: &Geo, density: f32) -> Vec<u8> {
    let xms_geo::Topology::Mesh { counts, indices, .. } = &g.topology else {
        panic!()
    };
    let mut first = 0;
    counts
        .iter()
        .map(|&n| {
            let c: Vec<[f32; 3]> = indices[first..first + n as usize]
                .iter()
                .map(|&i| g.points()[i as usize])
                .collect();
            first += n as usize;
            level_for(&c, density, 5)
        })
        .collect()
}

fn time<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    println!("{what:40} {:8.1} ms", t.elapsed().as_secs_f64() * 1e3);
    out
}

#[test]
#[ignore]
fn mesh_colors_speed() {
    let fine = grid(160, 20.0);
    let lv = time("levels (160)", || levels(&fine, 10.0));
    let layout = Arc::new(time("Layout::new (160)", || {
        Layout::new(&fine.topology, fine.point_count(), lv.clone()).unwrap()
    }));
    println!("samples: {}, level {}", layout.len(), lv[0]);
    let pts: Vec<f32> = (0..fine.point_count()).map(|i| (i % 7) as f32 / 7.0).collect();
    let m = time("from_points", || MeshColors::from_points(layout.clone(), &pts));
    let (mut uv, mut tri) = (vec![], vec![]);
    let mut vertices = 0;
    time("grids (positions, triangles)", || {
        for f in 0..layout.faces() {
            layout.grid(f, &mut uv, &mut tri);
            for p in &uv {
                std::hint::black_box(layout.position(fine.points(), f, *p));
            }
            vertices += uv.len();
        }
    });
    time("colours (value_at per grid point)", || {
        for f in 0..layout.faces() {
            layout.grid(f, &mut uv, &mut tri);
            for p in &uv {
                std::hint::black_box(m.value_at(f, *p));
            }
        }
    });
    println!("grid points drawn: {vertices}");
    // Read on a coarser mesh over the same ground.
    let coarse = grid(80, 20.0);
    let lc = levels(&coarse, 10.0);
    let lay2 = Arc::new(Layout::new(&coarse.topology, coarse.point_count(), lc.clone()).unwrap());
    println!("coarse samples: {}, level {}", lay2.len(), lc[0]);
    let mut at = vec![[0.0f32; 3]; lay2.len()];
    let mut s = vec![];
    for f in 0..lay2.faces() {
        lay2.samples(f, &mut s);
        for &(i, p) in &s {
            at[i] = lay2.position(coarse.points(), f, p);
        }
    }
    let found = time("closest_places (transfer search)", || {
        xms_ice::closest_places(&fine, &at)
    });
    time("read at the places found", || {
        for x in found.iter().flatten() {
            std::hint::black_box(m.value_at(x.0 as usize, x.1));
        }
    });
}
