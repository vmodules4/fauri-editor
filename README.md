# Fauri Editor

The tools around the [Fauri](https://github.com/vmodules4/fauri) engine: a hub that lists your
projects, a scene viewer that draws them the way the game does, a Blender add-on, and the `fauri`
command that ties them together. Scenes are made in Blender; the editor shows them and the
importer turns them into game files on every save.

**New here? Read the [guide](docs/guide.md) ([по-русски](docs/guide-ru.md)):** scenes, prefabs,
materials and shaders, step by step.

Made on Windows; Linux and macOS builds are experimental.

## Install

Download the archive for your system from [Releases](https://github.com/vmodules4/fauri-editor/releases),
unpack it anywhere and add the folder to `PATH`:

```
FauriHub-windows-x64.zip
FauriHub-linux-x64.tar.gz      experimental
FauriHub-macos-arm64.tar.gz    experimental
```

Inside:

```
fauri-hub       the hub
fauri-editor    the scene viewer
fauri           the command line
asset-import    the converter Blender output goes through
blender/        the add-on and scripts
THIRD-PARTY.txt the packages it is built from, with their licences
```

The hub looks for a newer release when it starts and offers it with an **Update** button; only
the pieces that changed are downloaded. `fauri update` does the same from the command line,
`fauri set updates auto` installs without asking, `off` stops the checks.

Only Windows is used day to day. On Linux and macOS the tools build, but the engine view inside
the Blender window is Windows only, and nobody has worked in them yet.

Or build it yourself (only Rust is needed, about ten minutes the first time):

```
git clone https://github.com/vmodules4/fauri-editor
cd fauri-editor
cargo hub                   # -> dist/Hub
```

In a fork you do not need a machine for that: **Actions > Build > Run workflow**, tick the
systems, and download the folders from the finished run. Give it a tag name and it publishes a
release as well.

Blender 5.2 or newer is needed. `fauri tools` shows what was found on the machine,
`fauri set blender <path to blender.exe>` picks one, `fauri tools install` downloads a private
copy (390 MB) that does not touch your own Blender. The hub's Setup page does the same with
buttons.

A game is built from its Rust code. If `cargo` is on your `PATH` the tools use it. If not,
`fauri tools install compiler` (or the Setup page) downloads a private Rust into the hub's own
folder: about 305 MB on Windows, where it also brings llvm-mingw so no Visual Studio is needed.
On Linux and macOS you still need the system's C compiler (`xcode-select --install` on a Mac).

## A new game

```
fauri new game my-game
cd my-game
cargo run
```

Then make a scene:

```
fauri new scene room --open
```

Blender opens `art/scenes/room.blend`. Save with Ctrl+S and `assets/scenes/room.bsn` is written.
To see it in the game, name it in `SCENE` at the top of `src/lib.rs`:
`const SCENE: Option<&str> = Some("scenes/room.bsn");`

To get the game as a folder you can run or hand to someone:

```
fauri desktop build --run       # -> dist/MyGame-windows-x64
```

It builds for the system you are on. The hub's Run page has the same as **Build** and
**Build and run**.

## The hub

```
fauri-hub
```

Start a game with **New game**, add one that is on the disk with **Add project folder**, or download
one with **Get from Git** (it uses the Git on your machine and its sign-in). A project page has Scenes and Prefabs (create,
open in Blender, open in the editor), Run (the actions from `project.ron`, the build for this
computer and the connected headsets), Setup (Blender, the compiler) and Problems (what failed and for which file).

Opening a scene puts the engine's view inside the Blender window, next to Blender's own. Selection
and camera are shared. Alt+F7 switches between Blender only, split, and engine view only.

Everything that takes time - a download, an import, a build, an update - shows the same progress
bar: what it is doing, how far it is and for how long.

The hub and the editor speak English and Russian: the system's language, or the one picked by the
**Language** button on the projects' page (kept for both), or `--lang <id>` for the hub and
`--ui-lang <id>` for the editor (its `--lang` is the game's texts). `qps-ploc` shows which words
are not yet translatable. Their tables are `crates/fauri-editor-ui/assets/locales/` (built into both
programs); check them with `fauri loc check crates/fauri-editor-ui/assets/locales --no-state`. A
`--drive` script presses a control by its key, in any language: `click @home-open`.

## The command line

Run these inside a game's folder, or pass `--game <folder>`.

```
fauri new game <folder> [--name "Title"]
fauri new scene|prefab <name> [--open]
fauri open <file.blend>              # in Blender, and in the editor if one is open
fauri import [<file.blend>]          # one file, or every source that changed (--force: all)
fauri status                         # running jobs and problems
fauri check                          # are the committed assets what the sources produce, the texts right? for CI
fauri run <action>                   # an action from project.ron
fauri actions
fauri desktop build [--run] | run     # the game for this computer, in dist/
fauri tools [install [compiler]]
fauri update [--check]                # a newer hub, only the pieces that changed
fauri set blender <blender.exe> | auto
```

Translated texts (`assets/locales/`; the folder is the project's, `.` by default):

```
fauri loc init [--lang en] [--name English]     # start: locales.ron and en/ui.ftl
fauri loc add <lang> --name "Русский"           # a language: its folder, a file per table
fauri loc check [--json] [--no-state]          # every check; exit 1 on errors (--no-state: for CI)
fauri loc stats [--json]                       # per language: translated, missing, stale, words left
fauri loc extract [--remove-unused] [--dry-run] [--json]   # keys of loc!() and scenes into the tables
fauri loc fonts [--write <folder>] [--as-written] [--json]   # letters per language (with upper/lower case and numbers), which no font draws
fauri loc mark <lang> [--key <key>]...         # a stale translation is still right
fauri loc export --to csv|xliff [--out <file or folder>] [--lang <id>]...   # tables for translators
fauri loc import <file.csv|.xlf> [--lang <id>]... [--dry-run] [--source] [--clear-empty]
fauri loc pull [--lang <id>]... [--dry-run]    # import the sheet named by `sheet:` in locales.ron
fauri loc convert <file.json|file.txt> --out <file.ftl>   # older texts ({{name}} JSON, key<TAB>text)
fauri loc pack <lang> --key <secret-key-file> [--out <dir>] [--version <n>]   # one language as a signed content pack
fauri loc app-name [--ios <folder>]           # the app's name per language; --ios writes <lang>.lproj/InfoPlist.strings
```

`fauri loc pack` builds the pack `lang-<lang>` (that language's tables, its `assets` and the fonts only it uses, into
`packs/lang-<lang>` by default), signed with the secret key file the engine's `pack keygen` made - the same one `pack build --key` takes.

Errors (exit 1, and a problem in the hub) break or lose text on screen: a file that does not
parse, a duplicate key, a message and a term of one name (Fluent keeps one), broken markup, an unknown function, value or reference, a missing plural
form, a text over its `# max: N`, a letter no font draws, a key code or a scene uses that no table
has, a table or file of a language that `locales.ron` lists and the disk lacks, or the reverse.
Warnings are work left: a text not translated or stale, the same as the source, `TODO` left by
`extract`, a scene label with its own text (no `Localized`, or an empty key), a value no `loc!` passes, a letter only its capital
form lacks in the fonts (`TextCase::Upper`). `fauri check` includes these errors.

A label that keeps its own text on purpose (a logo, a version) is marked in the scene file:
`// loc-raw` among the entity's components, `// loc-raw: Menu/Version` (a path of names)
anywhere in the file, or `// loc-raw: *` for the whole file. A game without
`assets/locales/locales.ron` gets no such warnings.

The application's name per language is the message `app-name` (plain text, no values) in the
tables; a language without it takes its fallback's (`pt-BR` → `pt`), then the source text.
`fauri loc app-name --ios <folder>` writes `<lang>.lproj/InfoPlist.strings`
(`CFBundleDisplayName`, `CFBundleName`) and `Info.plist.part` (`CFBundleLocalizations`) to copy
into the iOS app; the iOS build plugin does not do it by itself yet. A game whose
`AndroidManifest.xml` activity lacks `locale` and `layoutDirection` in `android:configChanges`
gets a warning (a system language change would restart it); the manifest is never rewritten.

`locales/<lang>/.state.ron` (keep it in git) remembers which source text each translation was
made from, so `check` can say when the source changed after it. `check`, `extract`, `add`,
`mark` and `import` write it; the hub never does.

A CSV table has the columns `table, key, comment, max`, the source language, then the
translations; a plural message has a row per form (`hud-left [few]`), and `—` marks a form a
language does not have. A cell holds Fluent text (`{ $n } left`). `import` writes only messages
that changed, keeps comments and order, and names each problem by row and column; an empty cell
removes nothing unless `--clear-empty`. `pull` reads a Google sheet published to the web as
CSV; to fill the sheet, paste in what `export --to csv` writes. Keys built at run time are marked used with a comment
`// loc-used: level-* boss-intro` (in code, a scene or a table). Fonts the game builds into its
code are named in `locales.ron`: `built_in: { "body": ["fonts/my-font.ttf"] }`.

In the editor a game with `locales.ron` draws its labels by key, as the game does (fit, case,
the fonts of `locales.ron` and its `built_in` ones). **Text** in the toolbar picks the language
shown, `qps-ploc` and `qps-keys` too; nothing saves it (`--lang <id>` starts in one). A label's
`Localized` shows in the Inspector as its key, the text in that language, and what is wrong
(no such key, not translated). A click on the key opens a picker that searches keys, tables and
texts; `new-key = Text` (or a key no table has) adds it to the source language's table. The key
picked goes into a scene written by hand, or to Blender for a scene made there (save it in
Blender). A label inside a prefab's instance gets its key in the prefab's file. An `.ftl`
changed on disk shows at once.

In Blender a label (an object with `Label3d`, or a text object) has **Key** in the Engine
panel, with the same search and the text in the source language; the export writes
`Localized { key: "…" }` beside the label, and `import_bsn.py` brings it back. A text object
with a key shows that text; its letters are not exported (the label draws its own).

For a headset:

```
fauri devices
fauri android build [--fast] [--install]   # the APK, signed with a debug key
fauri android push [--restart]             # changed assets to the installed app, no APK
fauri android bench --seconds 30           # GPU time per frame
```

`android build` needs `rustup target add aarch64-linux-android`, the Android SDK, NDK and a JDK
(`ANDROID_HOME`, `ANDROID_NDK_HOME`, `JAVA_HOME`, or a Unity install with Android support).
When the game's texts have `app-name`, the APK gets `res/values/strings.xml` and
`res/values-<qualifier>/strings.xml` per language (`ru`, `pt-rBR`, `b+sr+Latn`) with `app_name`,
and the manifest's `android:label` becomes `@string/app_name`; without it the label stays.

A command `fauri` does not know runs the program `fauri-<command>` beside it or on the PATH, with
the same arguments. Plugins add their commands this way; `project.ron` sections the editor does
not know are skipped, so a plugin keeps its settings there too.

## project.ron

One file in the game's root tells the tools what the project is. The template writes this:

```ron
(
    name: "My Game",
    engine: Some("0.3"),
    folders: ["scenes", "prefabs", "materials", "shaders"],
    actions: [
        (name: "Play", program: "cargo", args: ["run"], detached: true),
    ],
    devices: true,
    desktop: Some((package: "my-game")),
    android: [ ( name: "quest", workspace: "quest/Cargo.toml", package: "my-game-quest", ... ) ],
)
```

All fields are described in `crates/fauri-editor-api/src/project.rs`.

## Your own components in Blender

The add-on offers the component types listed in the game's `registry.json`. A new game gets the
engine's types. To add your own, make a small binary that registers them and runs the editor:

```rust
fn main() -> bevy::app::AppExit {
    fauri_editor::run(|app| {
        app.add_plugins(my_game::TypesPlugin);
    })
}
```

Name its package in `project.ron` (`types: Some("my-game-editor")`). `fauri check` writes
`registry.json` from it. The same closure is where you add your own panels or tools to the editor.

## Working on the editor

```
cargo test                    # also checks that the editor depends on the engine and on no game
```

A release is the `VERSION` file and a tag of the same name (`0.3.7` and `v0.3.7`): the tag builds
the three systems and publishes them. The crates carry no release version, so a program whose
code did not change comes out the same and a hub does not download it again.

Longer notes, in Russian for now: `docs/notes-ru.md`.

## Licence

MIT, see `LICENSE`.
