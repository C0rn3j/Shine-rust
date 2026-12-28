use std::{fs, process::Command};

#[test]
fn legacy_malformed_effector_errors_preserve_outputs() {
    let dir = std::env::temp_dir().join(format!("shinemap-ses-errors-{}", std::process::id()));
    fs::create_dir_all(dir.join("Effectors")).unwrap();
    fs::create_dir(dir.join("Textures")).unwrap();
    let room = include_str!("fixtures/room.map").replace("a_city_1/", "");
    fs::write(dir.join("room.map"), room).unwrap();
    let output = dir.join("out.slv");
    let script = dir.join("Effectors/probe.ses");
    for version in ["50", "51"] {
        let run = |body: &str, legacy: bool| {
            fs::write(&script, format!(".Effector 'SR1' (\n {body}\n)\n")).unwrap();
            Command::new(env!("CARGO_BIN_EXE_ShineMap"))
                .current_dir(&dir)
                .args(legacy.then_some("--legacy-bugs"))
                .args([
                    "--format",
                    version,
                    "--textures",
                    "Textures",
                    "--output",
                    "out.slv",
                    "+bsp",
                    "room.map",
                ])
                .output()
                .unwrap()
        };
        for (body, diagnostic) in [
            ("Params", "missing Params block"),
            ("Params ( TessSize )", "missing TessSize value"),
            ("Params ( TessSize 32 )", "missing TessSize value"),
            ("Params ( Bogus = 1 )", "invalid Params directive"),
            ("ShineMap ( SurfLight )", "missing SurfLight value"),
            ("ShineMap ( SurfLight 55 )", "missing SurfLight value"),
            ("Layer '0' ( AlphaGen = Wave )", "requires a block"),
            (
                "Layer '0' ( AlphaGen 'Wave' ( Level ) )",
                "missing Wave level",
            ),
            (
                "Layer '0' ( AlphaGen 'Wave' ( Bogus = 1 ) )",
                "invalid Wave directive",
            ),
        ] {
            let failure = run(body, true);
            let error = String::from_utf8_lossy(&failure.stderr);
            assert_eq!(failure.status.code(), Some(1), "{body}: {error}");
            assert!(
                error.contains(diagnostic) && error.contains("probe.ses"),
                "{body}: {error}"
            );
            assert!(!output.exists());
            fs::write(&output, b"keep").unwrap();
            assert!(!run(body, true).status.success());
            assert_eq!(fs::read(&output).unwrap(), b"keep");
            fs::remove_file(&output).unwrap();
            if !body.starts_with("Layer") {
                assert!(run(body, false).status.success(), "{body}");
                fs::remove_file(&output).unwrap();
            }
        }
        for body in [
            "Params ( Bogus = 1\n )",
            "Params ( Cull )",
            "Layer '0' ( AlphaGen 'Wave' ( Bogus = 1\n ) )",
        ] {
            assert!(run(body, true).status.success(), "{body}");
            fs::remove_file(&output).unwrap();
        }
        let compile = |body: &str| {
            assert!(run(body, true).status.success(), "{body}");
            let bytes = fs::read(&output).unwrap();
            fs::remove_file(&output).unwrap();
            bytes
        };
        // A supplied but unreadable scalar follows a different path from
        // an omitted value. The room lies entirely within one 4096-unit cell.
        let alternate = compile("Params ( TessSize = 4096 )");
        assert!(alternate != compile("Params ( TessSize = 0 )"));
        for value in ["()", "= bad", "="] {
            assert_eq!(compile(&format!("Params ( TessSize {value} )")), alternate);
        }
        assert_eq!(
            compile("ShineMap ( SurfLight = )"),
            compile("ShineMap ( SurfLight () )")
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_switch_case_and_availability_match_wine_stage_parsers() {
    for version in ["50", "51"] {
        for (stage, accepted) in [
            ("+BSP", true),
            ("+bsp +VIS -fast", true),
            ("+bsp +visibility -fast", version == "51"),
            ("+bsp +VISx -fast", version == "51"),
            ("+bsp +rad", version == "51"),
            ("+bsp +RADiosity", version == "51"),
            ("+bsp -nowater", true),
            ("+bsp -NoWater", false),
            ("+bsp -NoFog", false),
            ("+bsp -V", false),
            ("+bsp -draw", version == "50"),
            ("+bsp -showseams", version == "51"),
            ("+bsp +vis -delprt", version == "51"),
            ("+bsp +vis -merge", version == "51"),
            ("+bsp +vis -nopassage", version == "51"),
            ("+bsp +light -notracetrees", version == "51"),
            ("+bsp +light -nostitching", version == "51"),
            ("+bsp +light -nofilter", version == "51"),
            ("+bsp +light -accuratefilter", version == "51"),
            ("+bsp +light -nobackfaceculling", version == "51"),
            ("+bsp +light -tracelight", version == "51"),
            ("+bsp +light -radiosity 0", version == "51"),
            ("+bsp +light -vol", version == "51"),
            ("+bsp +light -new", version == "51"),
            ("+bsp +light -samplesize 8", version == "51"),
            ("+bsp +light -stylesmin 6", version == "51"),
            ("+bsp +light -novertexlighting", version == "51"),
            ("+bsp +light -nogridlighting", version == "51"),
            ("+bsp +light -noflarelights", version == "51"),
            ("+bsp +light -patchshadows", version == "51"),
            ("+bsp +light -dump", true),
            ("+bsp +vis -Fast", version == "51"),
            ("+bsp +light -extra", true),
            ("+bsp +light -Extra", version == "51"),
            ("+bsp +LIGHT -EXTRAWIDE", version == "51"),
        ] {
            for legacy in [true, false] {
                let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
                cmd.args(["--dry-run", "--format", version]);
                if legacy {
                    cmd.arg("--legacy-bugs");
                }
                let result = cmd
                    .args(stage.split_whitespace())
                    .arg("room.map")
                    .output()
                    .unwrap();
                assert_eq!(
                    result.status.success(),
                    !legacy || accepted,
                    "v{version} {stage} legacy={legacy}: {}",
                    String::from_utf8_lossy(&result.stderr)
                );
            }
        }
    }
}

#[test]
fn lighting_diagnostics_follow_wine_stage_order() {
    let dir = std::env::temp_dir().join(format!("shine-light-report-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("test.ini"),
        "[LIGHT]\nScalePointLight=.7\nExtraWide=1\nStylesMin=11\nLMResolution=8\n",
    )
    .unwrap();
    for (version, flags, expected) in [
        (
            "50",
            &[][..],
            "Extra wide detail tracing\n\tarea light scaling at 0.125000\n\tpoint light scaling at 3412.500000\n\tDefault Lightmap resolution: 8",
        ),
        (
            "51",
            &["-notracetrees"][..],
            "Extra wide detail tracing\n\tNot tracing Procedural trees\n\tMin styles value: 11\n\tarea light scaling at 0.125000\n\tpoint light scaling at 3412.500000\n\tDefault Lightmap resolution: 8",
        ),
        (
            "51",
            &[
                "-vol",
                "-threads",
                "3",
                "-samplesize",
                "4",
                "-noflarelights",
            ][..],
            "area light scaling at 0.125000\n\tpoint light scaling at 3412.500000\n\tnum threads = 3\n\tNo lighting from Light Flares\n\tDefault Lightmap resolution: 4",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--dry-run",
                "--format",
                version,
                "--ini",
                "test.ini",
                "+bsp",
                "+light",
                "-area",
                ".5",
                "-point",
                ".5",
                "-point",
                "1.3",
            ])
            .args(flags)
            .arg("room.map")
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output.stderr);
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains("sampling: Normal"), "{text}");
        assert!(text.contains(expected), "{text}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_point_factors_round_the_scaled_power_like_wine() {
    let dir = std::env::temp_dir().join(format!("shine-power-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = include_str!("fixtures/room.map").replace("stone", "a_city_1/Vil1")
        + "\n{ classname light origin \"122 82 114\" light 80 }\n";
    fs::write(dir.join("room.map"), source).unwrap();
    fs::write(dir.join("compiler.ini"), "[LIGHT]\nScalePointLight=.7\n").unwrap();
    // Both versions store 7500 * .7 = 5250 before the two CLI factors.
    // Rounding .7 * .5 * 1.3 first loses one unit of integer light power.
    for (version, expected) in [("50", 0x37f61073025605f7), ("51", 0x2fd6ff31cf8a0eb1)] {
        let output = format!("room{version}.slv");
        let result = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--format",
                version,
                "--legacy-bugs",
                "--ini",
                "compiler.ini",
                "--output",
                &output,
                "+bsp",
                "+light",
                "-point",
                ".5",
                "-point",
                "1.3",
                "-x87",
                "room.map",
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(dir.join(output)).unwrap();
        let file = shinemap::spck::ResourceArchive::parse(&bytes).unwrap();
        let mut hash = 0xcbf29ce484222325u64;
        for key in [b"SLighting".as_slice(), b"SGridPoints"] {
            for byte in file.read(key, 1 << 20).unwrap().unwrap() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
        assert_eq!(hash, expected, "v{version}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_object_edits_and_ignored_leaks_accept_bsp_flags() {
    let dir = std::env::temp_dir().join(format!("shine-bsp-flags-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let room = include_str!("fixtures/room.map");
    fs::write(dir.join("room.map"), room).unwrap();
    fs::write(dir.join("edit.map"), room.replace("80 80 80", "72 88 64")).unwrap();
    let (walls, _) = room.rsplit_once("\n{\n(0 0 0)").unwrap();
    let open = format!("{walls}\n}}\n{{classname info_player_start origin \"80 80 80\"}}\n");
    fs::write(dir.join("open.map"), open).unwrap();
    for version in ["50", "51"] {
        let run = |source: &str, flags: &str| {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.current_dir(&dir).arg("--legacy-bugs");
            if source == "edit.map" {
                cmd.args(["--from", "base.slv"]);
            } else {
                cmd.args(["--format", version]);
            }
            let result = cmd
                .args(["--output", "result.slv", "+bsp"])
                .args(flags.split_whitespace())
                .arg(source)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "v{version} {flags}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            let path = dir.join("result.slv");
            let bytes = fs::read(&path).unwrap();
            fs::remove_file(path).unwrap();
            bytes
        };
        let base = run("room.map", "");
        fs::write(dir.join("base.slv"), &base).unwrap();
        let edited = run("edit.map", "-onlyobjs");
        assert!(edited != base);
        let flags = "-nofog -notjunc -leaktest -ignoreleak";
        assert!(run("edit.map", &format!("-onlyobjs {flags}")) == edited);
        assert!(run("edit.map", &format!("{flags} -onlyobjs")) == edited);
        if version == "51" {
            assert!(run("edit.map", "-onlyobjs -showseams") == edited);
        }
        let lit = run("edit.map", "-onlyobjs +light -x87");
        assert!(run("edit.map", "-onlyobjs -leaktest +light -x87") == lit);
        assert!(fs::read(dir.join("base.slv")).unwrap() == base);
        let ignored = run("open.map", "-ignoreleak");
        for flags in [
            "-leaktest -ignoreleak",
            "-ignoreleak -leaktest",
            "-ignoreleak +bsp -leaktest",
        ] {
            assert!(run("open.map", flags) == ignored);
        }
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_unterminated_ini_header_uses_default_spacing() {
    let dir = std::env::temp_dir().join(format!("shine-header-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("room.map"), include_bytes!("fixtures/room.map")).unwrap();
    for version in ["50", "51"] {
        let run = |ini: &str, legacy: bool| {
            fs::write(dir.join("compiler.ini"), ini).unwrap();
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.current_dir(&dir)
                .args(["--format", version, "--ini", "compiler.ini"]);
            if legacy {
                cmd.arg("--legacy-bugs");
            }
            let result = cmd
                .args(["--output", "room.slv", "+bsp", "+light", "-x87", "room.map"])
                .output()
                .unwrap();
            let path = dir.join("room.slv");
            let stderr = String::from_utf8_lossy(&result.stderr);
            if !legacy {
                assert!(!result.status.success());
                assert!(stderr.contains("invalid section at line 1"), "{stderr}");
                assert!(!path.exists());
                return Vec::new();
            }
            assert!(result.status.success(), "{stderr}");
            let bytes = fs::read(&path).unwrap();
            fs::remove_file(path).unwrap();
            bytes
        };
        let broken = "[LIGHT\r\nLMResolution=8\r\n";
        run(broken, false);
        let default = run("[LIGHT]\r\nLMResolution=16\r\n", true);
        let fine = run("[LIGHT]\r\nLMResolution=8\r\n", true);
        assert!(fine != default);
        assert!(run(broken, true) == default);
        assert!(run("[LIGHT]\r\n[broken\r\nLMResolution=8\r\n", true) == fine);
        assert!(run("[LIGHT]\r\n[]\r\nLMResolution=8\r\n", true) == default);
        let later = "[LIGHT\r\nLMResolution=16\r\n[LIGHT]\r\nLMResolution=8\r\n";
        assert!(run(later, true) == fine);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn ini_precedes_repeated_light_factors_and_vis_level() {
    let dir = std::env::temp_dir().join(format!("shine-scales-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(
        dir.join("compiler.ini"),
        "[VIS]\nTestLevel=3\n[LIGHT]\nScalePointLight=.7\nScalePointLight=2\nScaleAreaLight=1e-30\n",
    )
    .unwrap();
    for version in ["50", "51"] {
        for legacy in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.current_dir(&dir)
                .args(["--format", version, "--ini", "compiler.ini"]);
            if legacy {
                cmd.arg("--legacy-bugs");
            }
            cmd.args(["--dry-run", "+bsp", "+vis", "-level", "0", "+light"]);
            // CLI factors alone overflow for area and round differently for point.
            let output = cmd
                .args([
                    "-area", "1e30", "-point", ".8", "-area", "1e10", "-point", ".9", "room",
                ])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let text = String::from_utf8(output.stdout).unwrap();
            assert!(text.contains("point_scale: 0.504"), "{text}");
            assert!(text.contains("area_scale: 10000000000.0"), "{text}");
            assert!(!text.contains("testlevel = 3"));
            assert_eq!(text.contains("testlevel = 0"), version == "50");
        }
    }
    fs::write(dir.join("compiler.ini"), "[LIGHT]\nScalePointLight=1e30\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .current_dir(&dir)
        .args([
            "--ini",
            "compiler.ini",
            "--dry-run",
            "+light",
            "-point",
            "1e10",
            "-point",
            "0",
            "room",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("-point scale overflow"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fresh_compiler_logs_record_success_and_failure() {
    let dir = std::env::temp_dir().join(format!("shine-log-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("room.map"), include_bytes!("fixtures/room.map")).unwrap();
    let run = |log: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args(["--log", log])
            .args(args)
            .output()
            .unwrap()
            .status
            .code()
            .unwrap()
    };
    assert_eq!(run("preview.log", &["--dry-run", "+bsp", "room.map"]), 0);
    assert!(!dir.join("preview.log").exists());
    fs::write(
        dir.join("test.ini"),
        "[VIS]\nTestLevel=2\n[LIGHT]\nNoTraceTrees=1\n",
    )
    .unwrap();
    let args = [
        "--format",
        "51",
        "--ini",
        "test.ini",
        "--output",
        "room.slv",
        "+bsp",
        "-noweld",
        "-nomerge",
        "-nosubdiv",
        "-nofill",
        "-micro",
        "12.5",
        "-verboseobjects",
        "+vis",
        "-fast",
        "-level",
        "4",
        "+light",
        "room.map",
    ];
    assert_eq!(run("./room.slv", &args), 2);
    assert!(!dir.join("room.slv").exists());
    assert_eq!(run("build.log", &args), 0);
    let report = fs::read_to_string(dir.join("build.log")).unwrap();
    assert!(report.contains("Map: room.map\r\n"));
    assert!(report.contains("\tnoweld = true\r\n\tnofill = true\r\n\tnomerge = true\r\n\tnosubdiv = true\r\n\tmicrovolume = 12.500000\r\n\tverboseobjects = true\r\n"));
    assert!(report.contains("\tfastvis = true\r\n\ttestlevel = 4\r\n"));
    assert!(!report.contains("testlevel = 2"));
    assert!(report.contains("\tNot tracing Procedural trees\r\n"));
    assert!(report.contains("fast: true") && report.contains("Done compile level file 'room.slv'"));
    assert_eq!(run("build.log", &args), 1);
    assert_eq!(report, fs::read_to_string(dir.join("build.log")).unwrap());
    assert_eq!(
        run(
            "error.log",
            &["--output", "other.slv", "+bsp", "missing.map"]
        ),
        1
    );
    let error = fs::read_to_string(dir.join("error.log")).unwrap();
    assert!(error.contains("ERROR:") && error.contains("missing.map"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn directory_mode_keeps_portals_until_successful_vis() {
    let dir = std::env::temp_dir().join(format!("shine-paths-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for folder in ["Bin", "source", "out", "work", "scratch"] {
        fs::create_dir(dir.join(folder)).unwrap();
    }
    fs::write(dir.join("Bin/compiler.ini"),
        "[Directories]\nMapsPath=..\\source\nMapsPath=wrong\nSlvPath=../out\nTempPath=../work\n[Directories]\nTexturesPath=missing\n").unwrap();
    fs::write(
        dir.join("source/room.map"),
        include_bytes!("fixtures/room.map"),
    )
    .unwrap();
    let run = |args: &[&str], success| {
        let out = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .env("TMPDIR", dir.join("scratch"))
            .env("TMP", dir.join("scratch"))
            .env("TEMP", dir.join("scratch"))
            .args(["--ini", "Bin/compiler.ini"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    for path in ["out/room.slv", "work/room.spt", "work/room.lin"] {
        run(&["--vis-checkpoint", path, "+bsp", "+vis", "room"], false);
        assert!(!dir.join(path).exists());
    }
    run(&["--output", "work/room.spt", "+bsp", "room"], false);
    assert!(!dir.join("work/room.spt").exists());
    run(&["+bsp", "-tmpout", "room"], true);
    let portal = dir.join("work/room.spt");
    assert_eq!(fs::read(&portal).unwrap(), b"PRT1\r\n1\r\n0\r\n");
    assert!(dir.join("scratch/room.slv").is_file());
    run(&["+vis", "-tmpin", "-tmpout", "-delprt", "room"], false);
    assert!(portal.is_file());
    run(&["+vis", "-tmpin", "-delprt", "room"], true);
    assert!(!portal.exists());
    run(
        &["--output", "both.slv", "+bsp", "+vis", "-delprt", "room"],
        true,
    );
    assert!(!portal.exists());
    assert_eq!(
        fs::read(dir.join("out/room.slv")).unwrap(),
        fs::read(dir.join("both.slv")).unwrap()
    );
    fs::create_dir(dir.join("scripts")).unwrap();
    fs::create_dir(dir.join("images")).unwrap();
    fs::write(dir.join("Bin/compiler.ini"),
        "[Directories]\nMapsPath=../source\nSlvPath=../out\nTexturesPath=../images\nEffectorsPath=../scripts\n").unwrap();
    fs::write(
        dir.join("scripts/test.ses"),
        ".StartScript\n.Effector 'stone'\n(\n ShineMap\n (\n SurfLight = 55\n )\n)\n.EndScript\n",
    )
    .unwrap();
    fs::write(
        dir.join("source/emit.map"),
        include_str!("fixtures/room.map")
            .replace("a_city_1/Vil1", "stone")
            .replace("a_city_1/Vil2", "stone")
            .replace("a_city_1/SR1", "stone")
            .replace("a_city_1/POL1a", "stone"),
    )
    .unwrap();
    run(&["+bsp", "emit"], true);
    run(&["--output", "lit.slv", "+light", "emit"], true);
    run(&["--output", "joined.slv", "+bsp", "+light", "emit"], false);
    fs::remove_file(dir.join("Bin/TempShineMap/emit.spt")).unwrap();
    run(&["--output", "joined.slv", "+bsp", "+light", "emit"], true);
    let bytes = fs::read(dir.join("lit.slv")).unwrap();
    let archive = shinemap::spck::ResourceArchive::parse(&bytes).unwrap();
    let tex = archive.read(b"STexInfo", 65536).unwrap().unwrap();
    assert_eq!(&tex[36..40], &55i32.to_le_bytes());
    assert!(bytes == fs::read(dir.join("joined.slv")).unwrap());
    // Overriding just TexturesPath still uses the installed SES directory.
    fs::create_dir_all(dir.join("Data/Effectors")).unwrap();
    fs::copy(
        dir.join("scripts/test.ses"),
        dir.join("Data/Effectors/test.ses"),
    )
    .unwrap();
    fs::write(
        dir.join("Bin/compiler.ini"),
        "[Directories]\nMapsPath=../source\nSlvPath=../out\nTexturesPath=../images\n",
    )
    .unwrap();
    fs::remove_file(dir.join("Bin/TempShineMap/emit.spt")).unwrap();
    run(
        &["--output", "installed.slv", "+bsp", "+light", "emit"],
        true,
    );
    assert!(bytes == fs::read(dir.join("installed.slv")).unwrap());
    fs::write(dir.join("Bin/compiler.ini"), "[BSP]\nVerbose=1\n").unwrap();
    fs::create_dir(dir.join("Bin/Maps")).unwrap();
    fs::create_dir_all(dir.join("Data/Maps")).unwrap();
    fs::copy(
        dir.join("source/room.map"),
        dir.join("Bin/Maps/default.map"),
    )
    .unwrap();
    run(&["+bsp", "default"], true);
    assert!(dir.join("Data/Maps/default.slv").is_file());
    assert!(dir.join("Bin/TempShineMap/default.spt").is_file());
    run(
        &["--output", "edited.slv", "+bsp", "-onlyobjs", "default"],
        true,
    );
    assert_eq!(
        fs::read(dir.join("edited.slv")).unwrap(),
        fs::read(dir.join("Data/Maps/default.slv")).unwrap()
    );
    run(
        &[
            "--legacy-bugs",
            "--output",
            "legacy-edited.slv",
            "+bsp",
            "-onlyobjs",
            "default",
        ],
        true,
    );
    assert_eq!(
        fs::read(dir.join("legacy-edited.slv")).unwrap(),
        fs::read(dir.join("Data/Maps/default.slv")).unwrap()
    );
    let room = include_str!("fixtures/room.map");
    let (walls, _) = room.rsplit_once("\n{\n(0 0 0)").unwrap();
    let open = format!("{walls}\n}}\n{{classname info_player_start origin \"80 80 80\"}}\n");
    fs::write(dir.join("Bin/Maps/leak.map"), open).unwrap();
    run(&["--legacy-bugs", "+bsp", "-leaktest", "leak"], false);
    let trail = dir.join("Bin/TempShineMap/leak.lin");
    let bytes = fs::read(&trail).unwrap();
    assert!(bytes.ends_with(b"\r\n"));
    fs::remove_file(&trail).unwrap();
    run(&["+bsp", "+vis", "-delprt", "leak"], false);
    assert_eq!(fs::read(&trail).unwrap(), bytes);
    assert!(!dir.join("Data/Maps/leak.slv").exists());
    run(&["--legacy-bugs", "+bsp", "leak"], false);
    assert_eq!(bytes, fs::read(&trail).unwrap());
    fs::remove_file(&trail).unwrap();
    run(&["--legacy-bugs", "+bsp", "leak"], true);
    assert_eq!(bytes, fs::read(trail).unwrap());
    assert!(dir.join("Data/Maps/leak.slv").is_file());
    assert!(!dir.join("Bin/TempShineMap/leak.spt").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn v51_aliases_and_legacy_mode_preview_without_opening_input() {
    let output = Command::new(env!("CARGO_BIN_EXE_ShineMap"))
        .args([
            "--dry-run",
            "--legacy-bugs",
            "--vis-checkpoint",
            "unused.vis",
            "+VISibility",
            "+RAD",
            "-radiosity",
            "2",
            "-volume",
            "missing.spt",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("legacy_bugs: true"));
    assert!(stdout.contains("volume: Some(") && stdout.contains("radiosity: 2"));
}

#[test]
fn ini_defaults_follow_new_and_archived_sbsp_versions() {
    let dir = std::env::temp_dir().join(format!("shinemap-switches-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let ini = dir.join("compiler.ini");
    fs::write(
        &ini,
        "[BSP]\nVerbose=1\n[LIGHT]\nStylesMin=11\nNoFlareLights=yes\n",
    )
    .unwrap();
    for version in ["50", "51"] {
        let base = dir.join(format!("base{version}.slv"));
        let relit = dir.join(format!("relit{version}.slv"));
        for update in [false, true] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_ShineMap"));
            cmd.arg("--ini").arg(&ini);
            if update {
                cmd.arg("--output")
                    .arg(&relit)
                    .args(["+rad", "-v"])
                    .arg(&base);
            } else {
                cmd.args(["--format", version, "--output"])
                    .arg(&base)
                    .args(["+bsp", "-threads", "1", "+light", "tests/fixtures/room.map"]);
            }
            let output = cmd.output().unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.contains("LightOptions"));
            assert_eq!(stdout.contains("styles_min: Some(11)"), version == "51");
            assert_eq!(stdout.contains("no_flare_lights: true"), version == "51");
        }
    }
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn v51_debug_map_sidecars_match_wine() {
    let dir = std::env::temp_dir().join(format!("shine-debug-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let run = |mode: &str, name: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--format",
                "51",
                "--output",
                name,
                "+bsp",
                mode,
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/room.map"),
            ])
            .output()
            .unwrap()
    };
    let fake = run("-fakemap", "room.slv");
    assert!(fake.status.success(), "{:?}", fake.stderr);
    assert!(dir.join("room.slv").exists());
    let expanded = run("-testexpand", "expanded.slv");
    assert!(!expanded.status.success());
    assert!(String::from_utf8_lossy(&expanded.stderr).contains("after expanding"));
    assert!(!dir.join("expanded.slv").exists());
    assert!(!run("-fakemap", "again.slv").status.success());
    assert!(!dir.join("again.slv").exists());
    for (name, expected) in [
        ("fakemap.map", 0xfdd39a37884bd08e),
        ("expanded.map", 0x35ed5daba2f48917),
    ] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        assert_eq!(hash, expected, "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn v51_dump_preserves_archive_and_reports_wine_room_samples() {
    let dir = std::env::temp_dir().join(format!("shine-mask-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let source = concat!(
        include_str!("fixtures/room.map"),
        "\n{\n\"classname\" \"light\"\n\"origin\" \"80 80 80\"\n\"light\" \"300\"\n}\n"
    );
    std::fs::write(dir.join("lit.map"), source).unwrap();
    for (name, args) in [("plain.slv", &[][..]), ("dump.slv", &["-dump"][..])] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_ShineMap"))
            .current_dir(&dir)
            .args([
                "--format",
                "51",
                "--legacy-bugs",
                "--output",
                name,
                "+bsp",
                "+light",
                "-threads",
                "4",
            ])
            .args(args)
            .arg("lit.map")
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        let text = String::from_utf8(out.stdout).unwrap();
        let rows = text.lines().filter(|row| *row == "000000000").count();
        assert_eq!(rows, if args.is_empty() { 0 } else { 54 });
    }
    assert!(
        std::fs::read(dir.join("plain.slv")).unwrap()
            == std::fs::read(dir.join("dump.slv")).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}
