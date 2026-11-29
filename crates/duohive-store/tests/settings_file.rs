use duohive_core::settings::{Settings, Theme};
use duohive_store::{load_settings, save_settings};

#[test]
fn missing_settings_file_gives_defaults() {
    let tmp = tempfile::tempdir().unwrap();
    let s = load_settings(&tmp.path().join("settings.toml")).unwrap();
    assert_eq!(s.quiet_after_minutes, 5);
    assert_eq!(s, Settings::default());
}

#[test]
fn settings_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("nested/settings.toml");
    let mut s = Settings {
        quiet_after_minutes: 7,
        theme: Theme::Light,
        your_name: Some("Duong".into()),
        ..Default::default()
    };
    s.keys.insert("quit".into(), "ctrl+q".into());
    s.alerts.finished = false;
    save_settings(&path, &s).unwrap();
    assert_eq!(load_settings(&path).unwrap(), s);
}

#[test]
fn invalid_settings_report_line_and_error() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.toml");
    std::fs::write(&path, "theme = \"dark\"\nquiet_after_mins = 3\n").unwrap();
    let err = load_settings(&path).unwrap_err();
    assert_eq!(err.line, Some(2));
    assert!(err.message.contains("quiet_after_mins"), "{}", err.message);
}

#[test]
fn save_leaves_no_temp_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.toml");
    save_settings(&path, &Settings::default()).unwrap();
    let names: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["settings.toml"]);
}

#[test]
fn keys_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.toml");
    let mut s = Settings::default();
    s.keys.insert("nope".into(), "x".into());
    s.keys.insert("zoom".into(), "ctrl+g".into());
    save_settings(&path, &s).unwrap();
    assert_eq!(load_settings(&path).unwrap(), s);
}

#[test]
fn a_legacy_org_layout_line_loads_and_is_not_written_back() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("settings.toml");
    std::fs::write(
        &path,
        "theme = \"dark\"\norg_layout = \"boxes\"\n\n[keys]\norg_layout = \"f8\"\nzoom = \"ctrl+g\"\n",
    )
    .unwrap();
    let mut s = load_settings(&path).unwrap();
    s.theme = Theme::Light;
    save_settings(&path, &s).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("org_layout"), "{text}");
    assert!(text.contains("theme = \"light\""), "{text}");
    assert!(
        text.contains("zoom = \"ctrl+g\""),
        "other bindings stay: {text}"
    );
}
