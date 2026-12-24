//! The `hl7` command itself (spec §1).

#[test]
fn the_command_lists_its_subcommands_and_needs_one() {
    let output = crate::hl7(&["--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for subcommand in ["v2", "fake", "convert"] {
        assert!(help.contains(subcommand), "{help}");
    }
    assert!(
        help.contains("are the registered trademarks of Health Level Seven"),
        "{help}"
    );

    let output = crate::hl7(&["convert", "--help"]).output().unwrap();
    let help = String::from_utf8(output.stdout).unwrap();
    for conversion in [
        "er7-to-json",
        "er7-to-xml",
        "json-to-er7",
        "xml-to-er7",
        "xsd-to-dictionary",
    ] {
        assert!(help.contains(conversion), "{help}");
    }

    let version = crate::hl7(&["--version"]).output().unwrap();
    assert!(version.status.success());
    assert!(
        String::from_utf8(version.stdout)
            .unwrap()
            .starts_with("hl7 ")
    );

    // No subcommand, or an unknown one, is a usage error: clap's status, 2.
    for arguments in [
        &[][..],
        &["v3"][..],
        &["convert"][..],
        &["convert", "er7-to-csv"][..],
    ] {
        let output = crate::hl7(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(
            output.stdout.is_empty() || arguments.is_empty(),
            "{arguments:?}"
        );
    }
}

#[test]
fn every_help_page_has_examples_and_the_trademark_notice() {
    for subcommand in [
        &[][..],
        &["v2"][..],
        &["fake"][..],
        &["convert"][..],
        &["convert", "er7-to-json"][..],
        &["convert", "er7-to-xml"][..],
        &["convert", "json-to-er7"][..],
        &["convert", "xml-to-er7"][..],
        &["convert", "xsd-to-dictionary"][..],
    ] {
        let output = crate::hl7(subcommand).arg("--help").output().unwrap();
        assert!(output.status.success(), "{subcommand:?}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Examples:\n  hl7 "), "{subcommand:?}: {help}");
        assert!(
            help.contains("are the registered trademarks of Health Level Seven"),
            "{subcommand:?}: {help}"
        );
        // -h stays short: no examples.
        let short = crate::hl7(subcommand).arg("-h").output().unwrap();
        let short = String::from_utf8(short.stdout).unwrap();
        assert!(!short.contains("Examples:"), "{subcommand:?}: {short}");
    }
}

#[test]
fn a_dash_is_standard_output() {
    let directory = std::env::temp_dir().join(format!("hl7-dash-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let run = |arguments: &[&str]| {
        let output = crate::hl7(arguments)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments:?}");
        output.stdout
    };
    std::fs::write(directory.join("m.hl7"), run(&["fake"])).unwrap();
    for arguments in [
        &["fake", "--seed", "1"][..],
        &["v2", "--er7", "m.hl7"][..],
        &["convert", "er7-to-json", "m.hl7"][..],
    ] {
        let dashed = [arguments, &["-o", "-"][..]].concat();
        assert_eq!(run(&dashed), run(arguments), "{arguments:?}");
    }
    assert!(!directory.join("-").exists());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_closed_standard_error_keeps_the_exit_status() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = crate::hl7(&["v2", "no-such-file.hl7"])
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}
