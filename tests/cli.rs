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

#[test]
fn adding_a_disjoint_mark_preserves_nested_scatter_and_bristle_tracks() {
    let paint = |extra: &str, config: &str| {
        run(
            &format!(
                "nighthawk 1.1\nseed 72\nbrush pen\n{extra}
repeat 2 offset 52 0 scatter 4 2 {{
  repeat 2 offset 0 30 jitter 5 {{
    load pick(blue yellow) 0.7
    stroke 41 26 -> 78 33
  }}
}}"
            ),
            config,
        )
    };
    let (a, h) = paint("", CONFIG);
    let (b, k) = paint("load black 1\nline 4 10 -> 10 10", CONFIG);
    assert_ne!(a.get_pixel(7, 10), b.get_pixel(7, 10));
    for y in 0..96 {
        for x in 24..160 {
            assert_eq!(a.get_pixel(x, y), b.get_pixel(x, y));
            assert_eq!(h.get_pixel(x, y), k.get_pixel(x, y));
        }
    }
    let (recoloured, relief) = paint(
        "",
        &CONFIG
            .replace("#002185", "#c4110f")
            .replace("#FCD300", "#975431"),
    );
    assert_ne!(a, recoloured);
    assert_eq!(h, relief);
}

#[test]
fn each_fade_chooses_one_target_with_its_material_and_keeps_it_between_strokes() {
    let source = "nighthawk 1.1
seed 71
brush pen width 5
repeat 12 offset 0 8 {
    load blue 1
    fade pick(yellow black) 40
    line 2 4 1 -> 81 4 1
    line 90 4 1 -> 158 4 1
}";
    let config = format!("{CONFIG}\n[material.metal]\nyellow = 1");
    let dir = project(source, &config);
    let root = dir.path();
    succeed(root, &["render", "study.nh", "--material", "maps"]);
    let colour = image::open(root.join("painting.png")).unwrap().into_rgb8();
    let metal = image::open(root.join("maps/metal.png"))
        .unwrap()
        .into_luma16();
    let mut yellow = 0;
    for y in (4..96).step_by(8) {
        let [r, g, b] = colour.get_pixel(7, y).0;
        assert!(b > r && b > g);
        let is_yellow = colour.get_pixel(67, y)[0] > 200;
        yellow += usize::from(is_yellow);
        for x in [67, 110, 140] {
            let [r, g, b] = colour.get_pixel(x, y).0;
            let value = metal.get_pixel(x, y)[0];
            if is_yellow {
                assert!(r > 220 && g > 180 && b < 40 && value > 60000);
            } else {
                assert!(r < 30 && g < 30 && b < 30 && value < 5000);
            }
        }
    }
    assert!(yellow > 0 && yellow < 12);
    let edited = source.replace(
        "brush pen width 5",
        "brush pen width 5\nload pick(black blue) 1",
    );
    assert_eq!(colour, run(&edited, &config).0);
}

#[test]
fn mix_picks_one_pigment_per_pass_and_blends_its_material_by_the_same_fraction() {
    let source = "nighthawk 1.1.1
seed 17
brush pen width 5
repeat 12 offset 0 8 {
    load blue 1
    mix pick(yellow black) 0.5
    glaze 1
    line 2 4 1 -> 158 4 1
}";
    let config = format!("{CONFIG}\n[material.metal]\nyellow = 1");
    let dir = project(source, &config);
    let root = dir.path();
    succeed(root, &["render", "study.nh", "--material", "maps"]);
    let colour = image::open(root.join("painting.png")).unwrap().into_rgb8();
    let metal = image::open(root.join("maps/metal.png"))
        .unwrap()
        .into_luma16();

    let mut greens = 0;
    for y in (4..96).step_by(8) {
        let [r, g, b] = colour.get_pixel(20, y).0;
        let green = g > r && g > b;
        greens += usize::from(green);
        for x in [20, 80, 140] {
            let expected = if green { 32768 } else { 0 };
            assert!(metal.get_pixel(x, y)[0].abs_diff(expected) <= 1);
        }
    }
    assert!(greens > 0 && greens < 12);
}

#[test]
fn patch_headers_preserve_each_random_sequence_and_reject_future_versions_early() {
    let paint = |version: &str| {
        run(
            &format!(
                "nighthawk {version}\nseed 43\nbrush pen\nrepeat 8 scatter 15 10 {{\nload pick(blue yellow) 1\nline 20 20 -> 100 60\n}}"
            ),
            CONFIG,
        )
    };
    assert_eq!(paint("1.0.0"), paint("1.0"));
    assert_eq!(paint("1.1.1"), paint("1.1"));
    assert_eq!(paint("1.2"), paint("1.1"));

    let future = format!(
        "{}.{}.{}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH").parse::<u64>().unwrap() + 1
    );
    let dir = project(
        &format!("# note\nnighthawk {future}\nunknown command"),
        CONFIG,
    );
    let result = invoke(dir.path(), &["check", "study.nh"]);
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("line 2") && error.contains(&format!("{future} or newer")),
        "{error}"
    );
}

#[test]
fn pick_reports_the_missing_argument_or_wrong_separator_on_the_offending_line() {
    for (command, hint) in [
        ("mix pick(blue, yellow) 0.2", "spaces"),
        ("load pick(blue,yellow) 1", "spaces"),
        ("fade pick(blue yellow)", "distance"),
        ("load pick(blue)", "amount"),
        ("mix pick(blue yellow)", "fraction"),
        ("mix pick(blue unknown) 0.25", "unknown pigment"),
    ] {
        let source = format!("brush pen\nload blue 1\n{command}\ndot 20 20");
        let dir = project(&source, CONFIG);
        let result = invoke(dir.path(), &["check", "study.nh"]);
        assert!(!result.status.success(), "{command}");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains("line 3") && error.contains(hint), "{error}");
    }
}

