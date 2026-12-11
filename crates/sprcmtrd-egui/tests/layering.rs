//! The viewers use the core, not each other.

#[test]
fn does_not_depend_on_the_terminal_viewer() {
    let manifest = include_str!("../Cargo.toml");
    for line in manifest.lines() {
        let name = line.split(['=', '.', ' ']).next().unwrap_or_default();
        assert!(!["sprcmtrd", "ratatui", "crossterm"].contains(&name), "{line}");
    }
}
