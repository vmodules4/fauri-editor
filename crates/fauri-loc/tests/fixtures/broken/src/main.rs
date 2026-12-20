// A game's code as `fauri loc` reads it. Keys of levels are built at run time:
// loc-used: level-*
fn spawn() {
    let play = loc!("menu-play");
    let left = loc!("hud-left", n = 3, health = player.health());
    let gone = loc!("no-such-key");
    let tip = Loc::new("menu-play.tooltip");
    let level = loc!(format!("level-{index}"));
    locale.add_function("NOTE", |_, _| Value::Raw(String::new()));
    let greet = loc!("greet");
    let count = Localized::new(loc!("count"));
    count.set("count", 2);
    // loc!("commented-out") is not a use.
}