#[test]
fn fade_checks_every_candidate_and_requires_a_loaded_brush_and_positive_distance() {
    for command in [
        "load blue 1\nfade pick(yellow missing) 70",
        "load blue 1\nfade pick() 70",
        "load blue 1\nfade pick(blue yellow 70",
        "load blue 1\nfade pick(black yellow) 0",
        "fade pick(blue black) 70",
    ] {
        let source = format!("nighthawk 1.1\nbrush pen\n{command}\nline 2 4 -> 156 4");
        let dir = project(&source, CONFIG);
        let result = invoke(dir.path(), &["check", "study.nh"]);
        assert!(!result.status.success(), "{command}");
        let error = String::from_utf8_lossy(&result.stderr);
        if command.contains("missing") {
            assert!(error.contains("missing") && error.contains("line 4"));
        }
    }
}

#[test]
fn opacity_caps_one_pass_without_starving_the_brush_or_thinning_relief() {
    let config = CONFIG.replace("width = 160", "width = 1024");
    let paint = |opacity: f32| {
        run(
            &format!(
                "nighthawk 1.2\nbrush pen\nload black 1\nopacity {opacity}\nline 3 40 1 -> 1010 40 1"
            ),
            &config,
        )
    };
    let (solid, relief) = paint(1.);
    let (thin, thin_relief) = paint(0.5);
    assert_eq!(relief, thin_relief);
    for x in 20..980 {
        // A half-opacity pass of black over white halves the darkening
        // even where the full brush has begun to run dry.
        let dark = 255 - solid.get_pixel(x, 40)[0];
        let half = 255 - thin.get_pixel(x, 40)[0];
        assert!(half.abs_diff(dark / 2) <= 1, "at {x}: {dark} vs {half}");
    }
    assert!((900..980).any(|x| thin.get_pixel(x, 40)[0] < 180));
}

#[test]
fn light_contact_leaves_real_gaps_in_colour_relief_and_material_even_with_a_full_brush() {
    let config = CONFIG.replace("grain = 0.12", "grain = 0.46");
    let config = format!("{config}\n[material.metal]\nblack = 1");
    for mode in ["", "glaze 0.8"] {
        let source = format!(
            "nighthawk 1.2
brush pen
load black 1
contact 0.35
{mode}
line 4 40 1 -> 155 40 1 -> 4 40 1
load black 1
line 4 72 1 -> 155 72 1"
        );
        let dir = project(&source, &config);
        let root = dir.path();
        succeed(
            root,
            &[
                "render",
                "study.nh",
                "--height",
                "relief.png",
                "--material",
                "maps",
            ],
        );
        let colour = image::open(root.join("painting.png")).unwrap().into_rgb8();
        let relief = image::open(root.join("relief.png")).unwrap().into_luma8();
        let metal = image::open(root.join("maps/metal.png"))
            .unwrap()
            .into_luma16();
        let mut bare = 0;
        let mut painted = 0;
        for x in 15..145 {
            assert!(colour.get_pixel(x, 72)[0] < 20);
            for y in 36..45 {
                let white = colour.get_pixel(x, y)[0];
                let value = metal.get_pixel(x, y)[0];
                assert!((value / 257).abs_diff(255 - u16::from(white)) <= 1);
                if value == 0 {
                    assert_eq!(relief.get_pixel(x, y)[0], 0);
                    bare += 1;
                }
                if white < 70 {
                    assert_eq!(relief.get_pixel(x, y)[0] == 0, !mode.is_empty());
                    painted += 1;
                }
            }
        }
        assert!(
            bare > 50 && painted > 50,
            "{bare} gaps, {painted} dense marks"
        );
    }
}

#[test]
fn more_contact_reaches_new_fibres_and_keeps_existing_marks() {
    let config = CONFIG.replace("grain = 0.12", "grain = 0.4");
    let paint = |contact| {
        run(
            &format!("brush pen width 75\nload black 1\ncontact {contact}\ndot 80 48 1"),
            &config,
        )
        .0
    };
    let light = paint(0.12);
    let firm = paint(0.35);
    let mut new_marks = 0;
    for (a, b) in light.pixels().zip(firm.pixels()) {
        assert!(b[0] <= a[0]);
        if a[0] == 255 && b[0] < 220 {
            new_marks += 1;
        }
    }
    assert!(new_marks > 100);
}

#[test]
fn glaze_and_ordinary_paint_share_the_same_canvas_tooth_at_different_render_scales() {
    let config = CONFIG.replace("grain = 0.12", "grain = 0.55\ntooth_scale = 2");
    let render = |mode: &str, scale: &str| {
        let source = format!(
            "nighthawk 1.2\nbrush pen width 75\nload black 1\ncontact 0.4\n{mode}\ndot 80 48 1"
        );
        let dir = project(&source, &config);
        succeed(dir.path(), &["render", "study.nh", "--scale", scale]);
        image::open(dir.path().join("painting.png"))
            .unwrap()
            .into_rgb8()
    };
    let paint = render("", "1");
    let glaze = render("glaze 1", "2");
    let mut holes = 0;
    for y in 28..68 {
        for x in 60..100 {
            let blank = paint.get_pixel(x, y) == &Rgb([255; 3]);
            assert_eq!(blank, glaze.get_pixel(x * 2, y * 2) == &Rgb([255; 3]));
            holes += usize::from(blank);
        }
    }
    assert!((100..1500).contains(&holes));
}

