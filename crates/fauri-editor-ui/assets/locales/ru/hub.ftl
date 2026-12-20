## Languages: the button on the projects' page.

lang-en = English
lang-ru = Русский
lang-button = Язык: { $name }
lang-button-system = Язык: { $name } (системный)

## Projects (home).

home-hub-name = Fauri Hub
home-pick = Выберите проект. Его сцены, игра и инструменты — на его странице.
home-title = Проекты
home-line = Игры на этом компьютере
home-refresh = Обновить
home-get = Взять из Git...
home-new = Новая игра...
home-add = Добавить папку проекта...
home-unreadable = { $dir } (project.ron не читается)
home-problems = { $count ->
    [one] { $count } проблема
    [few] { $count } проблемы
    [many] { $count } проблем
   *[other] { $count } проблемы
}
home-remove = Убрать из списка
home-open = Открыть
home-empty = Проектов пока нет: создайте новую игру, возьмите из Git или добавьте папку с project.ron.

## The status line.

status-no-projects = Проектов пока нет: добавьте папку проекта
status-projects = { $count ->
    [one] { $count } проект
    [few] { $count } проекта
    [many] { $count } проектов
   *[other] { $count } проекта
}
status-projects-under = { $count ->
    [one] { $count } проект
    [few] { $count } проекта
    [many] { $count } проектов
   *[other] { $count } проекта
}, включая найденные в { $dir }

## Get from Git, New game.

get-making = Создаётся { $name }
get-getting = Загружается { $name }
get-into = В { $dir }
get-git = Взять проект из Git
get-git-line = Вставьте адрес репозитория. Папка проекта будет в { $dir }
get-address-hint = https://... (Ctrl+V — вставить)
get-download = Загрузить
get-new = Новая игра
get-new-line = Небольшая игра для начала: для этого компьютера и Quest. Введите её имя. Папка будет в { $dir }
get-create = Создать
get-another-folder = Другая папка...
get-close = Закрыть
get-not-made = Не удалось создать
get-not-downloaded = Не удалось загрузить
get-type-address = Сначала введите адрес репозитория: https://host/team/project.git
get-type-name = Сначала введите имя игры.

## A project's page: the sidebar and the heads of its sections.

page-back = < Все проекты
page-scenes = Сцены
page-scenes-line = Сделаны в Blender. «Открыть» показывает сцену в Blender и в редакторе рядом; сохранение в Blender её обновляет.
page-prefabs = Префабы
page-prefabs-line = Детали, из которых строятся сцены, сделанные в Blender: коллекция в отдельном файле.
page-run = Запуск
page-run-line = Играть, собрать, отправить на шлем: что умеет этот проект.
page-setup = Настройка
page-setup-line = Программы, с которыми работает хаб. Нужен Blender { $version }.
page-problems = Проблемы
page-problems-line = Что не получилось, с каким файлом и что сказал инструмент. Проблема уходит из списка, когда исправлена.
page-editor-alone = Редактор без открытого в Blender файла:
page-open-editor = Открыть редактор

## States shown on several pages.

state-waiting = в очереди
state-running = работает
state-ready = готово

## Scenes, Prefabs. $kind: scene or prefab.

sources-no-addons = В выбранном Blender ещё нет дополнений этого хаба.
sources-no-blender = Сцены и префабы делаются в Blender: выберите установленный или дайте хабу скачать свой.
sources-blender-not-set-up = Blender не настроен
sources-go-setup = К настройке
sources-name-hint = { $kind ->
    [scene] имя новой сцены
   *[prefab] имя нового префаба
}
sources-create = { $kind ->
    [scene] Создать сцену
   *[prefab] Создать префаб
}
sources-name-rule = буквы, цифры и _
sources-being-made = создаётся
sources-importing = импорт
sources-problem = проблема
sources-editor = Редактор
sources-open = Открыть
sources-empty = { $kind ->
    [scene] Сцен из Blender пока нет: введите имя выше и нажмите «Создать сцену».
   *[prefab] Префабов из Blender пока нет: введите имя выше и нажмите «Создать префаб».
}

## Run.

run-actions = Действия
run-own-window = своё окно
run-run = Запустить
run-no-actions = В проекте нет действий: добавьте `actions` в его project.ron (играть, собрать, отправить на устройство).
run-this-computer = Этот компьютер
run-build-line = { $name } в виде для выпуска (cargo build --release -p { $package }), в dist/ вместе с ресурсами: папка, которая запускается без Cargo.
run-building = Сборка игры
run-build = Собрать
run-build-and-run = Собрать и запустить
run-built = Собранная игра
run-open-folder = Открыть папку
run-play = Играть
run-after-import = После каждого импорта
run-after-import-line = Пока включено, действие запускается после каждого импорта сохранённого .blend.
run-devices = Устройства
devices-looking = Поиск...
devices-none = Ничего не подключено: подключите шлем и разрешите в нём отладку по USB.

