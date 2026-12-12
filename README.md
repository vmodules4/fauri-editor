# editor

Редактор сцен и хаб проектов. Отдельный Cargo workspace: зависит только от движка (`../engine`) и
не знает ни одной игры — это проверяет `engine/tools/check-deps.ps1`.

```
editor/
  Cargo.toml              workspace редактора
  crates/eng-editor-api   интерфейс для игр: project.ron, Viewpoint, переключатели тулбара, Selected
  crates/eng-editor       сам редактор: Hierarchy, Project, Inspector, выбор с обводкой, камера, перезагрузка файлов
  app/                    eng-editor-app (бинарник eng-editor): редактор на любой проект без кода игры
  hub/                    eng-hub: список проектов, запуск нужного редактора
```

Кто от чего зависит:

| Пакет | Зависит от |
|---|---|
| `eng-editor-api` | Bevy, serde, ron — без окна и панелей |
| `eng-editor` | движок, `eng-editor-api` |
| `eng-editor-app` | `eng-editor` |
| `eng-hub` | `eng-editor-api` (редактор не линкует) |
| крейты игры | движок и, если нужно, `eng-editor-api` |
| пакет «редактор игры» | игра, `eng-editor-api`, `eng-editor` (вызывает `eng_editor::run`) |

Сборка идёт в общий `target/` репозитория (корневой `.cargo/config.toml`). Версия Bevy должна
совпадать с версией движка: её задаёт `engine/Cargo.toml`.

## Хаб и редактор

```
cargo run --manifest-path editor/Cargo.toml -p eng-hub
```

Хаб находит проекты — папки с `project.ron` (`eng_editor_api::project`) — в репозитории и
держит добавленные вручную (`%LOCALAPPDATA%\eng-hub\projects.ron`). Open запускает
`cargo run -p <editor> -- --project <папка>` в workspace проекта: `editor` из `project.ron`
(пакет игры, который вызывает `eng_editor::run` со своими компонентами и материалами), иначе
общий `eng-editor-app` (бинарник `eng-editor`) из workspace хаба. Общий редактор открывает любой проект
без кода игры: её компоненты показываются в Inspector как в файле
(`eng_scene::UnknownComponents`), не применяясь.

Окно редактора: сверху тулбар (виды 1–9, переключатели, рендерер F9, статус); слева Hierarchy
над Project; справа Inspector (Transform и компоненты с полями, пути ассетов); клик во вьюпорте
выбирает меш и обводит выбранное (`EdgeOutline`). Камера: ПКМ — поворот, WASD/QE, колесо;
F — кадрировать выбранное. Файлы сцен, префабов, материалов и текстур перезагружаются сами.

Материалы (папка `materials` в `project.ron`) открываются на шаре: файл материала называет свой
тип в первой строке (`// jackdaw asset <тип>`), редактор собирает сцену из одного объекта с этим
материалом, а Inspector показывает поля самого материала (раздел `Material: <тип>`). Тип игры,
которого редактор не знает (общий редактор без пакета игры), оставляет шар без материала и
пишет об этом в статусе.
Для снимков без человека: `--open`, `--view <n>`, `--switch <имя>`, `--select <путь/имён>`,
`--camera` и флаги оболочки `--screenshot`, `--exit-after`, `--background`.