#[test]
fn glaze_limits_coverage_per_stroke_and_a_new_load_restores_body() {
    let (img, h) = run(
        "brush pen
load black 1
glaze 0.3
line 4 22 1 -> 150 22 1 -> 4 22 1
line 4 55 1 -> 150 55 1
line 4 55 1 -> 150 55 1
load black 1
line 4 84 1 -> 150 84 1",
        CONFIG,
    );
    for x in 25..130 {
        // One film leaves 70% white, two leave 49%.
        assert!((177..=184).contains(&img.get_pixel(x, 22)[0]));
        assert!((123..=138).contains(&img.get_pixel(x, 55)[0]));
        assert_eq!(h.get_pixel(x, 55)[0], 0);
        assert!(h.get_pixel(x, 84)[0] > 0);
    }
}

#[test]
fn soften_loses_a_dry_edge_locally_without_levelling_relief() {
    let edge = "brush pen width 70\nload black 1\nclip 0 0 -> 80 0 -> 80 96 -> 0 96\nline 10 48 1 -> 150 48 1\nclip off\ndry 1";
    let (a, h) = run(edge, CONFIG);
    let (b, k) = run(
        &format!("{edge}\nbrush pen width 50\nsoften 1\ndot 80 48 1"),
        CONFIG,
    );
    assert_eq!(h, k);
    assert!(a.get_pixel(79, 48)[0] < 10 && a.get_pixel(81, 48)[0] == 255);
    assert!(b.get_pixel(79, 48)[0] > 40 && b.get_pixel(81, 48)[0] < 210);
    assert_eq!(a.get_pixel(81, 16), b.get_pixel(81, 16));
    let (cut, _) = run(
        &format!("{edge}\nclip 80 0 -> 160 0 -> 160 96 -> 80 96\nsoften 1\ndot 80 48 1"),
        CONFIG,
    );
    assert_eq!(cut.get_pixel(79, 48), a.get_pixel(79, 48));
}

#[test]
fn ragged_tape_wraps_at_the_tile_boundary_then_lifts() {
    let (img, _) = run(
        "brush pen width 40
load black 1
clip ragged 2 151 8 -> 169 8 -> 169 40 -> 151 40
line 130 24 1 -> 190 24 1
clip off
line 130 70 1 -> 190 70 1",
        &CONFIG
            .replace("bristles = 54", "bristles = 240")
            .replace("grain =", "wrap = true\ngrain ="),
    );
    for x in [0, 4, 156, 159] {
        assert!(img.get_pixel(x, 24)[0] < 50);
    }
    for x in [16, 140] {
        assert_eq!(img.get_pixel(x, 24), &Rgb([255; 3]));
        assert!(img.get_pixel(x, 70)[0] < 50);
    }
}

fn project(source: &str, config: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nighthawk.toml"), config).unwrap();
    fs::write(dir.path().join("study.nh"), source).unwrap();
    dir
}

