//! Integration tests for the `info`, `list` and `view` commands.

use assert_cmd::Command;
use predicates::prelude::*;

fn cmd() -> Command {
    let mut c = Command::cargo_bin("sprcmtrd").unwrap();
    c.current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_remove("RUST_LOG")
        .env("SPRCMTRD_CONFIG", "/nonexistent/config.toml");
    c
}

#[test]
fn info_prints_summary_and_tables() {
    cmd()
        .args(["info", "tests/data/fault_1999.dat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Station       SUBSTATION A"))
        .stdout(predicate::str::contains("Revision      1999"))
        .stdout(predicate::str::contains("Sample rates  2 kHz (samples 1-400)"))
        .stdout(predicate::str::contains("Analog channels"))
        .stdout(predicate::str::contains("CB_OPEN"))
        .stdout(predicate::str::contains("Synthetic phase A to ground fault"));
}

#[test]
fn info_no_extra_skips_header() {
    cmd()
        .args(["info", "--no-extra", "tests/data/fault_1999.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Synthetic").not());
}

#[test]
fn info_and_check_keep_escape_sequences_from_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = "EVIL\x1b]0;title\x07,D,1999\n1,1A,0D\n1,IA\x1b[2J,A,,A,1,0,0,-100,100,1,1,P\n50\n1\n1000,1\n\
01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n";
    std::fs::write(dir.path().join("esc.cfg"), cfg).unwrap();
    std::fs::write(dir.path().join("esc.dat"), "1,0,1\n").unwrap();
    std::fs::write(dir.path().join("esc.hdr"), "note\x1b[31m red\r\n").unwrap();
    let no_escape = || predicate::str::contains("\x1b").not();
    cmd()
        .arg("info")
        .arg(dir.path().join("esc.cfg"))
        .assert()
        .success()
        .stdout(no_escape())
        .stdout(predicate::str::contains("EVIL\u{FFFD}]0;title\u{FFFD}"))
        .stdout(predicate::str::contains("note\u{FFFD}[31m red"));
    cmd()
        .arg("check")
        .arg(dir.path().join("esc.cfg"))
        .assert()
        .stdout(no_escape())
        .stdout(predicate::str::contains(
            "control characters in names, ids or units were replaced",
        ));
}