## Setup.

setup-looking = Смотрим, что есть на компьютере
setup-looking-line = Установленные Blender и программы движка.
setup-programs = Программы движка
setup-searching = Ищем Blender на дисках
setup-searching-line = Найденные появятся в списке ниже.
setup-blender-in-use = Используемый Blender
setup-being-set-up = настраивается
setup-addons-missing = дополнения не настроены
setup-set-up-addons = Настроить дополнения
setup-needs = нужен { $version }
setup-none-chosen = Blender не выбран
setup-none-chosen-line = Выберите из списка ниже или дайте хабу скачать свой.
setup-not-set-up = не настроен
setup-on-machine = На этом компьютере
setup-addons-only = только дополнения
setup-use = Использовать
setup-none-found = Blender не найден: не установлен, нет в Steam, не распакован на диске на пару папок вглубь.
setup-search = Искать на дисках
setup-not-listed = Нет в списке?
setup-not-listed-line = Поищите на дисках ещё раз (если распаковали недавно) или укажите blender.exe сами. В него ставятся только дополнения.
setup-choose-file = Выбрать файл...
setup-own-blender = Свой Blender хаба
setup-own-blender-line = Blender { $version } (загрузка { $size }) в папке хаба со своими настройками: другие Blender не затрагиваются.
setup-download = Скачать и установить
setup-addons-note = Дополнения: Fauri Export (собственное, из этого хаба) и Skein (панель компонентов, 33 КБ, если его нет).
setup-compiler = Компилятор
setup-not-complete = не полностью
setup-rust-line = Rust { $version } ({ $size }) в папке хаба: в систему ничего не ставится. Нужен, чтобы запускать и собирать игру из кода.
setup-no-rust = Rust не установлен
setup-lacks = Чтобы собрать игру, не хватает: { $what }.

## Problems.

problems-none = Проблем нет: все исходники импортированы, все действия выполнены.
problems-whole-text = Полный текст каждой: `fauri status` в папке проекта.

## Updates of the hub.

update-you-have = У вас { $version }.{" "}
update-found-line = { $now }Загрузка { $size } МБ: только изменённое ({ $pieces }). Проекты и настройки не меняются.
update-available-card = Доступен Fauri Hub { $version }
update-available = Доступна { $version }
update-whats-new = Что нового
update-later = Позже
update-and-restart = Обновить и перезапустить
update-updating = Обновление до { $version }
update-keep-working = Можно работать, пока идёт загрузка.
update-in-place = { $version } установлена
update-restarting-line = Хаб перезапускается... (после текущей задачи, если она есть)
update-downloaded-card = Fauri Hub { $version } загружен
update-downloaded = { $version } загружена
update-downloaded-line = Запустится при следующем старте. Открытый редактор перезапустится сам.
update-restart-now = Перезапустить
update-failed = Обновить не удалось
update-failed-line = { $why } Ничего не изменено.
update-dismiss = Скрыть
update-try-again = Ещё раз
update-from-sources = Собран из исходников
update-check = Проверить обновления
update-checking = Проверка обновлений...
update-up-to-date = Последняя версия
update-check-again = Проверить снова
update-version = Fauri Hub { $version }

## Texts: the game's texts in each language.

page-texts = Тексты
page-texts-line = Тексты игры на каждом языке: найдите ключ, посмотрите, чего не хватает или что устарело, поправьте перевод. Запущенная игра сразу покажет сохранённый текст.
texts-none = В проекте пока нет текстов (assets/locales/locales.ron). Начните с команды:
texts-search-hint = Поиск: ключ, таблица или текст
texts-only-open = Только без перевода или устаревшие
texts-edit = Править
texts-save = Сохранить
texts-cancel = Отмена
texts-edit-hint = ключ = текст  (\n — новая строка)
texts-edit-help = Вся запись на Fluent в одну строку: \n — новая строка (формы plural и select пишутся как в файле). Enter или «Сохранить» записывает её; сломанное сообщение не записывается.
texts-source = Исходный текст
texts-now = Сейчас
texts-not-yet = (не переведено: начните с исходного текста)
texts-too-long = Запись слишком длинная для правки здесь: откройте её файл.
texts-translated = переведено
texts-missing = нет перевода
texts-stale = устарело
texts-same = как в исходнике
texts-nothing-found = Ни один ключ не подходит.
texts-more = Ещё { $count }: уточните поиск
texts-saved = сохранено; запущенная игра уже показывает
texts-stats = { $name } ({ $lang }): переведено { $translated }, нет перевода { $missing }, устарело { $stale } / ключей { $keys }
