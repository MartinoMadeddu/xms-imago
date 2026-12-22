//! Reading an animated binary cache frame by frame costs about the same at
//! every frame: n frames cost about n times one, not n times n (as when an
//! attribute's every sample was decoded for each read). Timed, so ignored:
//! `cargo test -p xms-usd --release --test animated_usdc_speed -- --ignored --nocapture`.

use openusd::usd::{Stage, TimeCode};
use openusd::vt::Value;
use std::fmt::Write;
use std::time::Instant;

/// A mesh's points, `points` of them, at frames 1 to `frames`, as usdc.
fn cache(frames: usize, points: usize) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("xms-usdc-speed-{}-{frames}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("#usda 1.0\n(\n    defaultPrim = \"Cloud\"\n)\n\ndef Points \"Cloud\"\n{\n    point3f[] points.timeSamples = {\n");
    for f in 1..=frames {
        write!(text, "        {f}: [").unwrap();
        for i in 0..points {
            write!(text, "({}, {f}, 0),", i as f32 * 0.01).unwrap();
        }
        text.push_str("],\n");
    }
    text.push_str("    }\n}\n");
    let usda = dir.join("cloud.usda");
    std::fs::write(&usda, text).unwrap();
    let usdc = dir.join("cloud.usdc");
    Stage::open(usda.to_str().unwrap())
        .unwrap()
        .root_layer()
        .export(usdc.to_str().unwrap())
        .unwrap();
    usdc
}

/// Seconds to read the points at every frame, in a stage opened fresh.
fn read_every_frame(path: &std::path::Path, frames: usize) -> f64 {
    let stage = Stage::open(path.to_str().unwrap()).unwrap();
    let points = stage.prim("/Cloud").unwrap().attribute("points");
    let start = Instant::now();
    for f in 1..=frames {
        match points.get_at::<Value>(TimeCode::new(f as f64)).unwrap() {
            Some(Value::Vec3fVec(p)) => assert_eq!(p[0].y, f as f32),
            other => panic!("{other:?}"),
        }
    }
    start.elapsed().as_secs_f64()
}

#[test]
#[ignore]
fn animated_usdc_reads_in_linear_time() {
    let (short, long) = (25, 100);
    let a = read_every_frame(&cache(short, 20_000), short);
    let b = read_every_frame(&cache(long, 20_000), long);
    println!(
        "{short} frames: {a:.3} s ({:.2} ms a frame); {long} frames: {b:.3} s ({:.2} ms a frame)",
        a * 1e3 / short as f64,
        b * 1e3 / long as f64
    );
    // Four times the frames: about four times the time, not sixteen.
    assert!(b / a < 8.0, "reading {long} frames took {:.1} times {short}", b / a);
}