#[test]
fn info_json_is_valid() {
    let out = cmd()
        .args(["info", "--json", "tests/data/combined_2013.cff"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["config"]["revision"], "Rev2013");
    assert_eq!(v["config"]["data_format"], "Float32");
    assert_eq!(v["samples"], 800);
    assert_eq!(v["config"]["analog"].as_array().unwrap().len(), 4);
    assert!(v["info"].as_str().unwrap().contains("Source=synthetic"));
}

#[test]
fn info_binary32_2013() {
    let out = cmd()
        .args(["info", "--json", "tests/data/fault_2013.dat"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["config"]["revision"], "Rev2013");
    assert_eq!(v["config"]["data_format"], "Binary32");
    assert_eq!(v["config"]["analog"].as_array().unwrap().len(), 8);
    assert_eq!(v["config"]["binary"].as_array().unwrap().len(), 10);
    assert_eq!(v["samples"], 4001);
    assert_eq!(v["duration_s"], 2.0);
    assert_eq!(v["trigger_offset_s"], 0.5);
}

#[test]
fn info_ascii_1999_long() {
    let out = cmd()
        .args(["info", "--json", "tests/data/reclose_1999_ascii.dat"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["config"]["revision"], "Rev1999");
    assert_eq!(v["config"]["data_format"], "Ascii");
    assert_eq!(v["config"]["analog"].as_array().unwrap().len(), 6);
    assert_eq!(v["config"]["binary"].as_array().unwrap().len(), 6);
    assert_eq!(v["config"]["sample_rates"][0]["rate"], 1000.0);
    assert_eq!(v["samples"], 4001);
    assert_eq!(v["duration_s"], 4.0);
    assert_eq!(v["trigger_offset_s"], 1.0);
    // The whole .dat parses (view reads every sample).
    cmd()
        .args([
            "view",
            "tests/data/reclose_1999_ascii.cfg",
            "--channels",
            "IA,LOCKOUT",
            "--width",
            "80",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("D6 LOCKOUT"));
}

#[test]
fn view_binary32_2013() {
    cmd()
        .args([
            "view",
            "tests/data/fault_2013.cfg",
            "--channels",
            "IB,CB_CLOSED",
            "--width",
            "80",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("A2 IB [A]"))
        .stdout(predicate::str::contains("D7 CB_CLOSED"));
}

#[test]
fn list_shows_recordings_and_errors() {
    cmd()
        .args(["list", "tests/data", "--sort", "name"])
        .assert()
        .success()
        .stdout(
            predicate::str::is_match(
                r"(?s)broken\.cfg.*combined_2013\.cff.*fault_1999\.cfg.*fault_2013\.cfg.*fault_2013_uppercase\.cfg.*old_1991\.cfg.*reclose_1999_ascii\.cfg.*test_ascii\.cff.*test_ascii_uppercase\.CFF",
            )
            .unwrap(),
        )
        .stdout(predicate::str::contains("channel count 5 does not match"));
}

#[test]
fn list_searches_subdirectories_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("station/2024");
    std::fs::create_dir_all(&nested).unwrap();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
    for f in ["fault_1999.cfg", "fault_1999.dat"] {
        std::fs::copy(format!("{data}/{f}"), nested.join(f)).unwrap();
    }
    std::fs::copy(format!("{data}/old_1991.cfg"), dir.path().join("old_1991.cfg")).unwrap();
    std::fs::copy(format!("{data}/old_1991.dat"), dir.path().join("old_1991.dat")).unwrap();

    cmd()
        .arg("list")
        .arg(dir.path())
        .assert()
        .success()
        // Path shown relative to DIR, with the platform's separator.
        .stdout(predicate::str::contains(
            std::path::Path::new("station")
                .join("2024")
                .join("fault_1999.cfg")
                .display()
                .to_string(),
        ))
        .stdout(predicate::str::contains("old_1991.cfg"));
    cmd()
        .args(["list", "--no-recursive"])
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("fault_1999").not())
        .stdout(predicate::str::contains("old_1991.cfg"));
}

#[test]
fn list_valid_hides_broken_recordings() {
    let dir = tempfile::tempdir().unwrap();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
    for f in ["broken.cfg", "fault_1999.cfg", "fault_1999.dat", "old_1991.cfg"] {
        std::fs::copy(format!("{data}/{f}"), dir.path().join(f)).unwrap();
    }

    // old_1991.cfg parses but has no data file.
    cmd()
        .args(["list", "--valid"])
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("fault_1999.cfg"))
        .stdout(predicate::str::contains("broken.cfg").not())
        .stdout(predicate::str::contains("old_1991.cfg").not())
        .stdout(
            predicate::str::contains("error")
                .not()
                .or(predicate::str::is_match(r"error\s*\n").unwrap()),
        );

    std::fs::remove_file(dir.path().join("fault_1999.cfg")).unwrap();
    cmd()
        .args(["list", "--valid"])
        .arg(dir.path())
        .assert()
        .success()
        .stdout("")
        .stderr(predicate::str::contains("no valid COMTRADE recordings"));
}

#[test]
fn list_filter() {
    cmd()
        .args(["list", "tests/data", "--filter", "^fault"])
        .assert()
        .success()
        .stdout(predicate::str::contains("fault_1999.cfg"))
        .stdout(predicate::str::contains("old_1991").not());
    cmd()
        .args(["list", "tests/data", "--filter", "("])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid --filter"));
}

#[test]
fn view_plots_selected_channels() {
    cmd()
        .args([
            "view",
            "tests/data/old_1991.cfg",
            "--channels",
            "IA,d2",
            "--width",
            "80",
            "--height",
            "6",
            "--from",
            "-10",
            "--to",
            "40",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("A1 IA [A]"))
        .stdout(predicate::str::contains("D2 TRIP"))
        .stdout(predicate::str::contains("VA").not())
        .stdout(predicate::str::contains("-10.00 ms"))
        .stdout(predicate::str::contains("█"));
}

#[test]
fn view_rejects_unknown_channel_and_empty_window() {
    cmd()
        .args(["view", "tests/data/fault_1999.cfg", "--channels", "XX"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown channel 'XX'"));
    cmd()
        .args(["view", "tests/data/fault_1999.cfg", "--from", "10", "--to", "5"])
        .assert()
        .code(1);
}

#[test]
fn completions_to_stdout_and_file() {
    cmd()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("complete -o nospace -o bashdefault"))
        .stdout(predicate::str::contains("COMPLETE=\"bash\""));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("_sprcmtrd");
    cmd()
        .args(["completions", "zsh", "--output"])
        .arg(&path)
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("wrote zsh completions"));
    assert!(std::fs::read_to_string(&path).unwrap().contains("#compdef sprcmtrd"));

    // Missing directory: error with the path, exit code 3 (file not found).
    cmd()
        .args(["completions", "fish", "-o"])
        .arg(dir.path().join("missing/dir/sprcmtrd.fish"))
        .assert()
        .code(3)
        .stderr(predicate::str::contains("creating"));
    cmd().args(["completions", "tcsh"]).assert().code(2);
}

#[test]
fn exit_codes() {
    // Missing file.
    cmd().args(["info", "tests/data/nope.cfg"]).assert().code(3);
    // .cfg without .dat.
    cmd()
        .args(["view", "tests/data/broken.cfg"])
        .assert()
        .code(3)
        .stderr(predicate::str::contains("missing file"));
    // Invalid content.
    cmd()
        .args(["info", "tests/data/broken.cfg"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains("cfg line 2"));
    // Invalid arguments.
    cmd().args(["list", "--sort", "bogus"]).assert().code(2);
}

#[test]
fn invalid_config_file_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    // Any name is a theme name (checked when the TUI loads it), a number isn't.
    std::fs::write(&path, "theme = 3\n").unwrap();
    cmd()
        .env("SPRCMTRD_CONFIG", &path)
        .args(["list", "tests/data"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid config"));
}

/// Runs sprcmtrd with `args`, reads one line of its output and closes the
/// pipe, like `| head -1`; returns the exit status and stderr.
#[cfg(unix)]
fn closed_after_one_line(args: &[&str]) -> (std::process::ExitStatus, String) {
    use std::io::{BufRead, BufReader, Read};
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_sprcmtrd"))
        .args(args)
        .env("SPRCMTRD_CONFIG", "/nonexistent/config.toml")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(!line.is_empty());
    // The reader is dropped here: the pipe is closed.
    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    (child.wait().unwrap(), stderr)
}

#[cfg(unix)]
#[test]
fn a_closed_pipe_ends_quietly() {
    // Each writes far more than a pipe holds (64 KiB), so writing goes on
    // after the reader has gone.
    for args in [
        &["export", "tests/data/fault_2013.cfg"][..],
        &["export", "tests/data/fault_2013.cfg", "--format", "json"],
        &["trend", "tests/data/fault_2013.cfg", "--step", "0.5ms"],
    ] {
        let (status, stderr) = closed_after_one_line(args);
        assert!(status.success(), "{args:?}: {status} {stderr}");
        assert_eq!(stderr, "", "{args:?}");
    }
}

#[test]
fn option_combinations_are_usage_errors() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.cfg");
    let out = out.to_str().unwrap();
    let (a, b) = ("tests/data/fault_2013.cfg", "tests/data/test_ascii.cff");
    for (args, message) in [
        (
            vec!["compare", a, b, "--plot", "--format", "json"],
            "leave out --format",
        ),
        (vec!["compare", a, b, "--format", "csv"], "--format csv needs --trend"),
        (vec!["phasors", a, "--cycles", "0"], "must be above 0"),
        (vec!["compare", a, b, "--cycles=-1"], "must be above 0"),
        (
            vec!["frequency", a, "--method", "crossings", "--cycles", "1.5"],
            "whole number",
        ),
        (
            vec!["impedance", a, "--voltage", "VA,VB,VC"],
            "give both --voltage and --current",
        ),
        (
            vec!["convert", a, "-o", out, "--rev", "1999", "--format", "float32"],
            "needs revision 2013",
        ),
    ] {
        let assert = cmd().args(&args).assert().code(2);
        let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
        assert!(stderr.contains(message), "{args:?}: {stderr}");
        assert!(!stderr.contains("unsupported:"), "{args:?}: {stderr}");
    }
    // Errors that depend on the recording stay 1.
    cmd()
        .args(["phasors", a, "--channels", "NOPE"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown channel 'NOPE'"));
}

#[test]
fn window_and_channel_options_read_the_same_everywhere() {
    let help = |command: &str| {
        let out = cmd().args([command, "--help"]).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let lines = |text: &str, option: &str| {
        let start = text
            .find(&format!("      --{option} "))
            .unwrap_or_else(|| panic!("--{option}:\n{text}"));
        // Clap puts the help beside or below the option, by command.
        let raw = text[start..].split("\n      --").next().unwrap();
        raw.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let view = help("view");
    for command in ["stats", "export", "cut", "events"] {
        let other = help(command);
        for option in ["from", "to"] {
            assert_eq!(lines(&other, option), lines(&view, option), "{command} --{option}");
        }
        if command != "events" {
            assert_eq!(
                lines(&other, "channels"),
                lines(&view, "channels"),
                "{command} --channels"
            );
        }
    }
    assert!(lines(&view, "from").contains("Start of the time window in ms relative to the trigger"));
    assert!(lines(&help("events"), "channels").contains("Binary channels"));
}

#[test]
fn themes_lists_and_prints() {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themes");
    std::fs::create_dir_all(&themes).unwrap();
    std::fs::write(
        themes.join("mine.toml"),
        "extends = \"nord\"\n[colors]\naccent = \"#ebcb8b\"\n",
    )
    .unwrap();
    std::fs::write(themes.join("broken.toml"), "kind = \"dark\"\ncolours = 1\n").unwrap();
    let config = dir.path().join("config.toml");

    let out = cmd().env("SPRCMTRD_CONFIG", &config).arg("themes").assert().success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let names: Vec<&str> = stdout
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert_eq!(
        names,
        [
            "dark",
            "light",
            "atom-one-dark",
            "nord",
            "nord-night",
            "solarized-dark",
            "tokyonight",
            "broken",
            "mine"
        ]
    );
    assert!(stdout.contains(&themes.join("mine.toml").display().to_string()));
    assert!(stdout.lines().any(|l| l.starts_with("broken") && l.contains("invalid")));
    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(stderr.contains("broken.toml") && stderr.contains("colours"), "{stderr}");

    let out = cmd()
        .env("SPRCMTRD_CONFIG", &config)
        .args(["themes", "--print", "mine"])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("accent = \"#ebcb8b\""), "{stdout}");
    assert!(stdout.contains("background = \"#2e3440\""));
    assert!(stdout.contains("border = \"rounded\""));

    cmd()
        .env("SPRCMTRD_CONFIG", &config)
        .args(["themes", "--print", "nordd"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown theme 'nordd'"));
    // Commands don't fail on a theme that doesn't load; only colors depend on it.
    cmd()
        .env("SPRCMTRD_CONFIG", &config)
        .args(["check", "tests/data/fault_1999.cfg", "--theme", "nordd"])
        .assert()
        .success();
}

#[test]
fn convert_writes_cfg_dat_and_cff() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("fault.cff");
    cmd()
        .args(["convert", "tests/data/fault_1999.cfg", "--output"])
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::contains("(1999 BINARY) ->"))
        .stdout(predicate::str::contains("(2013 BINARY)"))
        .stdout(predicate::str::contains(
            "read back: 400 samples, 4 analog, 4 binary channels",
        ));
    // The .hdr of the source goes into the combined file.
    cmd()
        .arg("info")
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::contains("Revision      2013"));

    let out = dir.path().join("float.cfg");
    cmd()
        .args([
            "convert",
            "tests/data/combined_2013.cff",
            "--rev",
            "1999",
            "--format",
            "binary",
            "-o",
        ])
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::contains("note: IA: rescaled to 16-bit integers"));
    assert!(dir.path().join("float.dat").exists());
    assert!(dir.path().join("float.hdr").exists());
    cmd()
        .args(["info", "--json"])
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::contains("\"data_format\": \"Binary\""));
}

#[test]
fn convert_refuses_bad_targets_and_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.cfg");
    let convert = |args: &[&str], out: &std::path::Path| {
        cmd()
            .args(["convert", "tests/data/fault_1999.cfg"])
            .args(args)
            .arg("-o")
            .arg(out)
            .assert()
    };
    convert(&["--rev", "1999", "--format", "float32"], &out)
        .code(2)
        .stderr(predicate::str::contains("FLOAT32 data needs revision 2013"));
    convert(&["--rev", "1999"], &dir.path().join("x.cff"))
        .code(2)
        .stderr(predicate::str::contains("needs revision 2013"));
    convert(&[], &dir.path().join("x.txt"))
        .code(1)
        .stderr(predicate::str::contains("must end in .cfg or .cff"));
    assert!(!out.exists());

    convert(&[], &out).success();
    convert(&[], &out)
        .code(1)
        .stderr(predicate::str::contains("already exists (use --force"));
    convert(&["--force"], &out).success();

    // Never the source itself, not even with --force.
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
    for f in ["fault_1999.cfg", "fault_1999.dat"] {
        std::fs::copy(format!("{data}/{f}"), dir.path().join(f)).unwrap();
    }
    let src = dir.path().join("fault_1999.cfg");
    cmd()
        .arg("convert")
        .arg(&src)
        .args(["--format", "ascii", "--force", "-o"])
        .arg(&src)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("part of the source recording"));
    assert_eq!(
        std::fs::read(&src).unwrap(),
        std::fs::read(format!("{data}/fault_1999.cfg")).unwrap()
    );

    cmd().args(["convert", "missing.cfg", "-o"]).arg(&out).assert().code(3);
}

#[test]
fn export_csv_with_selection() {
    cmd()
        .args(["export", "tests/data/fault_1999.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "sample,time_ms,IA [A],IB [A],IC [A],VA [kV],START,TRIP,CB_OPEN,SPARE\n\
             1,-60,0,-346.4,346.4,0,0,0,0,0\n2,-59.5,62.6,-373.4,310.8,14.08,0,0,0,0\n",
        ));

    // 2 kHz: -1 ms .. 1 ms is 5 samples, every 2nd of them is 3.
    let out = cmd()
        .args([
            "export",
            "tests/data/fault_1999.cfg",
            "--channels",
            "IB,d2",
            "--from",
            "-1",
            "--to",
            "1",
        ])
        .args(["--every", "2", "--absolute"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "sample,time,IB [A],TRIP");
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[1].starts_with("119,2024-03-15T08:30:00.059000,"), "{text}");

    cmd()
        .args(["export", "tests/data/fault_1999.cfg", "--channels", "NOPE"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown channel 'NOPE'"));
    cmd()
        .args(["export", "tests/data/fault_1999.cfg", "--every", "0"])
        .assert()
        .code(2);
}

#[test]
fn export_json_to_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("old.json");
    cmd()
        .args(["export", "tests/data/old_1991.cfg", "--channels", "IA,TRIP", "-o"])
        .arg(&out)
        .assert()
        .success()
        .stderr(predicate::str::contains("wrote 100 samples × 2 channels"));
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(v["revision"], "1991");
    assert_eq!(v["side"], "primary");
    assert_eq!(v["time_ms"].as_array().unwrap().len(), 100);
    assert_eq!(v["analog"][0]["id"], "IA");
    // 99999 marks a missing value in the 1991 data file.
    assert!(v["analog"][0]["values"][50].is_null());
    assert_eq!(v["binary"][0]["values"][50], 1);

    // Never over a file of the recording.
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
    for f in ["old_1991.cfg", "old_1991.dat"] {
        std::fs::copy(format!("{data}/{f}"), dir.path().join(f)).unwrap();
    }
    let dat = dir.path().join("old_1991.dat");
    cmd()
        .arg("export")
        .arg(dir.path().join("old_1991.cfg"))
        .arg("-o")
        .arg(&dat)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("part of the source recording"));
    assert_eq!(
        std::fs::read(&dat).unwrap(),
        std::fs::read(format!("{data}/old_1991.dat")).unwrap()
    );
}

#[test]
fn cut_window_and_channels() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("short.cfg");
    cmd()
        .args(["cut", "tests/data/fault_2013.cfg", "--from", "-20", "--to", "100"])
        .args(["--channels", "IA,IB,IC,TRIP_A,CB_CLOSED", "-o"])
        .arg(&out)
        .assert()
        .success()
        .stdout(predicate::str::contains("(2013 BINARY32)"))
        .stdout(predicate::str::contains(
            "kept samples 961..=1201 of 4001 (-20.0 ms .. 100.0 ms), 3 of 8 analog and 2 of 10 binary channels",
        ))
        .stdout(predicate::str::contains(
            "read back: 241 samples, 3 analog, 2 binary channels",
        ));

    // Same values at the same times relative to the trigger as the source.
    let export = |file: &std::path::Path, channels: &str| {
        let out = cmd()
            .arg("export")
            .arg(file)
            .args(["--channels", channels, "--from", "-5", "--to", "5"])
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        // Without the sample number, which starts at 1 again in the cut file.
        text.lines()
            .map(|l| l.split_once(',').unwrap().1.to_owned())
            .collect::<Vec<_>>()
    };
    let cut = export(&out, "IA,IB,IC,TRIP_A,CB_CLOSED");
    assert_eq!(cut.len(), 22);
    assert_eq!(
        cut,
        export(
            std::path::Path::new("tests/data/fault_2013.cfg"),
            "IA,IB,IC,TRIP_A,CB_CLOSED"
        )
    );
}

#[test]
fn cut_reports_trigger_and_bad_windows() {
    let dir = tempfile::tempdir().unwrap();
    cmd()
        .args(["cut", "tests/data/fault_1999.cfg", "--from", "50", "-o"])
        .arg(dir.path().join("late.cff"))
        .assert()
        .success()
        .stdout(predicate::str::contains("(2013 BINARY)"))
        .stdout(predicate::str::contains("note: the trigger is outside the window"));
    cmd()
        .args(["cut", "tests/data/fault_1999.cfg", "--from", "500", "-o"])
        .arg(dir.path().join("x.cfg"))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("the recording runs from -60.0 ms to 139.5 ms"));
    // Between two samples (2 kHz): nothing to keep.
    cmd()
        .args(["cut", "tests/data/fault_1999.cfg", "--from", "0.1", "--to", "0.2", "-o"])
        .arg(dir.path().join("x.cfg"))
        .assert()
        .code(1)
        .stderr(predicate::str::contains("no samples in the time window"));
    assert!(!dir.path().join("x.cfg").exists());
}

