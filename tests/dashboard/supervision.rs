use super::fixture::Project;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Output},
};

// Isolate manager state and execute only the generated foreground argv, never a real user unit.
const MANAGER: &str = r#"#!/usr/bin/env python3
import os, pathlib, plistlib, subprocess, sys
home=pathlib.Path(os.environ['HOME'])
state=home/'loaded'
tool=pathlib.Path(sys.argv[0]).name
args=sys.argv[1:]
if tool=='launchctl':
    unloading=home/'unloading'
    if args[0]=='print':
        if unloading.exists():
            unloading.unlink()
            sys.exit(0)
        sys.exit(0 if state.exists() else 113)
    if args[0]=='bootout':
        state.rename(unloading)
        sys.exit()
    assert args[0]=='bootstrap'
    job=plistlib.loads(pathlib.Path(args[2]).read_bytes())
    assert job['KeepAlive']=={'SuccessfulExit':False}
    assert job['StandardOutPath']=='/dev/null'
    argv=job['ProgramArguments']
elif tool=='systemctl':
    if 'show' in args: print('LoadState=loaded' if state.exists() else 'LoadState=not-found')
    else:
        assert 'stop' in args
        state.unlink()
    sys.exit()
else:
    assert '--property=Restart=on-failure' in args and '--property=KillMode=process' in args
    argv=args[args.index('--')+1:]
assert '--foreground' in argv
if (home/'fail').exists(): sys.exit(5)
with state.open('x') as f:
    child=subprocess.Popen(argv,start_new_session=True,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    f.write(str(child.pid))
"#;

#[test]
fn shared_daemon_policy_for_dashboard_and_portal() {
    for (server, team) in [("ui", false), ("portal", false), ("portal", true)] {
        let project =
            Project(std::path::PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
        let home = &project.0;
        fs::create_dir(home).unwrap();
        if server == "ui" {
            fs::write(home.join("workspace.yaml"),"version: 1\nscopes:\n  default: local\n  registry:\n    local: {type: local}\nservices:\n  api: {control: {command: demo}}\n").unwrap();
        }
        for name in ["launchctl", "systemctl", "systemd-run"] {
            let path = home.join(name);
            fs::write(&path, MANAGER).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let run = |args: &str| -> Output {
            Command::new(env!("CARGO_BIN_EXE_ws"))
                .current_dir(home)
                .env("HOME", home)
                .env("PATH", format!("{}:/usr/bin:/bin", home.display()))
                .env_remove("WS_PEER_KEY")
                .env_remove("WS_PORTAL_KEY")
                .env_remove("WS_PORTAL_KEY_FILE")
                .args([server, "--port", "0"])
                .args(team.then_some("--team"))
                .args(args.split_whitespace())
                .output()
                .unwrap()
        };
        let ok = |args: &str| {
            let out = run(args);
            assert!(
                out.status.success(),
                "{server} {args}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            out
        };
        let status = || {
            serde_json::from_slice::<serde_json::Value>(&ok("daemon status --json").stdout).unwrap()
        };
        if server == "portal" {
            assert!(
                !run("catalog workspace add missing.yaml --name Missing")
                    .status
                    .success()
            );
            assert!(!home.join("workspace.yaml").exists());
        }
        assert!(!run("daemon start --foreground").status.success());
        assert!(!run("daemon stop --foreground").status.success());
        assert!(!run("daemon start").status.success());
        assert!(!run("daemon restart").status.success());
        assert_eq!(status()["configured"], false);
        ok("daemon enable");
        ok("daemon enable");
        assert_eq!(status()["configured"], true);
        assert_eq!(status()["loaded"], false);
        fs::write(home.join("fail"), "").unwrap();
        assert!(!run("daemon start").status.success());
        assert_eq!(status()["configured"], true);
        ok("daemon disable");
        fs::remove_file(home.join("fail")).unwrap();
        let plain = ok("start");
        assert!(String::from_utf8_lossy(&plain.stderr).contains("will not restart"));
        ok("daemon enable");
        assert!(!run("daemon start").status.success());
        ok("daemon restart");
        let state = status();
        assert_eq!(state["running"], true);
        assert!(!state.to_string().contains("http"));
        let log = fs::read_to_string(state["log"].as_str().unwrap()).unwrap();
        assert!(!log.contains("#"));
        assert!(ok("start").stderr.is_empty());
        ok("process restart");
        assert_eq!(status()["running"], true);
        ok("stop");
        assert_eq!(status()["loaded"], false);
        assert_eq!(status()["configured"], true);
        ok("start");
        assert_eq!(status()["running"], true);
        assert!(!run("daemon disable").status.success());
        assert_eq!(status()["running"], true);
        ok("daemon stop");
        assert_eq!(status()["configured"], true);
        assert_eq!(status()["loaded"], false);
        ok("daemon start");
        assert_eq!(status()["running"], true);
        ok("daemon stop");
        ok("daemon disable");
        ok("daemon disable");
        assert_eq!(status()["configured"], false);
        assert!(!home.join("loaded").exists());
        assert!(String::from_utf8_lossy(&ok("status").stderr).contains("Warning"));
    }
}
