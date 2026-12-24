//! Parse examples with the production CLI, without entering workspace discovery or dispatch.
use super::arguments::Cli;
use clap::{CommandFactory, Parser, error::ErrorKind};
use regex::Regex;
use std::{fs, process::Command, sync::LazyLock};

fn validate(command: &str) -> Result<(), String> {
    let words = shlex::split(command).ok_or("invalid shell quoting")?;
    if !matches!(words.first().map(String::as_str), Some("ws" | "./ws")) {
        return Err("expected a ws invocation".into());
    }
    for args in words.split(|word| matches!(word.as_str(), "|" | "&&" | "||" | ";")) {
        if !matches!(args.first().map(String::as_str), Some("ws" | "./ws")) {
            continue;
        }
        match Cli::try_parse_from(args) {
            Ok(_) => continue,
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::DisplayHelp
                        | ErrorKind::DisplayVersion
                        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

fn check_text(file: &str, text: &str, errors: &mut Vec<String>) -> usize {
    static INLINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"`((?:\./)?ws(?:\s+[^`]+)?)`").unwrap());
    static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:\./)?ws(?:\s|$)").unwrap());
    static MENTION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|\s)((?:\./)?ws\s+.+)").unwrap());
    let mut count = 0;
    let mut lines = text.lines().enumerate();
    while let Some((index, raw)) = lines.next() {
        let mut check = |cmd: &str| {
            count += 1;
            if let Err(reason) = validate(cmd) {
                errors.push(format!("{file}:{}: {cmd}\n{reason}", index + 1));
            }
        };
        let line = raw.trim();
        let shell = line.strip_prefix("$ ").unwrap_or(line);
        if START.is_match(shell) {
            let mut command = shell.to_owned();
            while command.ends_with('\\') {
                let Some((_, next)) = lines.next() else { break };
                command.pop();
                command.push_str(next.trim_start());
            }
            check(&command);
            continue;
        }
        for capture in INLINE.captures_iter(line) {
            check(&capture[1]);
        }
        // Plain commands in annotations run to the sentence boundary.
        let annotation = if file.ends_with(".yaml") || file.ends_with(".yml") {
            line.split_once('#').map(|(_, comment)| comment)
        } else if file.ends_with(".schema.json") {
            line.strip_prefix("\"description\": \"")
                .map(|s| s.trim_end_matches([',', '"']))
        } else {
            None
        };
        if let Some(note) = annotation {
            for sentence in note.split(". ") {
                if let Some(capture) = MENTION.captures(sentence) {
                    check(capture[1].trim_end_matches('.'));
                }
            }
        }
    }
    count
}

// Match the documentation link check, including new files but excluding local overrides.
fn scan(errors: &mut Vec<String>) -> usize {
    let output = Command::new("git")
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "*.md",
            "*.yaml",
            "*.yml",
            "*.schema.json",
        ])
        .output()
        .expect("list documentation files");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let paths = String::from_utf8(output.stdout).unwrap();
    let mut count = 0;
    for file in paths.split_terminator('\0') {
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => panic!("{file}: {e}"),
        };
        count += check_text(file, &text, errors);
    }
    count
}

#[test]
fn documented_commands_match_clap() {
    let mut errors = Vec::new();
    assert!(scan(&mut errors) > 0, "no CLI examples found");
    let help = Cli::command().get_after_help().unwrap().to_string();
    assert!(check_text("ws --help", &help, &mut errors) > 0);
    assert_eq!(
        check_text(
            "config sync hint",
            super::include_sync::SETUP_HINT,
            &mut errors
        ),
        2
    );
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn examples_include_quoted_arguments_comments_and_pipelines() {
    let mut errors = Vec::new();
    let examples = r#"Use `ws --version`, `ws server`, `ws ps` or `ws --help`.
$ ./ws -c 'path with spaces.yaml' config check # comment
ws --example -p backend status --json | jq '.services'
ws server token generate developer \
    --grant 'i:db=logs,restart'
See `ws.theme`, `/ws` and `command -v ws`."#;
    assert_eq!(check_text("guide.md", examples, &mut errors), 7);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn stale_examples_report_each_location() {
    let mut errors = Vec::new();
    check_text(
        "guide.md",
        "Run `ws check` or `ws profile backend`.\n./ws logs api --follow --no-follow\nws config render --format=std",
        &mut errors,
    );
    check_text(
        "example.yaml",
        "enabled: false # Run ws admin enable.",
        &mut errors,
    );
    check_text(
        "workspace.schema.json",
        r#""description": "Run ws sync.""#,
        &mut errors,
    );
    assert_eq!(errors.len(), 6, "{errors:?}");
    assert!(errors[0].starts_with("guide.md:1: ws check"));
    assert!(errors[3].starts_with("guide.md:3: ws config render"));
}

#[test]
fn linux_package_validates_the_embedded_example() {
    use super::{command::Command as WsCommand, config_command::ConfigCommand};

    let script = include_str!("../../../scripts/package.sh");
    let args = script
        .lines()
        .find_map(|line| line.trim().strip_prefix(r#""$binary" --example "#))
        .expect("Linux package must check the embedded example");
    let words = shlex::split(args).expect("valid shell quoting");
    let cli = Cli::try_parse_from(
        ["ws", "--example"]
            .into_iter()
            .chain(words.iter().map(String::as_str)),
    )
    .expect("package command must match the CLI");
    assert!(matches!(
        cli.command,
        Some(WsCommand::Config(ConfigCommand::Check))
    ));
}

#[test]
fn editor_commands_match_clap() {
    let watcher = include_str!("../../../assets/jetbrains/watcherTasks.xml");
    let args = Regex::new(r#"name="arguments" value="([^"]+)""#)
        .unwrap()
        .captures(watcher)
        .expect("JetBrains file watcher arguments");
    let command = format!(
        "ws {}",
        args[1]
            .replace("&quot;", "\"")
            .replace("@CONFIG@", "my workspace.yaml")
    );
    validate(&command).expect("JetBrains file watcher");
    validate(&super::ide_assets::watch_command("ws", "my workspace.yaml"))
        .expect("JetBrains startup task");

    let extension = include_str!("../../../assets/vscode/extension.js");
    let args = Regex::new(r"execFile\(cli,\s*\[([^\]]+)\]")
        .unwrap()
        .captures(extension)
        .expect("VS Code sync arguments");
    let words = args[1].split(',').map(|arg| match arg.trim() {
        "config" => "my workspace.yaml",
        literal => literal
            .strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .expect("VS Code argument literal"),
    });
    Cli::try_parse_from(std::iter::once("ws").chain(words)).expect("VS Code sync");
}
