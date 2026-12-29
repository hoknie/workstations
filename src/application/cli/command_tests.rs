use super::arguments::Cli;
use clap::{CommandFactory, Parser, error::ErrorKind};

#[test]
fn command_groups_show_help_without_dispatch() {
    for name in ["ui", "portal"] {
        let err = Cli::try_parse_from(["ws", name]).err().unwrap();
        assert_eq!(
            err.kind(),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        );
        let help = err.to_string();
        assert!(!help.contains("Examples"));
        for (group, child) in [
            ("process", "start"),
            ("daemon", "start"),
            ("browser", "pair"),
        ] {
            let err = Cli::try_parse_from(["ws", name, group]).err().unwrap();
            assert_eq!(
                err.kind(),
                ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
            );
            assert!(err.to_string().contains(child));
            assert!(Cli::try_parse_from(["ws", name, group, child]).is_ok());
            assert!(Cli::try_parse_from(["ws", name, child]).is_ok());
            assert!(
                help.lines()
                    .any(|line| line.split_whitespace().next() == Some(group))
            );
            assert_eq!(
                help.lines()
                    .any(|line| line.split_whitespace().next() == Some(child)),
                child == "start"
            );
        }
        for action in ["start", "restart", "stop", "status"] {
            assert!(Cli::try_parse_from(["ws", name, action]).is_ok());
            assert!(Cli::try_parse_from(["ws", name, "daemon", action]).is_ok());
        }
        for action in ["enable", "disable"] {
            assert!(Cli::try_parse_from(["ws", name, "daemon", action]).is_ok());
            assert!(Cli::try_parse_from(["ws", name, action]).is_err());
            assert!(Cli::try_parse_from(["ws", name, "process", action]).is_err());
        }
        assert!(Cli::try_parse_from(["ws", name, "daemon", "serve"]).is_err());
        assert!(Cli::try_parse_from(["ws", name, "--port", "0"]).is_err());
    }
    let cli = Cli::command();
    let portal = cli.find_subcommand("portal").unwrap();
    let groups = portal
        .get_subcommands()
        .filter(|c| !c.is_hide_set())
        .map(|c| c.get_name())
        .collect::<Vec<_>>();
    assert_eq!(
        groups,
        [
            "start",
            "status",
            "restart",
            "stop",
            "daemon",
            "process",
            "mcp",
            "browser",
            "config",
            "catalog",
            "access",
            "maintenance"
        ]
    );
    for group in portal
        .get_subcommands()
        .filter(|cmd| !cmd.is_hide_set() && cmd.get_subcommands().next().is_some())
        .map(|cmd| cmd.get_name())
    {
        let err = Cli::try_parse_from(["ws", "portal", group]).err().unwrap();
        assert_eq!(
            err.kind(),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        );
        assert!(!err.to_string().contains("Examples"));
    }
}

#[test]
fn portal_mcp_requires_a_workspace() {
    let err = Cli::try_parse_from(["ws", "portal", "mcp"]).err().unwrap();
    assert_eq!(err.kind(), ErrorKind::MissingRequiredArgument);
    assert!(Cli::try_parse_from(["ws", "portal", "mcp", "demo"]).is_ok());
}

#[test]
fn grouped_and_legacy_portal_commands_accept_the_same_arguments() {
    for (group, args) in [
        ("config", "init"),
        ("catalog", "workspace add ./workspace.yaml --name Demo"),
        ("catalog", "organization list"),
        ("catalog", "login team --code sample"),
        ("catalog", "logout team"),
        (
            "catalog",
            "join https://example.org --workspace ./workspace.yaml",
        ),
        ("access", "user list"),
        ("access", "group list"),
        ("access", "role list"),
        ("access", "invitation list"),
        ("access", "token list"),
        ("access", "recover"),
        ("maintenance", "backup"),
        ("maintenance", "restore test.wsb --confirm"),
        ("maintenance", "audit --format csv"),
    ] {
        for prefix in [
            vec!["ws", "portal", "--team", group],
            vec!["ws", "portal", "--team"],
        ] {
            Cli::try_parse_from(prefix.into_iter().chain(args.split_whitespace()))
                .unwrap_or_else(|e| panic!("{args}: {e}"));
        }
    }
}

#[test]
fn portal_help_and_config_are_independent_of_workspace_selection() {
    for command in [
        "portal",
        "portal daemon",
        "portal daemon start",
        "portal daemon status",
    ] {
        let err = Cli::try_parse_from(
            ["ws"]
                .into_iter()
                .chain(command.split_whitespace())
                .chain(["--help"]),
        )
        .err()
        .unwrap();
        assert_eq!(err.kind(), ErrorKind::DisplayHelp);
        let help = err.to_string();
        assert!(help.contains("Portal YAML"));
        for flag in [
            "workspace.yaml",
            "--example",
            "--profile",
            "--mode",
            "--set",
        ] {
            assert!(!help.contains(flag), "{help}");
        }
    }
    for command in [
        "ws -c custom.yaml portal daemon start",
        "ws portal daemon start -c custom.yaml",
    ] {
        let cli = Cli::try_parse_from(command.split_whitespace()).unwrap();
        assert_eq!(
            cli.workspace.config.unwrap(),
            std::path::Path::new("custom.yaml")
        );
    }
    let err = Cli::try_parse_from(["ws", "ui", "daemon", "start", "--help"])
        .err()
        .unwrap();
    assert!(err.to_string().contains("workspace.yaml"));
}
