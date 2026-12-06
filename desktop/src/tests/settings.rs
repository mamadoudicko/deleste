use crate::settings::{path, Settings};
use deleste_core::watch::WatchState;
use std::fs;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deleste-settings-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("mkdir");
    dir
}

#[test]
fn a_first_launch_deletes_permanently_and_does_not_watch() {
    let dir = dir("first");
    let settings = Settings::load(&dir);
    assert!(settings.permanent);
    assert!(!settings.watch);
    assert_eq!(settings.floor_bytes, None);
}

#[test]
fn choices_are_remembered() {
    let dir = dir("remembered");
    let chosen = Settings {
        watch: true,
        floor_bytes: Some(30_000_000_000),
        permanent: false,
        state: WatchState::default(),
    };
    chosen.save(&dir);
    assert_eq!(Settings::load(&dir), chosen);
}

#[test]
fn a_file_from_an_older_version_keeps_its_choices_and_gains_the_new_default() {
    let dir = dir("older");
    fs::write(path(&dir), br#"{"watch":true,"floor_bytes":20000000000}"#).expect("write");
    let settings = Settings::load(&dir);
    assert!(settings.watch);
    assert_eq!(settings.floor_bytes, Some(20_000_000_000));
    assert!(settings.permanent);
}

#[test]
fn a_damaged_file_gives_the_defaults() {
    let dir = dir("damaged");
    fs::write(path(&dir), b"{not json").expect("write");
    assert_eq!(Settings::load(&dir), Settings::default());
}
