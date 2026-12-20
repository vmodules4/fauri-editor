menu-play = Играть
    .tooltip = Начать новую игру
menu-quit = Выйти
-game = Async Coop
about = { -game }, версия { $version }
hud-left = { $n ->
    [one] Остался { $n } модуль
    [few] Осталось { $n } модуля
   *[many] Осталось { $n } модулей
}
place = { NUMBER($n, type: "ordinal") ->
   *[other] { $n }-й
}
jump-hint = { $input ->
    [touch] Проведите вверх
   *[keyboard] Нажмите { KEY("jump") }
}
greeting = { $gender ->
    [female] { $count ->
        [one] У неё один
       *[other] У неё { $count }
    }
   *[other] У них { $count }
}
story =
    Длинный текст, с «кавычками» и "прямыми", запятыми,
    и второй строкой.
reward = Получите <gold>{ NUMBER($amount) }</gold> <icon coin/>
