// Keys of the game's code; achievements are named at run time:
// loc-used: achievement-*
fn menu() {
    commands.spawn(Localized::new(loc!("menu-play")));
    commands.spawn(Localized::new(loc!("hud-left", modules = 3, health = 2)));
    commands.spawn(Localized::new(loc!("menu-play.tooltip")));
    commands.spawn(Localized::new(loc!("menu-quit")));
    let name = loc!(achievement);
}
