### Interface texts.

## Menu

# A button on the main screen.
# max: 12
menu-play = Play
    .tooltip = Start a new game
menu-quit = Quit
-game = Async Coop
about = { -game }, version { $version }

## Counts

hud-left = { $n ->
    [one] { $n } module left
   *[other] { $n } modules left
}
place = { NUMBER($n, type: "ordinal") ->
    [one] { $n }st
    [two] { $n }nd
    [few] { $n }rd
   *[other] { $n }th
}
jump-hint = { $input ->
    [touch] Swipe up
   *[keyboard] Press { KEY("jump") }
}
greeting = { $gender ->
    [female] { $count ->
        [one] She has one
       *[other] She has { $count }
    }
   *[other] They have { $count }
}
story =
    A long text, with "quotes", commas,
    and a second line.
reward = Get <gold>{ NUMBER($amount) }</gold> <icon coin/>