fn succeed(dir: &std::path::Path, args: &[&str]) -> String {
    let result = invoke(dir, args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn groups_rotate_about_a_pivot_and_who_locates_the_call_and_source() {
    let source = "nighthawk 1.1
define rivet {
  brush pen
  load black 1
  dot 0 0 1
}
repeat 4 turn 90 about 80 48 {
  rivet at 80 18
}
rivet at 80 48";
    let dir = project(source, CONFIG);
    let root = dir.path();
    let trace = succeed(root, &["who", "study.nh", "110", "48"]);
    assert!(trace.contains("line 5") && trace.contains("stroke 2") && trace.contains("line 8"));
    assert_eq!(
        succeed(root, &["who", "study.nh", "46", "18"]).trim(),
        "ground"
    );
    succeed(
        root,
        &[
            "render", "study.nh", "--until", "9", "--scale", "2", "--crop", "80", "16", "160",
            "160",
        ],
    );
    let out = image::open(root.join("painting.png")).unwrap().to_rgb8();
    assert_eq!(out.dimensions(), (160, 160));
    for (x, y) in [(80, 20), (80, 140), (20, 80), (140, 80)] {
        assert!(out.get_pixel(x, y)[0] < 20);
    }
    assert_eq!(out.get_pixel(80, 80), &Rgb([255; 3]));
}

#[test]
fn material_follows_mix_and_glaze_and_retains_precision_through_masking() {
    let cfg =
        format!("{CONFIG}\n[material.height]\nground=0.25\nblack=1\n[material.metal]\nblue=1");
    let source = "brush pen\nload blue 1\nmix black 0.75\nglaze 0.5\ndot 40 40 1\ndry 1";
    let dir = project(source, &cfg);
    let root = dir.path();
    let mut mask = image::GrayImage::from_pixel(160, 96, image::Luma([255]));
    mask.put_pixel(41, 40, image::Luma([85]));
    mask.save(root.join("mask.png")).unwrap();
    succeed(
        root,
        &[
            "render",
            "study.nh",
            "--material",
            "maps",
            "--height",
            "relief.png",
            "--mask",
            "mask.png",
            "--crop",
            "20",
            "20",
            "60",
            "60",
        ],
    );
    let map = |name: &str| image::open(root.join(name)).unwrap().into_luma16();
    let height = image::open(root.join("maps/height.png")).unwrap();
    assert_eq!(height.color(), image::ColorType::L16);
    let height = height.into_luma16();
    assert_eq!(height.dimensions(), (60, 60));
    assert_eq!(height.get_pixel(0, 0)[0], 16384);
    assert_eq!(height.get_pixel(20, 20)[0], 32768);
    assert_eq!(height.get_pixel(21, 20)[0], 10923);
    assert_eq!(map("maps/metal.png").get_pixel(20, 20)[0], 8192);
    assert_eq!(map("relief.png").get_pixel(20, 20)[0], 0);
}

#[test]
fn invalid_versions_scripts_and_export_collisions_fail_before_painting() {
    for source in [
        "nighthawk 2.0\nbrush pen\nload black 1\ndot 10 10",
        "brush pen\nglaze 1\ndot 10 10",
        "brush pen\nopacity 0.5\nload black 1\ndot 10 10",
        "brush pen\nload black 1\nsmudge\ncontact 0.3\ndot 10 10",
        "brush pen\nload black 1\ncontact -0.1\ndot 10 10",
        "brush pen\nload black 1\nopacity 1.01\ndot 10 10",
        "brush pen\nload blue 1\nclip 0 0 -> 1 1\ndot 5 5",
        "define loop {\nloop at 1 1\n}\nloop at 0 0",
    ] {
        let dir = project(source, CONFIG);
        assert!(!invoke(dir.path(), &["check", "study.nh"]).status.success());
    }
    let dir = project(
        "brush pen\nload blue 1\ndot 5 5",
        &format!("{CONFIG}\n[material.height]\nblue=1"),
    );
    for options in [
        &["--scale", "0"][..],
        &["--crop", "158", "0", "5", "2"],
        &["--material", "maps", "--height", "./maps/height.png"],
    ] {
        assert!(
            !invoke(dir.path(), &[&["render", "study.nh"][..], options].concat())
                .status
                .success()
        );
        assert!(!dir.path().join("painting.png").exists());
    }
}

#[test]
fn material_tracks_wet_pickup_and_a_dry_barrier_stops_it() {
    let cfg = format!("{CONFIG}\n[material.metal]\nblue=1");
    let sample = |dry: &str| {
        let source = format!(
            "nighthawk 1.1\nbrush pen\nload blue 1\nline 46 5 1 -> 46 90 1\n{dry}\nsmudge\nline 45 50 1 -> 140 50 1"
        );
        let dir = project(&source, &cfg);
        let root = dir.path();
        succeed(root, &["render", "study.nh", "--material", "maps"]);
        let metal = image::open(root.join("maps/metal.png"))
            .unwrap()
            .into_luma16();
        let coloured = image::open(root.join("painting.png")).unwrap().into_rgb8();
        let mut carried = 0;
        for y in 40..60 {
            for x in 64..90 {
                let value = metal.get_pixel(x, y)[0];
                if value > 5000 {
                    assert!(coloured.get_pixel(x, y)[0] < 240);
                    carried += 1;
                }
            }
        }
        carried
    };
    assert!(sample("") > 0);
    assert_eq!(sample("dry 1"), 0);
}

#[test]
fn a_rounded_away_segment_warns_and_the_closed_outline_still_paints() {
    let dir = project(
        "brush pen\nload black 1\nline 12 30 -> 12 30\nline closed 20 12 -> 140 12 -> 140 82 -> 20 82",
        CONFIG,
    );
    let result = invoke(dir.path(), &["render", "study.nh"]);
    assert!(result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("line 3"));
    let a = image::open(dir.path().join("painting.png"))
        .unwrap()
        .to_rgb8();
    assert!(a.get_pixel(20, 48)[0] < 50);
    assert_eq!(a.get_pixel(80, 48), &Rgb([255; 3]));
}

#[test]
fn rotating_a_flat_dab_turns_the_tip_and_keeps_its_missing_clusters() {
    let config = format!("{CONFIG}\nfootprint = \"flat\"\ngaps = 0.42\nleading = 0.4");
    let (marks, _) = run(
        "nighthawk 1.2\nbrush pen width 60\nload black 1\ndab 40 48 1 0\ndab 120 48 1 90",
        &config,
    );
    let mut ink = 0;
    for offset in -27..=27 {
        let across = marks.get_pixel((40 + offset) as u32, 48)[0];
        let down = marks.get_pixel(120, (48 + offset) as u32)[0];
        assert_eq!(across < 128, down < 128);
        ink += usize::from(across < 128);
    }
    assert!(ink > 10 && ink < 55);
    assert_eq!(marks.get_pixel(40, 67)[0], 255);
    assert_eq!(marks.get_pixel(139, 48)[0], 255);
}

#[test]
fn knife_impression_has_a_broad_heel_and_tapered_point() {
    let config = format!("{CONFIG}\nfootprint = \"knife\"");
    let (img, height) = run("brush pen width 100\nload black 1\ndab 80 48 1", &config);
    let thickness = |x| (0..96).filter(|&y| img.get_pixel(x, y)[0] < 128).count();
    assert!(thickness(45) > 3 * thickness(115));
    assert!(height.get_pixel(80, 41)[0] > height.get_pixel(80, 50)[0]);
}

#[test]
fn dry_blend_transports_colour_and_material_in_the_direction_of_travel() {
    let ground = "nighthawk 1.2\nbrush pen width 68\nload black 1\ndot 40 48 1\ndry 1\nbrush pen";
    let config = format!("{CONFIG}\n[material.metal]\nblack = 1");
    let paint = |path, distance| {
        let source = format!("{ground}\nblend 1 distance {distance} grain 0\nline {path}");
        let dir = project(&source, &config);
        succeed(
            dir.path(),
            &[
                "render",
                "study.nh",
                "--height",
                "h.png",
                "--material",
                "maps",
            ],
        );
        let read = |name| image::open(dir.path().join(name)).unwrap().into_luma8();
        (read("painting.png"), read("maps/metal.png"), read("h.png"))
    };
    let (forward, metal, h) = paint("30 48 1 -> 145 48 1", 60);
    let (short, _, _) = paint("30 48 1 -> 145 48 1", 3);
    let (reverse, _, h2) = paint("145 48 1 -> 30 48 1", 60);
    assert_eq!(h, h2);
    assert!(forward.get_pixel(102, 48)[0] < 175);
    assert!(metal.get_pixel(102, 48)[0] > 80);
    assert!(short.get_pixel(102, 48)[0] > 215);
    assert_eq!(reverse.get_pixel(102, 48)[0], 255);
    assert!(reverse.get_pixel(59, 48)[0] > 100);
}

#[test]
fn subpixel_lines_share_coverage_between_rows_and_keep_pressure_independent_of_opacity() {
    let cfg = format!("{CONFIG}\nlinear = true");
    let (image, _) = run(
        "brush pen width 0.5
load black 1
line 4 12 1 -> 150 12 1
line 4 36.5 1 -> 150 36.5 1
line 4 55 0.5 -> 150 55 0.5
opacity 0 -> 1
line 4 76 1 -> 150 76 1",
        &cfg,
    );
    let ink = |x, y| 255 - image.get_pixel(x, y)[0];
    assert!((124..=129).contains(&ink(65, 12)));
    assert!((61..=65).contains(&ink(65, 36)));
    assert!((61..=65).contains(&ink(65, 37)));
    assert!((61..=65).contains(&ink(65, 55)));
    assert!(ink(20, 76) < 20 && ink(135, 76) > 110);
    assert_eq!(ink(135, 75), 0);
    assert_eq!(ink(135, 77), 0);
}

#[test]
fn group_arguments_and_nonuniform_scale_transform_local_marks_and_clips() {
    let (img, _) = run(
        "nighthawk 1.2
define chip ink size {
  brush pen width $size
  load $ink 1
  clip push -6 -12 -> 14 -12 -> 14 12 -> -6 12
  dot 6 0 1
  clip pop
}
chip at 40 40 black 24 scale 2 0.5
chip at 112 40 yellow 18 scale 0.5 2",
        CONFIG,
    );
    assert_eq!(img.get_pixel(67, 40), &Rgb([0; 3]));
    assert_eq!(img.get_pixel(71, 40), &Rgb([255; 3]));
    assert_eq!(img.get_pixel(52, 49), &Rgb([255; 3]));
    assert!(img.get_pixel(115, 55)[2] < 10);
    assert_eq!(img.get_pixel(122, 40), &Rgb([255; 3]));
}

#[test]
fn nested_clips_intersect_then_restore_the_parent() {
    let (img, _) = run(
        "brush pen
load black 1
clip 20 0 -> 80 0 -> 80 96 -> 20 96
clip push 50 0 -> 150 0 -> 150 96 -> 50 96
line 1 20 1 -> 155 20 1
clip pop
line 1 55 1 -> 155 55 1
clip off
line 1 80 1 -> 155 80 1",
        CONFIG,
    );
    for (x, y, ink) in [
        (32, 20, false),
        (64, 20, true),
        (110, 20, false),
        (32, 55, true),
        (110, 55, false),
        (110, 80, true),
    ] {
        assert_eq!(img.get_pixel(x, y)[0] < 80, ink);
    }
}

#[test]
fn section_replays_its_own_scatter_and_random_brush_settings_on_clean_ground() {
    let source = "nighthawk 1.2
seed 23
section base {
 brush pen
 load blue 1
 dot 10 10 1
}
section trail {
 repeat 70 ellipse 10 6 along 40 30 -> 123 30 -> 123 68 {
   brush pen width rand(3..7)
   load black rand(0.8..1)
   angle rand(-45..45)
   pressure rand(0.6..1)
   dab 0 0
 }
}";
    let dir = project(source, CONFIG);
    let root = dir.path();
    let all = run(source, CONFIG).0;
    succeed(root, &["render", "study.nh", "--section", "trail"]);
    let part = image::open(root.join("painting.png")).unwrap().into_rgb8();
    assert_eq!(part.get_pixel(10, 10), &Rgb([255; 3]));
    assert_ne!(all.get_pixel(10, 10), part.get_pixel(10, 10));
    let mut horizontal = 0;
    let mut vertical = 0;
    for (x, y, px) in part.enumerate_pixels() {
        if x > 20 {
            assert_eq!(all.get_pixel(x, y), px);
        }
        if px[0] == 255 {
            continue;
        }
        assert!(
            ((25..=138).contains(&x) && (19..=41).contains(&y))
                || ((108..=138).contains(&x) && (19..=79).contains(&y))
        );
        if x < 85 {
            horizontal += 1;
        }
        if y > 46 {
            vertical += 1;
        }
    }
    assert!(horizontal > 20 && vertical > 20);
    assert_eq!(
        succeed(root, &["who", "study.nh", "--section", "trail", "10", "10"]).trim(),
        "ground"
    );
    assert!(
        !invoke(root, &["render", "study.nh", "--section", "absent"])
            .status
            .success()
    );
}

#[test]
fn composition_errors_are_caught_before_rendering() {
    for command in [
        "clip pop",
        "clip push 0 0 -> 10 10 -> 0 10",
        "repeat 3 along 1 1 -> 1 1 {\ndot 1 1\n}",
        "define chip size {\ndot $size 0\n}\nchip at 40 40",
        "define chip {\ndot 0 0\n}\nchip at 40 40 scale 0 1",
        "angle rand(90..0)",
        "section one {\ndot 3 2\n}",
        "section one {\nbrush pen\nload blue 1\ndot 2 2\n}\nsection one {\n}",
        "blend 0.5 distance 0 grain 0",
        "blend 0.5 distance 30 grain 1\ndab 30 40",
        "opacity 0.1 -> 2",
        "contact 0 -> 1.1",
        "contact -0.1 -> 1",
        "brush pen\ncontact 0 -> 1",
    ] {
        let source = format!("nighthawk 1.2\nbrush pen\nload blue 1\ndot 30 40\n{command}");
        let dir = project(&source, CONFIG);
        assert!(
            !invoke(dir.path(), &["check", "study.nh"]).status.success(),
            "{source}"
        );
    }
}

#[test]
fn softening_distance_and_edge_falloff_are_independent_of_the_brush_size() {
    let soften = |width, radius, falloff| {
        run(
            &format!(
                "clip -1 -1 -> 79.5 -1 -> 79.5 97 -> -1 97
fill black
clip off
brush pen width {width}
soften 1 radius {radius} falloff {falloff}
dot 80 48 1"
            ),
            CONFIG,
        )
        .0
    };
    let narrow = soften(80, 2, 0.);
    let broad = soften(80, 10, 0.);
    let feather = soften(80, 10, 1.);
    let smaller = soften(40, 10, 0.);
    assert_eq!(narrow.get_pixel(70, 48)[0], 0);
    assert!(broad.get_pixel(70, 48)[0] > 25);
    assert_eq!(broad.get_pixel(70, 48), smaller.get_pixel(70, 48));
    assert_eq!(broad.get_pixel(80, 48), feather.get_pixel(80, 48));
    assert!(feather.get_pixel(80, 82)[0] > 235);
    assert!(broad.get_pixel(80, 82)[0] < 145);
    assert_eq!(broad.get_pixel(80, 91)[0], 255);
}

#[test]
fn masked_softening_cannot_sample_colour_outside_the_clip() {
    let (image, _) = run(
        "clip -1 -1 -> 79.5 -1 -> 79.5 97 -> -1 97
fill black
brush pen width 96
soften 1 radius 20 falloff 0.7
line 80 0 1 -> 80 96 1",
        CONFIG,
    );
    for (x, _, p) in image.enumerate_pixels() {
        assert_eq!(p[0], if x < 80 { 0 } else { 255 });
    }
}

#[test]
fn reflected_gradient_respects_both_masks_and_interpolates_material_at_half_opacity() {
    let config = format!("{CONFIG}\n[material.height]\nblack=1\nyellow=0\n");
    let source = "nighthawk 1.2
layer facet {
    clip 5 5 -> 111 5 -> 111 40 -> 5 40
    fill black 10 15 -> yellow 90 15
}
section pool {
    clip 24 54 -> 141 54 -> 141 89 -> 24 89
    stamp facet flip-y about 0 48 opacity 0.5
}";
    let dir = project(source, &config);
    let dir = dir.path();
    succeed(dir, &["render", "study.nh", "--material", "maps"]);
    let img = image::open(dir.join("painting.png")).unwrap().to_rgb8();
    let map = image::open(dir.join("maps/height.png"))
        .unwrap()
        .to_luma16();
    assert_eq!(img.get_pixel(50, 15)[0], 126);
    assert_eq!(img.get_pixel(90, 15), &Rgb([252, 211, 0]));
    assert_eq!(img.get_pixel(50, 81)[0], 191);
    assert_eq!(map.get_pixel(50, 81)[0], 16384);
    for x in [10, 120] {
        assert_eq!(img.get_pixel(x, 81), &Rgb([255; 3]));
        assert_eq!(map.get_pixel(x, 81)[0], 0);
    }
    succeed(
        dir,
        &["render", "study.nh", "--scale", "2", "--section", "pool"],
    );
    let section = image::open(dir.join("painting.png")).unwrap().to_rgb8();
    assert_eq!(section.get_pixel(100, 162), img.get_pixel(50, 81));
    assert_eq!(section.get_pixel(100, 30), &Rgb([255; 3]));
    assert!(succeed(dir, &["who", "study.nh", "50", "81"]).contains("line 8 "));
}

#[test]
fn stamping_a_hidden_layer_transforms_colour_and_relief_without_a_ground_halo() {
    let source = "fill yellow
layer bead opacity 0 {
    brush pen
    load black 1
    opacity 0.5
    dot 20 10 1
}
stamp bead rotate 90 about 20 20 scale 2 2 offset 40 8";
    let (img, h) = run(source, CONFIG);
    assert_eq!(img.get_pixel(20, 10), &Rgb([252, 211, 0]));
    assert_eq!(h.get_pixel(20, 10)[0], 0);
    assert_eq!(img.get_pixel(80, 28)[0], 126);
    assert!(h.get_pixel(80, 28)[0] > 0);
    assert!(img.pixels().all(|p| p[2] == 0));
}

#[test]
fn a_random_variable_is_sampled_once_and_repeat_progress_reaches_both_ends() {
    let source = "nighthawk 1.2
seed 43
let y = 80
define pair h {
    brush pen width round($h/2)
    load black 1
    dot 0 0 1
    dot ($h*2-$h+6) 0 1
}
repeat 3 offset 50 0 {
    let y = (14+60*$progress)
    let size = round(rand(12..24))
    pair at 12 $y $size
}
brush pen width 6
load blue 1
dot 152 $y 1";
    let (img, _) = run(source, CONFIG);
    for (x, y) in [(12, 14), (62, 44), (112, 74)] {
        let span = (x - 8..=x + 8)
            .filter(|i| img.get_pixel(*i, y)[0] < 128)
            .count() as u32;
        assert!((5..=13).contains(&span));
        assert_eq!(img.get_pixel(x + 2 * span + 6, y)[0], 0);
    }
    assert_eq!(img.get_pixel(152, 80), &Rgb([0, 33, 133]));
}

#[test]
fn volume_controls_relief_and_pickup_controls_carried_pigment() {
    let impression = |volume| {
        run(
            &format!(
                "brush pen\nload black 1\nopacity 0.4\nvolume {volume}\ndot 20 20 1\nload black 1\ndot 65 20 1"
            ),
            CONFIG,
        )
    };
    let (flat, h0) = impression(0);
    let (thick, h2) = impression(2);
    assert_eq!(flat, thick);
    assert_eq!(h0.get_pixel(20, 20)[0], 0);
    assert!(h2.get_pixel(20, 20)[0] > 0);
    assert_eq!(h2.get_pixel(65, 20), h0.get_pixel(65, 20));
    assert!(h0.get_pixel(65, 20)[0] > 0);

    let crossing = |pickup| {
        run(&format!("brush pen width 34\nload blue 1\nline 42 -10 -> 42 110\nbrush pen\nload yellow 1\npickup {pickup}\nline 1 44 -> 145 44"),CONFIG).0
    };
    assert!(crossing(0).get_pixel(75, 44)[0] > crossing(1).get_pixel(75, 44)[0] + 40);
}

#[test]
fn composition_mistakes_report_the_line_before_painting() {
    for cmd in [
        "fill blue 0 0 -> black 0 0",
        "stamp missing flip-y",
        "layer empty {\n}",
        "let h = (1/0)",
        "let h = ($missing+2)",
        "let h = rand(3..3)",
        "brush pen\nsoften 1 radius -1",
        "brush pen\nsoften 0.5 falloff 1.1",
        "brush pen\nload black 1\npickup 1.5",
        "brush pen\nload black 1\nvolume -1",
    ] {
        let dir = project(&format!("fill yellow\n{cmd}"), CONFIG);
        let out = invoke(dir.path(), &["check", "study.nh"]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("line "),
            "{cmd}"
        );
    }
}

#[test]
fn renaming_a_layer_and_its_stamps_preserves_the_paint() {
    for scope in ["", " scope distant"] {
        let paint = |name| {
            run(
                &format!(
                    "nighthawk 1.2
seed 349
layer {name}{scope} opacity rand(0.4..1) {{
    brush pen width 8
    repeat 7 offset 20 0 jitter 1 {{
        load pick(blue yellow) 1
        contact 0.9 -> 0.2
        line 6 3 -> 21 31
    }}
}}
stamp {name} flip-y about 0 46 offset rand(0..6) 0"
                ),
                CONFIG,
            )
        };
        let (a, relief) = paint("ridge");
        let (b, reflected) = paint("clouds");
        assert!(
            relief
                .enumerate_pixels()
                .any(|(_, y, p)| y > 50 && p[0] > 0)
        );
        assert_eq!(a, b);
        assert_eq!(relief, reflected);
    }
}

#[test]
fn extracting_an_isolated_pass_into_a_layer_keeps_its_random_choices() {
    let body = "brush pen
repeat 8 offset 18 0 jitter 3 {
    load pick(blue yellow) 1
    line 9 5 -> 9 80
}";
    let paint = |pass| run(&format!("nighthawk 1.2\nseed 25\n{pass}"), CONFIG);
    assert_eq!(
        paint(body.to_owned()),
        paint(format!("layer trees {{\n{body}\n}}"))
    );
}

#[test]
fn a_one_pixel_wire_has_no_jump_in_ink_at_the_subpixel_boundary() {
    let (img, _) = run(
        "nighthawk 1.2
brush pen width 0.99
load black 1
line 5 15 1 -> 155 15 1
brush pen width 1
load black 1
line 5 45 1 -> 155 45 1
brush pen width 1.01
load black 1
line 5 75 1 -> 155 75 1",
        CONFIG,
    );
    for (center, width) in [(15, 0.99), (45, 1.), (75, 1.01)] {
        let total: f32 = (center - 4..=center + 4)
            .flat_map(|y| (25..125).map(move |x| (x, y)))
            .map(|(x, y)| f32::from(255 - img.get_pixel(x, y)[0]) / 255.)
            .sum();
        assert!((total / 100. - width).abs() < 0.02);
    }
}

#[test]
fn contact_follows_travel_restarts_and_can_rise_from_zero_under_glaze() {
    let cfg = CONFIG.replace("grain = 0.12", "grain = 0.0");
    let (img, relief) = run(
        "nighthawk 1.2
brush pen
load black 1
contact 1 -> 0
line 5 12 1 -> 20 12 1 -> 155 12 1
line 5 35 1 -> 155 35 1
contact 0 -> 1
glaze 1
opacity 0.5
line 5 58 1 -> 155 58 1
dot 26 81 1
load black 1
dot 80 81 1",
        &cfg,
    );
    for y in [12, 35] {
        assert!(img.get_pixel(15, y)[0] < 40);
        assert!((105..150).contains(&img.get_pixel(80, y)[0]));
        assert!(img.get_pixel(145, y)[0] > 215);
        assert!(relief.get_pixel(15, y)[0] > relief.get_pixel(145, y)[0]);
    }
    assert!(img.get_pixel(15, 58)[0] > 235);
    assert!((125..150).contains(&img.get_pixel(145, 58)[0]));
    assert_eq!(relief.get_pixel(145, 58)[0], 0);
    assert_eq!(img.get_pixel(26, 81), &Rgb([255; 3]));
    assert_eq!(img.get_pixel(80, 81), &Rgb([0; 3]));
}

#[test]
fn lateral_contact_follows_travel_and_resets_on_load() {
    let cfg = CONFIG.replace("grain = 0.12", "grain = 0.0");
    let (img, h) = run(
        "nighthawk 1.2
brush pen width 20
load black 1
contact across 1 0
line 4 12 1 -> 152 12 1
line 152 36 1 -> 4 36 1
glaze 1
contact across 0 1
contact 1 -> 0.6
opacity 1 -> 0.8
line 4 60 1 -> 152 60 1
load black 1
line 4 84 1 -> 152 84 1",
        &cfg,
    );
    let ink = |x, y| 255 - img.get_pixel(x, y)[0];
    for x in [35, 85, 120] {
        assert!(ink(x, 6) > ink(x, 18) + 85);
        assert!(ink(x, 42) > ink(x, 30) + 85);
        assert!(ink(x, 66) > ink(x, 54) + 50);
        assert!(ink(x, 78) > 220 && ink(x, 90) > 220);
        assert!(h.get_pixel(x, 6)[0] > h.get_pixel(x, 18)[0]);
        assert_eq!(h.get_pixel(x, 66)[0], 0);
    }
    assert!(ink(35, 66) > ink(120, 66) + 30);
}

#[test]
fn equal_edges_reduce_to_uniform_contact_for_strokes_and_impressions() {
    let paint = |setting| {
        run(
            &format!(
                "nighthawk 1.2
brush pen width 30
load blue 1
{setting}
stroke 10 60 1 -> 70 24 1 -> 142 49 0.8
dab 61 81 1 25
dot 115 80 0.8"
            ),
            CONFIG,
        )
    };
    assert_eq!(paint("contact 0.5"), paint("contact across 0.5 0.5"));
    assert_eq!(
        paint("contact 0.75 -> 0.25"),
        paint("contact 0.75 -> 0.25\ncontact across 1 1")
    );
}

#[test]
fn incomplete_ramps_report_the_expected_syntax() {
    for (line, syntax) in [
        ("contact 0.86 ->", "contact START -> END"),
        ("opacity 1 ->", "opacity START -> END"),
        ("contact across 0.3", "contact across LEFT RIGHT"),
    ] {
        let dir = project(&format!("brush pen\nload black 1\n{line}\ndot 1 1"), CONFIG);
        let out = invoke(dir.path(), &["check", "study.nh"]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && error.contains("line 3") && error.contains(syntax),
            "{error}"
        );
    }
}

#[test]
fn clipped_stamps_and_fills_fit_a_full_hd_scanline_study() {
    let cfg = CONFIG
        .replace("width = 160", "width = 1920")
        .replace("height = 96", "height = 1080");
    let dir = project(
        "nighthawk 1.2
layer ridge opacity 0 {
    fill blue
}
repeat 540 offset 0 1 {
    clip -1 539.5 -> 1921 539.5 -> 1921 540.5 -> -1 540.5
    stamp ridge flip-y about 0 540
    fill black opacity 0.2
}",
        &cfg,
    );
    succeed(dir.path(), &["check", "study.nh"]);

    // Replacing the clip with a full canvas really does require all those passes.
    let unmasked = project(
        "layer ridge {\nfill black\n}\nrepeat 10000 {\nstamp ridge\n}",
        &cfg,
    );
    assert!(
        !invoke(unmasked.path(), &["check", "study.nh"])
            .status
            .success()
    );
}

#[test]
fn nested_wrapped_masks_apply_each_translucent_stamp_once_even_at_the_corners() {
    let cfg = CONFIG.replace("grain = 0.12", "grain = 0.12\nwrap = true");
    let (img, _) = run(
        "nighthawk 1.2
layer ink opacity 0 {
    fill black
}
clip -10.5 -10.5 -> 10.5 -10.5 -> 10.5 10.5 -> -10.5 10.5
clip push 155.5 91.5 -> 164.5 91.5 -> 164.5 100.5 -> 155.5 100.5
stamp ink opacity 0.5
clip pop
fill black opacity 0.25",
        &cfg,
    );
    for (x, y, p) in img.enumerate_pixels() {
        let distance = x.min(160 - x).max(y.min(96 - y));
        let expected = match distance {
            0..=4 => 96,
            5..=10 => 191,
            _ => 255,
        };
        assert_eq!(p[0], expected, "{x} {y}");
    }
}

#[test]
fn stamps_reject_repeated_options_on_the_offending_line() {
    for option in [
        "offset 5 2",
        "flip-y",
        "scale 1 2",
        "rotate 15",
        "about 10 30",
        "opacity 0.4",
    ] {
        let source = format!("layer glint {{\nfill blue\n}}\nstamp glint {option} flip-x {option}");
        let dir = project(&source, CONFIG);
        let out = invoke(dir.path(), &["check", "study.nh"]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && error.contains("line 4")
                && error.contains("duplicate")
                && error.contains(option.split_whitespace().next().unwrap()),
            "{error}"
        );
    }
}
