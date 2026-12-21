//! The `hl7` command itself (spec §1).

#[test]
fn the_command_lists_its_subcommands_and_needs_one() {
    let output = crate::hl7(&["--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for subcommand in ["v2", "generate", "convert"] {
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
        &["generate"][..],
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