#[test]
fn stats_text_and_json() {
    cmd()
        .args(["stats", "tests/data/fault_2013.cfg", "--channels", "IB,CB_CLOSED"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Window  -0.500 s .. 1.500 s (4001 samples)"))
        .stdout(predicate::str::is_match(r"A2 IB +A +-4\.602k .* 7\.244k +0\.011 s").unwrap())
        .stdout(predicate::str::is_match(r"D7 CB_CLOSED +1 +1 +2 +0\.100 s +1\.200 s").unwrap());

    // `stat` is an alias; 99999 marks a missing value in the 1991 data file.
    let out = cmd()
        .args(["stat", "tests/data/old_1991.cfg", "--channels", "IA,TRIP", "--json"])
        .args(["--from", "0", "--to", "30"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["samples"], 31);
    let ia = &v["analog"][0];
    assert_eq!(ia["id"], "IA");
    assert_eq!(ia["samples"].as_u64().unwrap() + ia["missing"].as_u64().unwrap(), 31);
    assert_eq!(ia["missing"], 1);
    assert_eq!(v["binary"][0]["id"], "TRIP");
    assert_eq!(v["binary"][0]["first_change"], 0.02);
}

#[test]
fn events_timeline() {
    cmd()
        .args(["events", "tests/data/fault_2013.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\n0\.000 s +2026-10-20 14:00:00\.500000  trigger\n").unwrap())
        .stdout(
            predicate::str::is_match(r"\n\+0\.010 s +\+0\.010 s +2026-10-20 14:00:00\.510000  D2 START_B +0 → 1\n")
                .unwrap(),
        )
        .stdout(predicate::str::is_match(r"\n\+0\.060 s +\+0\.050 s .* D5 TRIP_B +0 → 1\n").unwrap())
        .stdout(predicate::str::contains("8 changes in 10 binary channels"));

    let out = cmd()
        .args([
            "events",
            "tests/data/fault_1999.cfg",
            "--channels",
            "TRIP,d3",
            "--from",
            "0",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let ev = v["events"].as_array().unwrap();
    let short: Vec<_> = ev
        .iter()
        .map(|e| {
            (
                e["id"].as_str().unwrap(),
                e["time"].as_f64().unwrap(),
                e["to"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        short,
        [("TRIP", 0.02, true), ("CB_OPEN", 0.06, true), ("TRIP", 0.07, false)]
    );
    assert_eq!(ev[0]["absolute"], "2024-03-15 08:30:00.080000");

    cmd()
        .args(["events", "tests/data/fault_1999.cfg", "--to", "-30"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No changes in 4 binary channels."));
    cmd()
        .args(["events", "tests/data/fault_1999.cfg", "--channels", "IA"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("IA is an analog channel"));
}

/// Asks for completions the way the bash script does: the words of the
/// command line and the index of the word under the cursor.
fn complete(words: &[&str]) -> Vec<String> {
    // Word 0 is the program, so the last word has index `words.len()`.
    let out = cmd()
        .env("COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", words.len().to_string())
        .arg("--")
        .arg("sprcmtrd")
        .args(words)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout)
        .unwrap()
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn dynamic_completion() {
    let sep = std::path::MAIN_SEPARATOR;
    // Recordings only (no .dat, .hdr), in the typed directory and below.
    for command in ["info", "view", "stats", "events", "export", "cut", "convert"] {
        let got = complete(&[command, "tests/data/fa"]);
        assert_eq!(
            got,
            [
                "tests/data/fault_1999.cfg",
                "tests/data/fault_2013.cfg",
                "tests/data/fault_2013_uppercase.cfg"
            ],
            "{command}"
        );
    }
    let got = complete(&["view", "tests/d"]);
    assert_eq!(got[0], format!("tests/data{sep}"));
    assert!(got.contains(&format!("tests/data{sep}combined_2013.cff")), "{got:?}");
    assert!(
        !got.iter().any(|c| c.ends_with(".dat") || c.ends_with(".hdr")),
        "{got:?}"
    );

    // Upper case extensions are recordings too.
    assert_eq!(
        complete(&["view", "tests/data/test_"]),
        ["tests/data/test_ascii.cff", "tests/data/test_ascii_uppercase.CFF"]
    );

    // Subcommands and option values come from the clap definitions.
    assert!(complete(&["ev"]).contains(&"events".to_owned()));
    assert_eq!(complete(&["convert", "x.cfg", "--rev", ""]), ["1991", "1999", "2013"]);

    // Without words: the registration script for the shell.
    cmd()
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(predicate::str::contains("_clap_complete_sprcmtrd"));
}

#[test]
fn check_files_and_directories() {
    // The file as found on disk, with the platform's separator before its name.
    let found = |name: &str| std::path::Path::new("tests/data").join(name).display().to_string();
    cmd()
        .args(["check", "tests/data/fault_2013.cfg"])
        .assert()
        .success()
        .stdout(format!(
            "status  file                       channel  finding\n✓ OK    {}\n",
            found("fault_2013.cfg")
        ));

    // A warning passes, unless --strict.
    cmd()
        .args(["check", "tests/data/old_1991.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "! WARNING  {}  A1 IA    1 missing value (first at sample 51)\n",
            found("old_1991.cfg")
        )));
    cmd()
        .args(["check", "tests/data/old_1991.cfg", "--strict"])
        .assert()
        .code(4)
        .stderr(predicate::str::contains(
            "check failed: 1 of 1 with warnings (--strict)",
        ));

    // A directory with a broken recording fails.
    cmd()
        .args(["check", "tests/data"])
        .assert()
        .code(4)
        .stdout(
            predicate::str::is_match(r"\n✗ ERROR +broken\.cfg +cfg line 2: channel count 5 does not match 2A \+ 1D\n")
                .unwrap(),
        )
        .stdout(predicate::str::is_match(r"\n✓ OK +fault_1999\.cfg\n").unwrap())
        // Piped output has no color codes.
        .stdout(predicate::str::contains("\x1b").not())
        .stdout(predicate::str::is_match(r"\d+ recordings: \d+ ok, 1 with warnings, 1 with errors").unwrap());

    // Data problems: a cut-short data file, and none at all.
    let dir = tempfile::tempdir().unwrap();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
    std::fs::copy(format!("{data}/fault_2013.cfg"), dir.path().join("short.cfg")).unwrap();
    let dat = std::fs::read(format!("{data}/fault_2013.dat")).unwrap();
    std::fs::write(dir.path().join("short.dat"), &dat[..1000]).unwrap();
    std::fs::copy(format!("{data}/fault_1999.cfg"), dir.path().join("nodata.cfg")).unwrap();
    let out = cmd().arg("check").arg(dir.path()).arg("--json").output().unwrap();
    assert_eq!(out.status.code(), Some(4));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let status: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["file"].as_str().unwrap(), r["status"].as_str().unwrap()))
        .collect();
    assert_eq!(status, [("nodata.cfg", "error"), ("short.cfg", "error")]);
    assert!(
        v[1]["issues"][0]["message"]
            .as_str()
            .unwrap()
            .contains("not a multiple of the record size")
    );

    // A missing file is a file error (3), reported once.
    cmd()
        .args(["check", "tests/data/nope.cfg"])
        .assert()
        .code(3)
        .stderr("error: tests/data/nope.cfg: no such file\n");
}

#[test]
fn list_content_filters() {
    // File names listed for `args`, without the header.
    let names = |args: &[&str]| -> Vec<String> {
        let out = cmd()
            .args(["list", "tests/data", "--sort", "name"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .skip(1)
            .map(|l| l.split_whitespace().next().unwrap().to_owned())
            .collect()
    };
    let station_b = names(&["--station", "substation b"]);
    assert!(station_b.contains(&"fault_2013.cfg".to_owned()), "{station_b:?}");
    assert!(
        !station_b
            .iter()
            .any(|n| n.starts_with("fault_1999") || n.starts_with("broken"))
    );

    // A date alone covers the whole day.
    let day = names(&["--since", "2026-10-20", "--until", "2026-10-20"]);
    assert!(day.contains(&"reclose_1999_ascii.cfg".to_owned()) && day.contains(&"fault_2013.cfg".to_owned()));
    assert!(!day.contains(&"old_1991.cfg".to_owned()));
    assert_eq!(names(&["--since", "2026-10-20 15:00"]), ["reclose_1999_ascii.cfg"]);
    assert_eq!(names(&["--until", "2000-01-01"]), ["old_1991.cfg"]);

    assert_eq!(names(&["--min-duration", "3s"]), ["reclose_1999_ascii.cfg"]);
    assert_eq!(names(&["--max-duration", "150ms"]), ["old_1991.cfg"]);

    cmd()
        .args(["list", "tests/data", "--station", "nowhere"])
        .assert()
        .success()
        .stderr(predicate::str::contains("no COMTRADE recordings matching the filters"));
    cmd()
        .args(["list", "tests/data", "--since", "yesterday"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("expected a date like 2024-03-15"));
    cmd()
        .args(["list", "tests/data", "--station", "("])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("invalid --station regular expression"));
}

#[test]
fn phasors_before_and_during_the_fault() {
    // Before the fault: balanced currents (450 A peak) and voltages (110 kV / √3).
    cmd()
        .args(["phasors", "tests/data/fault_2013.cfg", "--at", "-100"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(1 cycle, 40 samples, 50 Hz)"))
        .stdout(predicate::str::is_match(r"A2 IB +A +318\.2 +-120\.0°").unwrap())
        .stdout(predicate::str::is_match(r"A4 IN +A +0\.000 +-\n").unwrap())
        .stdout(predicate::str::is_match(r"VA VB VC +LINE 4 +kV +0 +63\.50 ∠ 0\.0° +0 +0\.0 %").unwrap());

    // During the phase B to ground fault: zero and negative sequence current are equal.
    let out = cmd()
        .args([
            "phasor",
            "tests/data/fault_2013.cfg",
            "--at",
            "40",
            "--channels",
            "IA,IB,IC",
        ])
        .args(["--reference", "VA", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["reference"], "A5 VA");
    assert_eq!(v["samples"], 40);
    let ib = v["phasors"][1]["magnitude"].as_f64().unwrap();
    assert!(ib > 3000.0, "{ib}");
    let s = &v["sequences"][0];
    assert_eq!(s["channels"], serde_json::json!(["IA", "IB", "IC"]));
    let (zero, negative) = (
        s["zero"]["magnitude"].as_f64().unwrap(),
        s["negative"]["magnitude"].as_f64().unwrap(),
    );
    assert!((zero - negative).abs() < 1.0, "{zero} {negative}");

    // A missing value is reported for its channel, not as an error.
    cmd()
        .args(["phasors", "tests/data/old_1991.cfg", "--at", "25", "--reference", "VA"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"A1 IA +A +- +missing value at sample 51").unwrap());
    cmd()
        .args(["phasors", "tests/data/fault_2013.cfg", "--at", "-499"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "starts before the recording; use --at -480.5 or later",
        ));
    cmd()
        .args(["phasors", "tests/data/fault_2013.cfg", "--channels", "TRIP_A"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("TRIP_A is a binary channel"));
}

#[test]
fn trend_sequence_names_differ_from_the_phases() {
    // Relays often name the phases iL1, iL2, iL3: the positive and negative
    // sequence used to be iL1 and iL2 too.
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = String::from("S,D,1999\n3,3A,0D\n");
    for (i, p) in ["1", "2", "3"].iter().enumerate() {
        let phase = ["A", "B", "C"][i];
        cfg += &format!("{},iL{p},{phase},LINE,A,0.01,0,0,-1e9,1e9,1,1,P\n", i + 1);
    }
    cfg += "50\n1\n1000,100\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n";
    let mut dat = String::new();
    for k in 0..100 {
        let t = k as f64 / 1000.0;
        dat += &format!("{},{}", k + 1, k * 1000);
        for p in 0..3 {
            let v = 100.0 * (std::f64::consts::TAU * (50.0 * t - p as f64 / 3.0)).cos();
            dat += &format!(",{}", (v * 100.0).round());
        }
        dat += "\n";
    }
    let path = dir.path().join("il.cfg");
    std::fs::write(&path, cfg).unwrap();
    std::fs::write(dir.path().join("il.dat"), dat).unwrap();

    cmd().arg("trend").arg(&path).assert().success().stdout(
        predicate::str::is_match(r"iL1 \[A\] +iL2 \[A\] +iL3 \[A\] +iL\+ \[A\] +iL- \[A\] +iL0 \[A\] +iL-/\+\n")
            .unwrap(),
    );
    let out = cmd()
        .arg("trend")
        .arg(&path)
        .args(["--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let header: Vec<&str> = text.lines().next().unwrap().split(',').collect();
    assert_eq!(
        header,
        [
            "time_ms",
            "frequency_hz",
            "frequency_source",
            "iL1_A",
            "iL2_A",
            "iL3_A",
            "iL_pos_A",
            "iL_neg_A",
            "iL_zero_A",
            "iL_unbalance_pct"
        ]
    );
}

/// A 4 kHz recording at `f` Hz (line frequency 50 Hz), 400 ms from the
/// trigger: currents IA, IB, IC (100 A peak) first, then voltages VA, VB, VC
/// (60 kV peak, 0 before `voltage_on` s).
fn write_off_nominal(dir: &std::path::Path, f: f64, voltage_on: f64) -> std::path::PathBuf {
    write_off_nominal_samples(dir, f, voltage_on, 1600)
}

/// [`write_off_nominal`] with `samples` samples (4 kHz).
fn write_off_nominal_samples(dir: &std::path::Path, f: f64, voltage_on: f64, samples: usize) -> std::path::PathBuf {
    let mut cfg = String::from("S,D,1999\n6,6A,0D\n");
    for (i, (id, unit)) in ["IA", "IB", "IC", "VA", "VB", "VC"]
        .iter()
        .zip(["A", "A", "A", "kV", "kV", "kV"])
        .enumerate()
    {
        let phase = &id[1..];
        cfg += &format!("{},{id},{phase},LINE,{unit},0.001,0,0,-1e9,1e9,1,1,P\n", i + 1);
    }
    cfg += &format!("50\n1\n4000,{samples}\n01/01/2020,00:00:00.000000\n01/01/2020,00:00:00.000000\nASCII\n1\n");
    let mut dat = String::new();
    for k in 0..samples {
        let t = k as f64 / 4000.0;
        dat += &format!("{},{}", k + 1, k * 250);
        for i in 0..6 {
            let peak = match i {
                0..3 => 80.0,
                _ if t >= voltage_on => 60.0,
                _ => 0.0,
            };
            let v = peak * (std::f64::consts::TAU * (f * t - (i % 3) as f64 / 3.0)).cos();
            dat += &format!(",{}", (v * 1000.0).round());
        }
        dat += "\n";
    }
    let path = dir.join("off.cfg");
    std::fs::write(&path, cfg).unwrap();
    std::fs::write(dir.join("off.dat"), dat).unwrap();
    path
}

#[test]
fn trend_frequency_from_the_voltages() {
    let dir = tempfile::tempdir().unwrap();
    // 55 Hz with 50 Hz windows: the positive sequence of the voltages has
    // no ripple, even though the currents come first.
    let path = write_off_nominal(dir.path(), 55.0, 0.0);
    let out = cmd().arg("trend").arg(&path).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("Reference  A1 IA (angles)\nFrequency  V+ (VA VB VC)\n"),
        "{text}"
    );
    assert!(!text.contains("f from"), "{text}");
    let rows: Vec<&str> = text.lines().skip_while(|l| !l.starts_with("time")).skip(1).collect();
    // The first window has no window before it.
    assert_eq!(rows.len(), 20, "{text}");
    assert!(rows[0].starts_with("19.8 ms   -"), "{text}");
    assert!(
        rows[1..].iter().all(|r| r.split_whitespace().nth(2) == Some("55.000")),
        "{text}"
    );

    // One channel: tracking keeps it near 55 Hz too.
    let out = cmd()
        .arg("trend")
        .arg(&path)
        .args(["--frequency-from", "IA", "--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    for line in text.lines().skip(2) {
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells[2], "IA", "{line}");
        assert!((cells[1].parse::<f64>().unwrap() - 55.0).abs() < 0.02, "{line}");
    }

    // Voltages from 200 ms: the currents until then, shown in a column.
    let path = write_off_nominal(dir.path(), 50.0, 0.2);
    cmd()
        .arg("trend")
        .arg(&path)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Frequency  V+ (VA VB VC), else I+ (IA IB IC)\n",
        ))
        .stdout(predicate::str::is_match(r"\n39\.8 ms +50\.000 +I\+ ").unwrap())
        .stdout(predicate::str::is_match(r"\n299\.8 ms +50\.000 +V\+ ").unwrap());
}

#[test]
fn trend_through_the_fault() {
    cmd()
        .args(["trend", "tests/data/fault_2013.cfg", "--from", "-40", "--to", "140"])
        .args(["--channels", "IA,IB,IC,VA,VB,VC"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "1 cycle (40 samples) at 50 Hz, every 1 cycle (10 rows)",
        ))
        // Balanced before the fault, residue shown as 0.
        .stdout(
            predicate::str::is_match(
                r"\n-20\.0 ms +50\.000 +318\.2 +318\.2 +318\.2 +63\.50 +63\.50 +63\.50 +318\.2 +0\.000 +0\.000 +0\.0 %",
            )
            .unwrap(),
        )
        // Phase B to ground: equal negative and zero sequence current.
        .stdout(predicate::str::is_match(r"\n40\.0 ms +50\.000 +318\.2 +3\.458k .* 1\.047k +1\.047k +76\.7 %").unwrap())
        // Breaker open: no frequency.
        .stdout(predicate::str::is_match(r"\n120\.0 ms +- +0\.000").unwrap());

    let out = cmd()
        .args([
            "trend",
            "tests/data/fault_2013.cfg",
            "--from",
            "-20",
            "--to",
            "20",
            "--channels",
            "IB",
        ])
        .args(["--step", "5ms", "--angles", "--rms", "--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "time_ms,frequency_hz,frequency_source,IB_A,IB_deg,IB_rms_A");
    assert_eq!(lines.len(), 10, "{text}");
    // The frequency comes from the voltages, although only IB is shown.
    assert!(lines[1].starts_with("-20,50,V+,318.19"), "{text}");

    let out = cmd()
        .args(["trend", "tests/data/fault_2013.cfg", "--to", "0", "--format", "json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["samples"], 40);
    assert_eq!(v["groups"][0]["label"], "I");
    assert_eq!(v["groups"][1]["channels"], serde_json::json!(["VA", "VB", "VC"]));
    assert_eq!(v["steps"].as_array().unwrap().len(), 25);

    cmd()
        .args(["trend", "tests/data/fault_2013.cfg", "--channels", "TRIP_A"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("TRIP_A is a binary channel"));
    cmd()
        .args([
            "trend",
            "tests/data/fault_2013.cfg",
            "--channels",
            "IA",
            "--reference",
            "VA",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("must be one of the shown channels"));
    cmd()
        .args(["trend", "tests/data/fault_2013.cfg", "--step", "0"])
        .assert()
        .code(2);
}

#[test]
fn harmonics_of_the_fault_current() {
    // During the fault, IB carries a decaying DC offset; the healthy phases
    // are pure sines. 2 kHz at 50 Hz shows orders up to 19.
    cmd()
        .args([
            "harmonics",
            "tests/data/fault_2013.cfg",
            "--at",
            "40",
            "--channels",
            "IA,IB",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Orders  up to 19 (higher orders are above half the sample rate, 1 kHz)",
        ))
        .stdout(predicate::str::is_match(r"\nfundamental +318\.2 +3\.458k\n").unwrap())
        .stdout(predicate::str::is_match(r"\nDC +0\.0 % +29\.1 %\n").unwrap())
        .stdout(predicate::str::is_match(r"\nTHD 2–19 +0\.0 % +3\.7 %\n").unwrap());

    // Angles only where there is a harmonic.
    cmd()
        .args([
            "harmonics",
            "tests/data/fault_2013.cfg",
            "--at",
            "40",
            "--channels",
            "IB,VB",
        ])
        .args(["--max-order", "3", "--angles"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\n2 +2\.3 % +-41\.3° +0\.0 % +-\n").unwrap());

    let out = cmd()
        .args([
            "harmonics",
            "tests/data/fault_2013.cfg",
            "--at",
            "40",
            "--channels",
            "IB",
            "--max-order",
            "3",
        ])
        .arg("--json")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["max_order"], 3);
    let ib = &v["channels"][0];
    assert_eq!(ib["harmonics"].as_array().unwrap().len(), 2);
    assert_eq!(ib["harmonics"][0]["order"], 2);

    // A missing value is reported for its channel.
    cmd()
        .args([
            "harmonics",
            "tests/data/old_1991.cfg",
            "--at",
            "25",
            "--channels",
            "IA,IB",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("A1 IA: missing value at sample 51"));
    cmd()
        .args(["harmonics", "tests/data/fault_2013.cfg", "--channels", "TRIP_A"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("TRIP_A is a binary channel"));
    cmd()
        .args(["harmonics", "tests/data/fault_2013.cfg", "--max-order", "1"])
        .assert()
        .code(2);
}

#[test]
fn harmonics_fit_the_window_off_nominal() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_off_nominal(dir.path(), 55.0, 0.0);
    // The window follows the frequency measured on the strongest voltage:
    // no false harmonics.
    cmd()
        .arg("harmonics")
        .arg(&path)
        .args(["--at", "300", "--channels", "IA,VA", "--max-order", "3"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "(1 cycle, 72.7 samples, 55.000 Hz measured from VA)",
        ))
        .stdout(predicate::str::is_match(r"\n2 +0\.0 % +0\.0 %\n").unwrap());
    // --frequency keeps the window fixed: the fundamental leaks.
    cmd()
        .arg("harmonics")
        .arg(&path)
        .args([
            "--at",
            "300",
            "--channels",
            "IA",
            "--max-order",
            "3",
            "--frequency",
            "50",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("(1 cycle, 80 samples, 50 Hz)"))
        .stdout(predicate::str::is_match(r"\n2 +8\.2 %\n").unwrap());

    let json = |extra: &[&str]| -> serde_json::Value {
        let out = cmd()
            .arg("harmonics")
            .arg(&path)
            .args(["--at", "300", "--channels", "IA", "--max-order", "3", "--json"])
            .args(extra)
            .output()
            .unwrap();
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let v = json(&[]);
    assert_eq!(v["frequency_source"], "VA");
    assert!((v["frequency"].as_f64().unwrap() - 55.0).abs() < 0.001, "{v}");
    assert!((v["samples"].as_f64().unwrap() - 72.73).abs() < 0.01, "{v}");
    let v = json(&["--frequency", "50"]);
    assert_eq!(v["frequency_source"], serde_json::Value::Null);
    assert_eq!(v["samples"], 80);
}

#[test]
fn impedance_of_the_fault_loops() {
    // Load before the fault: every loop sees 63.5 kV / 318.2 A.
    cmd()
        .args(["impedance", "tests/data/fault_2013.cfg", "--at", "-100"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Channels      VA VB VC [kV] · IA IB IC [A]"))
        .stdout(predicate::str::contains("none (k0 = 0; give the line's k0 with --k0)"))
        .stdout(predicate::str::is_match(r"\nA-N +63\.50 +318\.2 +199\.6 +0\.000 +199\.6 +0\.0°\n").unwrap());

    // Phase B to ground: the B-N loop drops to about 5 Ω.
    cmd()
        .args(["impedance", "tests/data/fault_2013.cfg", "--at", "40"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\nB-N +17\.68 +3\.458k +5\.108 +-204\.5m +5\.112 +-2\.3°\n").unwrap());

    // Residual compensation and explicit channels give the same loop.
    let out = cmd()
        .args([
            "impedance",
            "tests/data/fault_2013.cfg",
            "--at",
            "40",
            "--loops",
            "BN",
            "--k0",
            "0.5",
        ])
        .args(["--voltage", "VA,VB,VC", "--current", "IA,IB,IC", "--format", "json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["k0_magnitude"], 0.5);
    assert_eq!(v["loops"][0]["loop"], "B-N");
    let z = v["loops"][0]["magnitude"].as_f64().unwrap();
    assert!(z < 5.112, "compensation lowers the B-N impedance: {z}");

    // Trend: from the load into the fault, nothing once the breaker is open.
    cmd()
        .args([
            "impedance",
            "tests/data/fault_2013.cfg",
            "--trend",
            "--from",
            "-20",
            "--to",
            "140",
        ])
        .args(["--loops", "BN"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\n-20\.0 ms +199\.6 +0\.000\n").unwrap())
        .stdout(predicate::str::is_match(r"\n40\.0 ms +5\.108 +-204\.5m\n").unwrap())
        .stdout(predicate::str::is_match(r"\n120\.0 ms +- +-\n").unwrap());

    cmd()
        .args(["impedance", "tests/data/fault_2013.cfg", "--voltage", "VA,VB,VC"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("give both --voltage and --current"));
    cmd()
        .args(["impedance", "tests/data/fault_2013.cfg", "--loops", "XY"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown loop 'XY'"));
    cmd()
        .args(["impedance", "tests/data/fault_1999.cfg"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "no voltage and current A/B/C channel groups found",
        ));
}

#[test]
fn fault_summary_of_the_samples() {
    // Phase A to ground, currents only (the recording has no VB, VC).
    cmd()
        .args(["fault", "tests/data/fault_1999.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Currents   IA IB IC [A]\n"))
        .stdout(predicate::str::contains("Voltages").not())
        .stdout(predicate::str::contains(
            "Inception  +0.5 ms (2024-03-15 08:30:00.060500), sample 122",
        ))
        .stdout(predicate::str::contains("Fault      A-N\n"))
        .stdout(predicate::str::contains(
            "Duration   59.5 ms, current interrupted at +60.0 ms",
        ))
        .stdout(predicate::str::is_match(r"\nA +faulted +282\.8 +2\.828k +2\.546k +4\.000k +\+5\.0 ms\n").unwrap())
        .stdout(predicate::str::is_match(r"\ntrip +\+19\.5 ms +\+20\.0 ms +D2 TRIP\n").unwrap())
        .stdout(predicate::str::is_match(r"\nbreaker open +\+59\.5 ms +\+60\.0 ms +D3 CB_OPEN\n").unwrap());

    // Phase B to ground with voltages; the breaker position CB_CLOSED opens on 1 → 0.
    cmd()
        .args(["fault", "tests/data/fault_2013.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fault      B-N\n"))
        .stdout(predicate::str::is_match(r"\nB +faulted +318\.2 .* +63\.50k +17\.68k +72\.2 %\n").unwrap())
        .stdout(predicate::str::is_match(r"\nstart +\+0\.010 s +\+0\.010 s +D2 START_B\n").unwrap())
        .stdout(predicate::str::is_match(r"\nbreaker open +\+0\.100 s +\+0\.100 s +D7 CB_CLOSED\n").unwrap());

    // Phase to phase: no residual current. --from finds the reclose onto the fault.
    cmd()
        .args(["fault", "tests/data/reclose_1999_ascii.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fault      A-B\n"))
        .stdout(predicate::str::contains("energized").not());
    cmd()
        .args(["fault", "tests/data/reclose_1999_ascii.cfg", "--from", "500"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Inception  +1.000 s"))
        .stdout(predicate::str::contains("Fault      A-B\n"))
        .stdout(predicate::str::contains("the line was energized"));

    // A missing value in the fault window, and the end of the recording soon after.
    cmd()
        .args(["fault", "tests/data/old_1991.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Fault      A-N\n"))
        .stdout(predicate::str::contains("current interrupted at +60.00 ms"));

    // Nothing after the reclose of fault_2013 but load; nothing at all in a
    // window of steady load.
    cmd()
        .args(["fault", "tests/data/fault_2013.cfg", "--to", "-100"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No fault found."));
}

#[test]
fn fault_json_and_options() {
    let out = cmd()
        .args(["fault", "tests/data/fault_2013.cfg", "--json"])
        .args([
            "--current",
            "IA,IB,IC",
            "--voltage",
            "VA,VB,VC",
            "--trip",
            "TRIP_B",
            "--start",
            "d2",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["found"], true);
    assert_eq!(v["fault_type"], "B-N");
    assert_eq!(v["energized"], false);
    assert_eq!(v["inception"]["sample"], 1001);
    assert_eq!(v["duration_s"], 0.1);
    assert_eq!(v["voltage"][1], "VB");
    assert_eq!(v["phases"][1]["faulted"], true);
    assert_eq!(v["phases"][0]["faulted"], false);
    assert!(v["phases"][1]["voltage_fault"].as_f64().unwrap() > 17e3);
    let roles: Vec<&str> = v["operate"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["start", "trip", "breaker open"]);
    assert_eq!(v["operate"][1]["since_inception_s"], 0.06);

    // Not found: the fault fields are left out.
    let out = cmd()
        .args(["fault", "tests/data/fault_1999.cfg", "--json", "--to", "-30"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["found"], false);
    assert!(v.get("fault_type").is_none());

    // A role that isn't found names its option.
    cmd()
        .args(["fault", "tests/data/fault_1999.cfg", "--trip", "SPARE"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No trip after the inception."));

    // Wrong channels.
    cmd()
        .args(["fault", "tests/data/fault_2013.cfg", "--current", "VA,VB,VC"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unit 'kV' is not a current"));
    cmd()
        .args(["fault", "tests/data/fault_2013.cfg", "--trip", "IA"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--trip needs a binary channel"));
    cmd()
        .args(["fault", "tests/data/fault_2013.cfg", "--current", "IA,IB"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--current needs three analog channels"));
}

#[test]
fn locate_the_fault() {
    let line = ["--z1", "0.03+j0.4", "--length", "40"];
    // Phase to phase: the A-B loop sees about 11.7 Ω reactance, 29 km of line.
    cmd()
        .args(["locate", "tests/data/reclose_1999_ascii.cfg"])
        .args(line)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Line      z1 0.0300+j0.4000 Ω/km, 40 km, primary",
        ))
        .stdout(predicate::str::contains("Fault     A-B at 0.000 s"))
        .stdout(predicate::str::contains(
            "Window    20.00 ms .. 39.00 ms (1 cycle, 20 samples, 50 Hz)",
        ))
        .stdout(predicate::str::is_match(r"\nreactance +29\.19 km +73\.0 %\n").unwrap())
        .stdout(predicate::str::is_match(r"\nTakagi +28\.81 km +72\.0 %\n").unwrap());

    // A ground fault needs z0; the synthetic B-N loop is almost purely resistive.
    cmd()
        .args(["locate", "tests/data/fault_2013.cfg"])
        .args(line)
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "the B-N loop needs the zero sequence impedance",
        ));
    cmd()
        .args(["locate", "tests/data/fault_2013.cfg", "--z0", "0.1+j1.2"])
        .args(line)
        .assert()
        .success()
        .stdout(predicate::str::contains("k0 0.667 ∠ -0.7°"))
        .stdout(predicate::str::is_match(r"\nreactance +0\.25 km +0\.6 %\n").unwrap());

    // A short line: the fault lies beyond its end.
    cmd()
        .args([
            "locate",
            "tests/data/reclose_1999_ascii.cfg",
            "--z1",
            "0.4@85",
            "--length",
            "10",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("beyond the line end (or wrong line data)"));

    // No fault in the search range.
    cmd()
        .args(["locate", "tests/data/reclose_1999_ascii.cfg", "--to", "-100"])
        .args(line)
        .assert()
        .success()
        .stdout(predicate::str::contains("No fault found."));
}

#[test]
fn locate_json_and_errors() {
    let line = ["--z1", "0.03+j0.4", "--length", "40"];
    let out = cmd()
        .args(["locate", "tests/data/reclose_1999_ascii.cfg", "--json"])
        .args(line)
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["found"], true);
    assert_eq!(v["fault_type"], "A-B");
    assert_eq!(v["loop"]["name"], "A-B");
    assert_eq!(v["line"]["length_km"], 40.0);
    assert_eq!(v["window"]["samples"], 20);
    assert_eq!(v["results"][0]["method"], "reactance");
    let km = v["results"][1]["distance_km"].as_f64().unwrap();
    assert!((km - 28.81).abs() < 0.01, "{km}");
    assert!(v["results"][1]["note"].is_null());

    // Choosing the loop and the window.
    cmd()
        .args([
            "locate",
            "tests/data/reclose_1999_ascii.cfg",
            "--loop",
            "BC",
            "--at",
            "60",
        ])
        .args(line)
        .assert()
        .success()
        .stdout(predicate::str::contains("Loop      B-C:"));

    // Without three voltages there is nothing to locate with.
    cmd()
        .args(["locate", "tests/data/fault_1999.cfg"])
        .args(line)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--voltage and --current"));
    cmd()
        .args(["locate", "tests/data/reclose_1999_ascii.cfg", "--secondary"])
        .args(line)
        .assert()
        .code(2)
        .stderr(predicate::str::contains("the line data is primary"));
    cmd()
        .args(["locate", "tests/data/reclose_1999_ascii.cfg", "--loop", "XY"])
        .args(line)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("unknown loop 'XY'"));
    for bad in [["--z1", "0.03-j0.4"], ["--z1", "abc"], ["--length", "0"]] {
        cmd()
            .args(["locate", "tests/data/reclose_1999_ascii.cfg"])
            .args(line)
            .args(bad)
            .assert()
            .code(2);
    }
}

#[test]
fn power_of_the_load_and_the_fault() {
    // Load before the fault: 63.5 kV and 318.2 A in phase, 60.6 MW forward.
    cmd()
        .args(["power", "tests/data/fault_2013.cfg", "--at", "-40"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Channels    VA VB VC [kV] · IA IB IC [A]"))
        .stdout(predicate::str::is_match(r"\nA +63\.50 +318\.2 +20\.21M +0\.000 +20\.21M +1\.000\n").unwrap())
        .stdout(predicate::str::is_match(r"\ntotal +60\.61M +0\.000 +60\.61M +1\.000\n").unwrap())
        .stdout(predicate::str::contains(
            "Flow: forward, 60.61M W as the currents are measured",
        ));

    // Phase B to ground: B carries the fault current, slightly capacitive.
    cmd()
        .args(["power", "tests/data/fault_2013.cfg", "--at", "40"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\nB +17\.68 +3\.458k +61\.09M +-2\.445M +61\.13M +0\.999 lead\n").unwrap());

    // JSON: the total is the sum of the phases.
    let out = cmd()
        .args(["power", "tests/data/fault_2013.cfg", "--at", "-40", "--format", "json"])
        .args(["--voltage", "VA,VB,VC", "--current", "IA,IB,IC"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["flow"], "forward");
    assert_eq!(v["phases"][1]["phase"], "B");
    let sum: f64 = (0..3).map(|k| v["phases"][k]["p"].as_f64().unwrap()).sum();
    let total = v["total"]["p"].as_f64().unwrap();
    assert!((sum - total).abs() < 1e-3 * total, "{sum} {total}");
    assert!((total - 60.615e6).abs() < 0.01e6, "{total}");
    assert_eq!(v["total"]["pf"], 1.0);

    // Trend: per phase columns in CSV; nothing flows once the breaker is open.
    cmd()
        .args([
            "power",
            "tests/data/fault_2013.cfg",
            "--trend",
            "--from",
            "-20",
            "--to",
            "140",
        ])
        .args(["--step", "2", "--format", "csv"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "time_ms,A_p_w,A_q_var,B_p_w,B_q_var,C_p_w,C_q_var,p_w,q_var,s_va,pf\n",
        ))
        .stdout(predicate::str::contains("\n140,0,0,0,0,0,0,0,0,0,\n"));
    cmd()
        .args([
            "power",
            "tests/data/fault_2013.cfg",
            "--trend",
            "--phases",
            "--from",
            "-20",
            "--to",
            "0",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("A P [W]"))
        .stdout(
            predicate::str::is_match(r"\n-20\.00 ms +20\.21M +0\.000 .* 60\.61M +0\.000 +60\.61M +1\.000\n").unwrap(),
        );

    cmd()
        .args(["power", "tests/data/fault_2013.cfg", "--current", "IA,IB,IC"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("give both --voltage and --current"));
    cmd()
        .args(["power", "tests/data/fault_1999.cfg"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "no voltage and current A/B/C channel groups found",
        ));
}

#[test]
fn frequency_through_the_fault() {
    // The first voltage channel; the phase jump at the fault shows as an
    // excursion, after the breaker opens there is nothing to measure.
    cmd()
        .args([
            "frequency",
            "tests/data/reclose_1999_ascii.cfg",
            "--method",
            "crossings",
            "--from",
            "-60",
            "--to",
            "120",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Channel    A4 VA [kV]"))
        .stdout(predicate::str::contains(
            "zero crossings over 1 cycle (20 samples), every 1 cycle (10 rows)",
        ))
        .stdout(predicate::str::contains("max 52.253 Hz at 20.0 ms"))
        .stdout(predicate::str::is_match(r"\n-20\.0 ms +50\.000 +0\.000 +0\.000\n").unwrap())
        .stdout(predicate::str::is_match(r"\n20\.0 ms +52\.253 +\+2\.253 +\+62\.022\n").unwrap())
        .stdout(predicate::str::is_match(r"\n120\.0 ms +- +- +-\n").unwrap());

    let out = cmd()
        .args([
            "freq",
            "tests/data/fault_2013.cfg",
            "--method",
            "phasor",
            "--channel",
            "VB",
        ])
        .args(["--from", "-40", "--to", "-10", "--step", "10ms", "--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "time_ms,frequency_hz,deviation_hz,rocof_hz_per_s");
    assert_eq!(
        lines[1..],
        ["-40,50,0,0", "-30,50,0,0", "-20,50,0,0", "-10,50,0,0"],
        "{text}"
    );

    let out = cmd()
        .args([
            "frequency",
            "tests/data/reclose_1999_ascii.cfg",
            "--method",
            "crossings",
            "--cycles",
            "5",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["channel"]["id"], "VA");
    assert_eq!(v["method"], "zero_crossings");
    assert_eq!(v["samples"], 100);
    assert_eq!(v["summary"]["min"]["value"], 50.0);
    let points = v["points"].as_array().unwrap();
    assert_eq!(points[0]["frequency"], serde_json::Value::Null);
    assert_eq!(points[10]["frequency"], 50.0);
    assert_eq!(points[10]["deviation"], 0.0);
}

#[test]
fn frequency_from_the_positive_sequence() {
    let dir = tempfile::tempdir().unwrap();
    // 55 Hz, 1 s: over 10 cycles a 5 Hz offset turns a whole turn, which
    // must not wrap.
    let path = write_off_nominal_samples(dir.path(), 55.0, 0.0, 4000);
    cmd()
        .arg("frequency")
        .arg(&path)
        .args(["--cycles", "10"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Source     V+ (VA VB VC)\n"))
        .stdout(predicate::str::contains("phasor over 10 cycles (80 samples)").not())
        .stdout(predicate::str::contains("mean 55.000 Hz"))
        .stdout(predicate::str::contains("f from").not());

    let out = cmd()
        .arg("frequency")
        .arg(&path)
        .args(["--from", "100", "--to", "120", "--step", "10ms", "--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "time_ms,source,frequency_hz,deviation_hz,rocof_hz_per_s");
    assert_eq!(lines.len(), 4, "{text}");
    for line in &lines[1..] {
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells[1], "V+", "{text}");
        assert!((cells[2].parse::<f64>().unwrap() - 55.0).abs() < 1e-3, "{text}");
    }

    let out = cmd()
        .arg("frequency")
        .arg(&path)
        .args(["--to", "60", "--format", "json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["channel"], serde_json::Value::Null);
    assert_eq!(v["sources"][0]["id"], "V+");
    assert_eq!(v["sources"][0]["channels"], serde_json::json!(["VA", "VB", "VC"]));
    assert_eq!(v["points"][0]["source"], "V+");

    // The voltages come on at 200 ms: the currents before.
    let path = write_off_nominal_samples(dir.path(), 50.0, 0.2, 1600);
    cmd()
        .arg("frequency")
        .arg(&path)
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Source     V+ (VA VB VC), else I+ (IA IB IC)\n",
        ))
        .stdout(predicate::str::is_match(r"\n59\.8 ms +50\.000 +I\+ ").unwrap())
        .stdout(predicate::str::is_match(r"\n299\.8 ms +50\.000 +V\+ ").unwrap());

    // --channel measures that channel only, as before.
    cmd()
        .arg("frequency")
        .arg(&path)
        .args(["--channel", "IA"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Channel    A1 IA [A]"));
}

#[test]
fn frequency_errors() {
    cmd()
        .args(["frequency", "tests/data/fault_2013.cfg", "--channel", "TRIP_A"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("TRIP_A is a binary channel"));
    cmd()
        .args([
            "frequency",
            "tests/data/fault_2013.cfg",
            "--method",
            "crossings",
            "--cycles",
            "1.5",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("give --cycles as a whole number"));
    cmd()
        .args([
            "frequency",
            "tests/data/fault_2013.cfg",
            "--method",
            "phasor",
            "--cycles",
            "1.5",
        ])
        .assert()
        .success();
    cmd()
        .args(["frequency", "tests/data/fault_2013.cfg", "--channel", "X"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown channel 'X'"));
}

#[test]
fn dc_offset_of_the_fault_current() {
    // Phase B of fault_2013 carries 3 kA DC decaying with τ = 40 ms.
    cmd()
        .args(["dc-offset", "tests/data/fault_2013.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Fault     B-N at 0.000 s, interrupted at +0.100 s",
        ))
        .stdout(predicate::str::contains("(3 cycles, 120 samples, 50 Hz)"))
        .stdout(predicate::str::is_match(r"B +faulted +3\.000k +60\.0 % +40\.0 ms +12\.6").unwrap())
        .stdout(predicate::str::is_match(r"A +0\.000 +0\.0 % +- +-").unwrap());
    // No DC in fault_1999: no τ.
    cmd()
        .args(["dc-offset", "tests/data/fault_1999.cfg"])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"A +faulted +\S+ +0\.0 % +- +-").unwrap());
    cmd()
        .args(["dc-offset", "tests/data/fault_1999.cfg", "--to", "-30"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No fault found."));
}

#[test]
fn dc_offset_json_and_errors() {
    let out = cmd()
        .args([
            "dc-offset",
            "tests/data/reclose_1999_ascii.cfg",
            "--json",
            "--cycles",
            "2",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["found"], true);
    assert_eq!(v["fault_type"], "A-B");
    assert_eq!(v["window"]["samples"], 40);
    let phase = |p: usize, key: &str| v["phases"][p][key].as_f64().unwrap();
    // A and B: ±2.5 kA, τ = 30 ms, opposite signs.
    assert!((phase(0, "dc") - 2500.0).abs() < 5.0, "{}", phase(0, "dc"));
    assert!((phase(1, "dc") + 2500.0).abs() < 5.0, "{}", phase(1, "dc"));
    for p in 0..2 {
        assert!((phase(p, "tau_s") - 0.030).abs() < 3e-4);
        assert_eq!(v["phases"][p]["faulted"], true);
    }
    assert!(v["phases"][2]["tau_s"].is_null());
    assert_eq!(v["phases"][2]["channel"], "IC");
    assert_eq!(v["phases"][2]["tau_above_limit"], false);

    cmd()
        .args(["dc-offset", "tests/data/fault_2013.cfg", "--cycles", "0"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("at least 1 cycle"));
    cmd()
        .args(["dc-offset", "tests/data/fault_2013.cfg", "--current", "IA,IB"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("--current"));
}

/// Writes one end of a line as an ASCII .cfg / .dat to `dir/<name>.cfg`:
/// 50 Hz currents IA, IB, IC (unit `unit`), `rate` samples per s from 100 ms
/// before to 112 ms after the trigger at `trigger` s after 00:00:00. Load
/// `load` A peak at -20°, A to B (so `sign` -1 for end B); from 1.000 s on,
/// phase A carries `fault` A peak at `fault_deg`° into the line.
#[allow(clippy::too_many_arguments)]
fn write_end(
    dir: &std::path::Path,
    name: &str,
    (rate, trigger, line_frequency): (usize, f64, f64),
    unit: &str,
    sign: f64,
    load: f64,
    (fault, fault_deg): (f64, f64),
) -> std::path::PathBuf {
    use std::f64::consts::TAU;
    let scale = if unit == "kA" { 1e3 } else { 1.0 };
    let multiplier = 0.01 / scale;
    let start = trigger - 0.1;
    let n = (0.212 * rate as f64).round() as usize + 1;
    let stamp = |t: f64| format!("01/01/2020,00:00:{t:09.6}");
    let mut cfg = format!("{name},DEV,1999\n3,3A,0D\n");
    for (i, p) in ["A", "B", "C"].iter().enumerate() {
        cfg += &format!("{},I{p},{p},LINE,{unit},{multiplier},0,0,-1e9,1e9,1,1,P\n", i + 1);
    }
    cfg += &format!(
        "{line_frequency}\n1\n{rate},{n}\n{}\n{}\nASCII\n1\n",
        stamp(start),
        stamp(trigger)
    );
    let mut dat = String::new();
    for k in 0..n {
        let t = start + k as f64 / rate as f64;
        dat += &format!("{},{}", k + 1, k * 1_000_000 / rate);
        for p in 0..3 {
            let shift = -(p as f64) * TAU / 3.0;
            let (amp, deg) = if p == 0 && t >= 1.0 {
                (fault, fault_deg)
            } else {
                (sign * load, -20.0)
            };
            let v = amp * (TAU * 50.0 * t + deg.to_radians() + shift).cos();
            dat += &format!(",{}", (v / scale / multiplier).round());
        }
        dat += "\n";
    }
    let cfg_path = dir.join(format!("{name}.cfg"));
    std::fs::write(&cfg_path, cfg).unwrap();
    std::fs::write(dir.join(format!("{name}.dat")), dat).unwrap();
    cfg_path
}

/// End A (1 kHz, trigger at 1.000 s) and end B (2 kHz, in kA, trigger 12 ms
/// later) of a line with an internal phase A fault at 1.000 s.
fn two_ends(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let a = write_end(dir, "end_a", (1000, 1.0, 50.0), "A", 1.0, 500.0, (4000.0, -80.0));
    let b = write_end(dir, "end_b", (2000, 1.012, 50.0), "kA", -1.0, 500.0, (2000.0, -75.0));
    (a, b)
}

fn compare_json(args: &[&std::ffi::OsStr]) -> serde_json::Value {
    let out = cmd()
        .arg("compare")
        .args(args)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn compare_the_same_recording_in_two_formats() {
    // test_ascii.cff holds the data of fault_2013 as ASCII.
    cmd()
        .args([
            "compare",
            "tests/data/fault_2013.cfg",
            "tests/data/test_ascii.cff",
            "--at",
            "40",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "absolute time: B's trigger at 0.00 ms in A's time",
        ))
        .stdout(predicate::str::is_match(r"IB +IB +A +3\.458k +3\.458k +1\.000 +-117\.7° +-117\.7° +0\.0°").unwrap())
        .stdout(predicate::str::is_match(r"VB +VB +kV +17\.68 +17\.68 +1\.000").unwrap());
    // 5 ms later is 90° behind at 50 Hz.
    let v = compare_json(&[
        "tests/data/fault_2013.cfg".as_ref(),
        "tests/data/test_ascii.cff".as_ref(),
        "--at".as_ref(),
        "-100".as_ref(),
        "--shift".as_ref(),
        "5".as_ref(),
        "--channels".as_ref(),
        "VA,IA".as_ref(),
    ]);
    assert_eq!(v["alignment"]["offset_s"], 0.005);
    assert_eq!(v["pairs"].as_array().unwrap().len(), 2);
    assert_eq!(v["pairs"][0]["a"], "IA");
    assert_eq!(v["pairs"][1]["angle_difference"], -90.0);
}

#[test]
fn compare_two_line_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = two_ends(dir.path());
    let args = |extra: &[&str]| {
        let mut v: Vec<std::ffi::OsString> = vec![a.clone().into(), b.clone().into()];
        v.extend(extra.iter().map(Into::into));
        v
    };
    let json = |extra: &[&str]| {
        let v = args(extra);
        compare_json(&v.iter().map(|s| s.as_os_str()).collect::<Vec<_>>())
    };
    let diff = |v: &serde_json::Value, p: usize| v["differential"]["phases"][p]["diff"].as_f64().unwrap();

    // Before the fault the load passes through: B is A turned by 180°, the
    // differential current is (almost) 0. B's kA are shown in A.
    let v = json(&["--at", "-20", "--differential"]);
    assert_eq!(v["alignment"]["offset_s"], 0.012);
    assert_eq!(v["pairs"][0]["unit"], "A");
    assert!((v["pairs"][1]["ratio"].as_f64().unwrap() - 1.0).abs() < 1e-3);
    assert!((v["pairs"][1]["angle_difference"].as_f64().unwrap().abs() - 180.0).abs() < 0.5);
    for p in 0..3 {
        assert!(diff(&v, p) < 2.0, "{}", diff(&v, p));
    }
    // During the internal fault, phase A: |4000∠-80° + 2000∠-75°| / √2.
    let v = json(&["--at", "40", "--differential"]);
    assert!((diff(&v, 0) - 4239.0).abs() < 10.0, "{}", diff(&v, 0));
    assert!(diff(&v, 1) < 2.0);
    // B measured the other way: the load shows as twice the current.
    let v = json(&["--at", "-20", "--differential", "--invert-b"]);
    assert!((diff(&v, 1) - 707.1).abs() < 2.0, "{}", diff(&v, 1));
    // Aligning the triggers ignores the 12 ms: 216° more.
    let v = json(&["--at", "-20", "--align", "trigger"]);
    assert!((v["pairs"][1]["angle_difference"].as_f64().unwrap() - 36.0).abs() < 0.5);
    // The fault inceptions give the right alignment back.
    let v = json(&["--at", "-20", "--align", "fault"]);
    assert!((v["alignment"]["offset_s"].as_f64().unwrap() - 0.012).abs() < 1.5e-3);

    cmd()
        .arg("compare")
        .args(args(&["--at", "40", "--differential"]))
        .assert()
        .success()
        .stdout(predicate::str::contains("B's trigger at +12.00 ms in A's time"))
        .stdout(predicate::str::contains(
            "Differential: A IA IB IC · B IA IB IC, both measured into the line",
        ))
        .stdout(predicate::str::is_match(r"\nA +2\.828k +1\.414k +4\.239k").unwrap());
}

#[test]
fn compare_trend_of_two_line_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = two_ends(dir.path());
    // The internal fault starts at A's 0 ms: phase A's differential current
    // rises from 0 to |4000∠-80° + 2000∠-75°| / √2 one cycle later.
    let out = cmd()
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .args(["--trend", "--differential", "--from", "-40", "--to", "60"])
        .assert()
        .success()
        .stdout(predicate::str::contains("step 1 cycle, 6 rows"))
        .stdout(predicate::str::contains("time      A diff [A]  A %"))
        .stdout(predicate::str::contains("IA B/A").not())
        .stdout(predicate::str::is_match(r"-20\.0 ms +0\.000 +0\.0 %").unwrap())
        .stdout(predicate::str::is_match(r"40\.0 ms +4\.239k +199\.8 %").unwrap());
    drop(out);

    let v = compare_json(&[
        a.as_os_str(),
        b.as_os_str(),
        "--trend".as_ref(),
        "--differential".as_ref(),
        "--channels".as_ref(),
        "IB".as_ref(),
        "--from".as_ref(),
        "-40".as_ref(),
        "--to".as_ref(),
        "60".as_ref(),
    ]);
    assert_eq!(v["samples"], 20);
    assert_eq!(v["step_s"], 0.02);
    assert_eq!(v["differential"]["b"][0], "IA");
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 6);
    for s in steps {
        // Phase B carries the load through the line.
        assert!((s["pairs"][0]["ratio"].as_f64().unwrap() - 1.0).abs() < 1e-3);
        assert!(s["differential"][1]["diff"].as_f64().unwrap() < 2.0);
    }
    let diff_a = |s: &serde_json::Value| s["differential"][0]["diff"].as_f64().unwrap();
    assert!(diff_a(&steps[0]) < 2.0);
    assert!((diff_a(&steps[5]) - 4239.0).abs() < 10.0, "{}", diff_a(&steps[5]));

    let out = cmd()
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .args([
            "--trend",
            "--channels",
            "IA,IB",
            "--step",
            "10ms",
            "--from",
            "-20",
            "--to",
            "20",
        ])
        .args(["--format", "csv"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "time_ms,IA_ratio,IA_angle_difference_deg,IB_ratio,IB_angle_difference_deg"
    );
    assert_eq!(lines.len(), 6);
    let first: Vec<f64> = lines[1].split(',').map(|x| x.parse().unwrap()).collect();
    assert_eq!(first[0], -20.0);
    for (x, want) in first[1..].iter().zip([1.0, 180.0, 1.0, 180.0]) {
        assert!((x - want).abs() < 1e-3, "{}", lines[1]);
    }
}

#[test]
fn compare_trend_of_the_same_recording() {
    cmd()
        .args([
            "compare",
            "tests/data/fault_2013.cfg",
            "tests/data/test_ascii.cff",
            "--trend",
            "--channels",
            "IA,VA",
        ])
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"\n-?\d+\.\d+ ms +1\.000 +0\.0° +1\.000 +0\.0°\n").unwrap())
        .stdout(predicate::str::is_match(r"ms +(0\.|1\.00[1-9]|[2-9])").unwrap().not());
}

#[test]
fn compare_plot_difference() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = two_ends(dir.path());
    let plot = |extra: &[&str]| {
        let out = cmd()
            .arg("compare")
            .arg(&a)
            .arg(&b)
            .args([
                "--plot",
                "--difference",
                "--channels",
                "IA,IB",
                "--from",
                "-40",
                "--to",
                "-1",
            ])
            .args(["--width", "60", "--height", "4"])
            .args(extra)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    let percent = |text: &str, id: &str| -> f64 {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{id} B − A [A], max |B − A| ")))
            .unwrap();
        line.rsplit_once(" (")
            .unwrap()
            .1
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    // Before the fault the load passes through, B measured into the line
    // too: B − A is twice A.
    let text = plot(&[]);
    assert!(text.contains("\nIB (B) [A], shifted by +12.00 ms, from kA\n"), "{text}");
    assert!((percent(&text, "IB") - 200.0).abs() < 5.0, "{text}");
    // B turned: B − A = −(A + B), the differential current: 0.
    let text = plot(&["--invert-b"]);
    assert!(
        text.contains("\nIB (B) [A], shifted by +12.00 ms, from kA, inverted\n"),
        "{text}"
    );
    // B's samples (2 kHz) fall on A's (1 kHz): no interpolation, exactly 0.
    assert!(
        text.contains("\nIA B − A [A], max |B − A| 0.000 (0.0 % of A's peak)\n"),
        "{text}"
    );
    assert!(
        text.contains("\nIB B − A [A], max |B − A| 0.000 (0.0 % of A's peak)\n"),
        "{text}"
    );

    // The internal fault from 0 ms: phase A differs, phase B doesn't.
    let out = cmd()
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .args([
            "--plot",
            "--difference",
            "--invert-b",
            "--channels",
            "IA,IB",
            "--from",
            "20",
            "--to",
            "60",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(percent(&text, "IA") > 50.0, "{text}");
    assert!(percent(&text, "IB") < 2.0, "{text}");

    // The same recording in two formats: no difference at all.
    cmd()
        .args(["compare", "tests/data/fault_2013.cfg", "tests/data/test_ascii.cff"])
        .args(["--plot", "--difference", "--channels", "IA", "--width", "60"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "IA B − A [A], max |B − A| 0.000 (0.0 % of A's peak)",
        ));
    // Only with --plot.
    cmd()
        .args([
            "compare",
            "tests/data/fault_2013.cfg",
            "tests/data/test_ascii.cff",
            "--difference",
        ])
        .assert()
        .code(2);
}

#[test]
fn compare_plot() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = two_ends(dir.path());
    let out = cmd()
        .arg("compare")
        .arg(&a)
        .arg(&b)
        .args(["--plot", "--channels", "IA,IB", "--from", "-40", "--to", "80"])
        .args(["--width", "60", "--height", "4"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("Window     -40.0 ms .. 80.0 ms in A's time"), "{text}");
    assert!(text.contains("\nIA (A) [A]\n"));
    assert!(text.contains("\nIA (B) [A], shifted by +12.00 ms, from kA\n"));
    assert!(text.contains("\nIB (B) [A], shifted by +12.00 ms, from kA\n"));
    // A and B on the same y range: both plots of a pair have the same labels.
    assert_eq!(text.matches(" 3.961k\n").count(), 2, "{text}");
    assert_eq!(text.matches(" -3.961k\n").count(), 2, "{text}");
    assert_eq!(text.matches(" 498.8\n").count(), 2, "{text}");
    // The width holds: no line longer than 60 columns.
    assert!(text.lines().skip(5).all(|l| l.chars().count() <= 60), "{text}");
}

#[test]
fn compare_errors() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = two_ends(dir.path());
    let other = write_end(dir.path(), "other", (1000, 1.0, 60.0), "A", 1.0, 500.0, (500.0, -20.0));
    let run = |extra: &[&str], b: &std::path::Path| {
        let mut c = cmd();
        c.arg("compare").arg(&a).arg(b).args(extra);
        c.assert()
    };
    run(&["--shift", "10000"], &b)
        .code(1)
        .stderr(predicate::str::contains("don't overlap in time"));
    run(&[], &other).code(1).stderr(predicate::str::contains("--frequency"));
    run(&["--frequency", "50"], &other).success();
    run(&["--pair", "IA"], &b)
        .code(2)
        .stderr(predicate::str::contains("A_ID=B_ID"));
    run(&["--pair", "IA=IL1"], &b)
        .code(1)
        .stderr(predicate::str::contains("B has no analog channel 'IL1'"));
    cmd()
        .args(["compare", "tests/data/fault_2013.cfg"])
        .arg(&b)
        .args(["--align", "trigger"])
        .assert()
        .success();
    cmd()
        .args([
            "compare",
            "tests/data/fault_2013.cfg",
            "tests/data/old_1991.cfg",
            "--channels",
            "VA",
        ])
        .assert()
        .code(1);
    run(&["--trend", "--plot"], &b).code(2);
    run(&["--format", "csv"], &b)
        .code(2)
        .stderr(predicate::str::contains("--format csv needs --trend"));
    run(&["--plot", "--format", "json"], &b)
        .code(2)
        .stderr(predicate::str::contains("--plot draws text only"));
    run(&["--trend", "--from", "500", "--to", "600"], &b)
        .code(1)
        .stderr(predicate::str::contains("no window"));
}
