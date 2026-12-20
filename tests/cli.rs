use image::{Rgb, RgbImage};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

const CONFIG: &str = r##"
[canvas]
width = 160
height = 96
ground = "#ffffff"
grain = 0.12

[medium]
wetness = 1.0
thickness = 1.0
viscosity = 0.4
pickup = 1.0

[palette]
blue = "#002185"
yellow = "#FCD300"
black = "#000000"

[brushes.pen]
width = 14
bristles = 54
spread = 0.1
stiffness = 0.7
capacity = 1.0
"##;

fn run(source: &str, config: &str) -> (RgbImage, RgbImage) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nighthawk.toml"), config).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_nighthawk"))
        .current_dir(dir.path())
        .args(["render", "-", "-o", "color.png", "--height", "height.png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    let read = |p: &str| image::open(dir.path().join(p)).unwrap().to_rgb8();
    (read("color.png"), read("height.png"))
}

#[test]
fn wet_blue_is_carried_beyond_a_crossing_but_dry_blue_stays_put() {
    let paint = |dry: f32| {
        run(&format!("brush pen\nload blue 1\nstroke 50 0 -> 50 96\ndry {dry}\nload yellow 1\nstroke 1 44 -> 145 44"),CONFIG).0
    };
    let wet = paint(0.);
    let dry = paint(1.);
    let wet_red = wet.get_pixel(71, 44)[0];
    let dry_red = dry.get_pixel(71, 44)[0];
    assert!(dry_red > 220);
    assert!(wet_red + 40 < dry_red);
    assert_eq!(wet.get_pixel(50, 20), dry.get_pixel(50, 20));
}

#[test]
fn repeat_offsets_place_marks_and_pressure_spreads_paint() {
    let (img, h) = run(
        "brush pen\nrepeat 3 offset 0 32 {\n load black 1\n stroke 10 16 0.12 -> 145 16 1\n}",
        CONFIG,
    );
    for y in [16, 48, 80] {
        assert!(img.get_pixel(102, y)[0] < 60);
        assert!(h.get_pixel(102, y)[0] > 0);
        assert_eq!(img.get_pixel(102, y - 14), &Rgb([255; 3]));
        assert_eq!(h.get_pixel(102, y - 14), &Rgb([0; 3]));
    }
    let width = |x| (0..32).filter(|&y| img.get_pixel(x, y)[0] < 160).count();
    assert!(width(130) > 2 * width(21));
}

#[test]
fn partial_drying_preserves_the_image() {
    let s = "brush pen\nload blue 0.6\nstroke 7 20 -> 100 52";
    let (a, h) = run(s, CONFIG);
    let (b, dried) = run(&format!("{s}\ndry 0.6"), CONFIG);
    assert_eq!(h, dried);
    assert!(
        a.as_raw()
            .iter()
            .zip(b.as_raw())
            .all(|(x, y)| x.abs_diff(*y) <= 1)
    );
}

#[test]
fn the_same_seed_replays_and_a_new_seed_changes_the_marks() {
    let paint = |seed| {
        run(
            &format!(
                "seed {seed}\nbrush pen\nrepeat 4 scatter 20 15 jitter 5 {{\nload black 0.7\nstroke 30 35 -> 115 53\n}}"
            ),
            CONFIG,
        )
    };
    let first = paint(18);
    assert_eq!(first, paint(18));
    assert_ne!(first.0, paint(19).0);
}

#[test]
fn wrap_continues_a_stroke_across_each_edge() {
    let s = "brush pen\nload black 1\nstroke 125 18 -> 180 18\nstroke 26 -20 -> 26 12";
    let (clip, _) = run(s, CONFIG);
    let (wrap, _) = run(s, &CONFIG.replace("[canvas]", "[canvas]\nwrap = true"));
    for (x, y) in [(7, 18), (26, 87)] {
        assert_eq!(clip.get_pixel(x, y), &Rgb([255; 3]));
        assert!(wrap.get_pixel(x, y)[0] < 40);
    }
}

#[test]
fn brush_load_runs_out_and_can_be_replenished() {
    let (img, _) = run(
        "brush pen\nload black 0.2\nrepeat 5 offset 0 16 {\nstroke 0 8 -> 159 8\n}\nload black 1\nstroke 0 88 -> 159 88",
        CONFIG,
    );
    assert!(img.get_pixel(18, 8)[0] < 200);
    assert_eq!(img.get_pixel(18, 72), &Rgb([255; 3]));
    assert!(img.get_pixel(18, 88)[0] < 50);
}

#[test]
fn unknown_pigment_is_rejected_before_painting() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nighthawk.toml"), CONFIG).unwrap();
    fs::write(
        dir.path().join("bad.nh"),
        "brush pen\nload blue 1\nstroke 0 0 -> 13 40\nload red 1",
    )
    .unwrap();
    for command in ["check", "render"] {
        let output = Command::new(env!("CARGO_BIN_EXE_nighthawk"))
            .current_dir(dir.path())
            .args([command, "bad.nh", "-c", "nighthawk.toml"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let msg = String::from_utf8(output.stderr).unwrap();
        assert!(msg.contains("line 4") && msg.contains("red"));
    }
    assert!(!dir.path().join("painting.png").exists());
}

#[test]
fn blue_and_yellow_make_green() {
    let (img, _) = run(
        "brush pen\nload blue 1\nmix yellow 0.5\nstroke 10 35 -> 130 35",
        CONFIG,
    );
    let [r, g, b] = img.get_pixel(80, 35).0;
    assert!(g > r && g > b, "expected green, saw {r}, {g}, {b}");
}

#[test]
fn rewet_restores_flow_but_cannot_replace_spent_pigment() {
    let config = CONFIG.replace(
        "[medium]",
        "[medium]\ndrying_distance = 28\ncoagulation = 0.8",
    );
    let src = "brush pen\nload black 1\nstroke 5 16 -> 155 16\nstroke 5 45 -> 155 45\nrewet 1\nstroke 5 76 -> 155 76";
    let (img, _) = run(src, &config);
    let ink = |y| {
        (8..34)
            .map(|x| u32::from(255 - img.get_pixel(x, y)[0]))
            .sum::<u32>()
    };
    assert!(ink(16) > 3000);
    assert!(ink(45) < ink(16) / 4);
    assert!(ink(76) > ink(16) / 2);

    let (_, height) = run(
        "brush pen\nload black 0.04\nstroke 1 24 -> 158 24\nrewet 1\nstroke 1 65 -> 158 65",
        CONFIG,
    );
    assert!(height.rows().skip(48).flatten().all(|p| p[0] == 0));
}

#[test]
fn lifted_and_clipped_travel_does_not_dry_the_brush() {
    let c = CONFIG.replace("[medium]", "[medium]\ndrying_distance = 15");
    let (img, _) = run(
        "brush pen\nload black 1\nstroke 0 -50 -> 148 -50\nstroke 0 32 0 -> 155 32 0\nstroke 5 65 -> 144 65",
        &c,
    );
    assert!(img.get_pixel(10, 65)[0] < 70);
    assert!(img.get_pixel(140, 65)[0] > 230);
}

#[test]
fn edge_on_paints_a_narrower_line_than_the_flat_face() {
    let src = "brush pen\nload black 1\nangle 90\nstroke 4 18 -> 156 18\nload black 1\nstroke 4 50 0.7 0 -> 156 50 0.7 0";
    let (_, height) = run(src, CONFIG);
    let width = |y: u32| {
        (y - 14..y + 14)
            .filter(|&row| height.get_pixel(80, row)[0] > 0)
            .count()
    };
    assert!(width(18) > 0);
    assert!(width(50) > 2 * width(18));
}

#[test]
fn another_pass_builds_relief_over_dry_paint() {
    let src = "brush pen\nload black 1\nstroke 6 42 -> 151 42";
    let (_, one) = run(src, CONFIG);
    let (_, two) = run(&format!("{src}\ndry 1\n{src}"), CONFIG);
    let total = |img: &RgbImage| img.iter().copied().map(u64::from).sum::<u64>();
    assert!(total(&two) > total(&one));
}

#[test]
fn export_clips_all_outputs_to_uv_islands() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nighthawk.toml"), CONFIG).unwrap();
    fs::write(
        dir.path().join("mark.nh"),
        "brush pen\nload blue 1\nstroke 0 48 -> 159 48",
    )
    .unwrap();
    let mask =
        image::GrayImage::from_fn(160, 96, |x, _| image::Luma([if x < 60 { 0 } else { 255 }]));
    mask.save(dir.path().join("mask.png")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_nighthawk"))
        .current_dir(dir.path())
        .args([
            "render",
            "mark.nh",
            "--mask",
            "mask.png",
            "--height",
            "height.png",
            "--lit",
            "lit.png",
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    for file in ["painting.png", "lit.png"] {
        let image = image::open(dir.path().join(file)).unwrap().to_rgba8();
        assert_eq!(image.get_pixel(40, 48)[3], 0);
        assert_eq!(image.get_pixel(90, 48)[3], 255);
    }
    let h = image::open(dir.path().join("height.png"))
        .unwrap()
        .to_luma8();
    assert_eq!(h.get_pixel(40, 48)[0], 0);
    assert!(h.get_pixel(90, 48)[0] > 0);
}

fn invoke(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nighthawk"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn new_project_is_ready_to_paint_without_a_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(invoke(root, &["init", "studio"]).status.success());
    assert!(
        invoke(&root.join("studio"), &["check", "study.nh"])
            .status
            .success()
    );
    assert!(!root.join("nighthawk.toml").exists());
}

#[test]
fn setup_preserves_artist_edits_and_does_not_complete_a_mismatched_pair() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let script = root.join("study.nh");
    fs::write(&script, "artist's draft").unwrap();
    assert!(!invoke(root, &["init"]).status.success());
    assert_eq!(fs::read_to_string(script).unwrap(), "artist's draft");
    assert!(!root.join("nighthawk.toml").exists());

    let skill = root.join(".agents/skills/nighthawk/SKILL.md");
    assert!(invoke(root, &["skill"]).status.success());
    assert!(!skill.exists());
    assert!(invoke(root, &["skill", "--install"]).status.success());
    assert!(skill.is_file());
    fs::write(&skill, "project instructions").unwrap();
    assert!(!invoke(root, &["skill", "--install"]).status.success());
    assert_eq!(fs::read_to_string(skill).unwrap(), "project instructions");
}

#[test]
fn example_paints_a_visible_mark_using_the_selected_artists_materials() {
    let dir = tempfile::tempdir().unwrap();
    let config = CONFIG
        .replace("pen", "goat-hair")
        .replace("black", "carbon")
        .replace("blue", "lapis");
    fs::write(dir.path().join("art.toml"), &config).unwrap();
    let example = invoke(dir.path(), &["inspect", "-c", "art.toml", "--example"]);
    assert!(example.status.success());
    let (image, _) = run(&String::from_utf8(example.stdout).unwrap(), &config);
    assert!(image.pixels().any(|p| p[0] < 170));
    assert!(image.pixels().any(|p| p == &Rgb([255; 3])));
}

#[test]
fn clean_tips_transfer_wet_colour_and_relief_but_leave_dry_layers_alone() {
    let base = "brush pen\nload blue 1\nstroke 40 8 -> 40 88";
    let pull = "smudge\nstroke 32 48 -> 123 48";
    let original = run(base, CONFIG);
    let dry = run(&format!("{base}\ndry 1\n{pull}"), CONFIG);
    assert_eq!(dry, original);

    let (paint, height) = run(&format!("{base}\n{pull}"), CONFIG);
    let blue_trail = (52..72).any(|x| {
        let [r, _, b] = paint.get_pixel(x, 48).0;
        b.saturating_sub(r) > 15 && height.get_pixel(x, 48)[0] > 0
    });
    assert!(blue_trail);
    let stripe = |h: &RgbImage| {
        (34..47)
            .map(|x| u32::from(h.get_pixel(x, 48)[0]))
            .sum::<u32>()
    };
    assert!(stripe(&height) < stripe(&original.1));
    assert_eq!(paint.get_pixel(110, 12), &Rgb([255; 3]));

    let no_pickup = CONFIG.replace("pickup = 1.0", "pickup = 0.0");
    assert_eq!(
        run(&format!("{base}\n{pull}"), &no_pickup),
        run(base, &no_pickup)
    );
}

#[test]
fn smudge_carries_between_strokes_until_the_tips_are_cleaned() {
    let base = "brush pen\nload blue 1\nstroke 10 30 -> 140 30\nsmudge\nstroke 20 30 -> 130 30";
    let transfer = "stroke 10 64 -> 90 64";
    let (carried, _) = run(&format!("{base}\n{transfer}"), CONFIG);
    let (clean, _) = run(&format!("{base}\nsmudge\n{transfer}"), CONFIG);
    assert!(carried.get_pixel(15, 64)[0] < 210);
    assert_eq!(clean.get_pixel(15, 64), &Rgb([255; 3]));
}

#[test]
fn fading_to_yellow_passes_through_green_after_real_brush_travel() {
    let (img, _) = run(
        "brush pen\nload blue 1\nfade yellow 100\nstroke 0 -30 -> 145 -30\nstroke 5 19 -> 45 19\nstroke 5 51 -> 155 51\nload blue 1\nstroke 5 80 -> 155 80",
        CONFIG,
    );
    let [r, g, b] = img.get_pixel(10, 19).0;
    assert!(b > r && b > g);
    let [r, g, b] = img.get_pixel(15, 51).0;
    assert!(g > r && g > b);
    let [r, g, b] = img.get_pixel(124, 51).0;
    assert!(r > 210 && g > 160 && b < 50);
    let [r, g, b] = img.get_pixel(90, 80).0;
    assert!(b > r && b > g);
}

#[test]
fn a_soft_head_spreads_contact_behind_the_start_of_a_short_mark() {
    let config = CONFIG
        .replace("width = 14", "width = 60")
        .replace("bristles = 54", "bristles = 700");
    let mark = "brush pen\nload black 1\nstroke 80 48 1 -> 93 48 1";
    let (flat, _) = run(mark, &config);
    let (round, _) = run(mark, &format!("{config}\nsoftness = 1"));
    let ink = |img: &RgbImage| (30..66).filter(|&y| img.get_pixel(62, y)[0] < 230).count();
    assert_eq!(ink(&flat), 0);
    assert!(ink(&round) > 10);
}
