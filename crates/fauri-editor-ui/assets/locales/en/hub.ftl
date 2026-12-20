## Languages: the button on the projects' page.

lang-en = English
lang-ru = Русский
lang-button = Language: { $name }
lang-button-system = Language: { $name } (system)

## Projects (home).

home-hub-name = Fauri Hub
home-pick = Pick a project to work on. Its scenes, the game and the tools are on its page.
home-title = Projects
home-line = The games on this machine
home-refresh = Refresh
home-get = Get from Git...
home-new = New game...
home-add = Add project folder...
home-unreadable = { $dir } (project.ron cannot be read)
home-problems = { $count ->
    [one] { $count } problem
   *[other] { $count } problems
}
home-remove = Remove from list
home-open = Open
home-empty = No projects yet: make a new game, get one from Git, or add a folder that has a project.ron.

## The status line.

status-no-projects = No projects yet: add a project folder
status-projects = { $count ->
    [one] { $count } project
   *[other] { $count } projects
}
status-projects-under = { $count ->
    [one] { $count } project
   *[other] { $count } projects
}, with the ones under { $dir }

## Get from Git, New game.

get-making = Making { $name }
get-getting = Getting { $name }
get-into = Into { $dir }
get-git = Get a project from Git
get-git-line = Paste its repository's address. Its folder goes into { $dir }
get-address-hint = https://... (Ctrl+V pastes)
get-download = Download
get-new = New game
get-new-line = A small game to start from, for this computer and a Quest. Type its name. Its folder goes into { $dir }
get-create = Create
get-another-folder = Another folder...
get-close = Close
get-not-made = It was not made
get-not-downloaded = It was not downloaded
get-type-address = Type the repository's address first: https://host/team/project.git
get-type-name = Type the game's name first.

## A project's page: the sidebar and the heads of its sections.

page-back = < All projects
page-scenes = Scenes
page-scenes-line = Made in Blender. Open shows a scene in Blender and in the editor side by side; saving in Blender updates it.
page-prefabs = Prefabs
page-prefabs-line = Things scenes are built of, made in Blender: a collection in its own file.
page-run = Run
page-run-line = Play the game, build it, send it to a headset: what this project can do.
page-setup = Setup
page-setup-line = The programs the hub works with. Blender must be { $version }.
page-problems = Problems
page-problems-line = What failed, for which file, and what the tool said. A problem leaves the list when it is fixed.
page-editor-alone = The editor alone, with no file open in Blender:
page-open-editor = Open editor

## States shown on several pages.

state-waiting = waiting
state-running = running
state-ready = ready

## Scenes, Prefabs. $kind: scene or prefab.

sources-no-addons = The Blender in use has no add-ons of this hub yet.
sources-no-blender = Scenes and prefabs are made in Blender: choose one this machine has, or let the hub download its own.
sources-blender-not-set-up = Blender is not set up
sources-go-setup = Go to Setup
sources-name-hint = { $kind ->
    [scene] type the new scene's name
   *[prefab] type the new prefab's name
}
sources-create = { $kind ->
    [scene] Create scene
   *[prefab] Create prefab
}
sources-name-rule = letters, digits and _
sources-being-made = being made
sources-importing = importing
sources-problem = problem
sources-editor = Editor
sources-open = Open
sources-empty = { $kind ->
    [scene] No scenes made in Blender yet: type a name above and press Create scene.
   *[prefab] No prefabs made in Blender yet: type a name above and press Create prefab.
}

## Run.

run-actions = Actions
run-own-window = own window
run-run = Run
run-no-actions = This project names no actions: add `actions` to its project.ron (play, build, send to a device).
run-this-computer = This computer
run-build-line = { $name } as it ships (cargo build --release -p { $package }), in dist/ with its assets: a folder that runs without Cargo.
run-building = Building the game
run-build = Build
run-build-and-run = Build and run
run-built = Built game
run-open-folder = Open folder
run-play = Play
run-after-import = After each import
run-after-import-line = While this is on, the action runs every time a saved .blend is imported.
run-devices = Devices
devices-looking = Looking...
devices-none = None connected: plug the headset in and allow USB debugging in it.

## Setup.

setup-looking = Looking at what this machine has
setup-looking-line = The Blenders installed and the engine's programs.
setup-programs = The engine's programs
setup-searching = Searching the disks for Blender
setup-searching-line = They are added to the list below.
setup-blender-in-use = Blender in use
setup-being-set-up = being set up
setup-addons-missing = add-ons not set up
setup-set-up-addons = Set up add-ons
setup-needs = needs { $version }
setup-none-chosen = No Blender is chosen
setup-none-chosen-line = Take one from the list below, or let the hub download its own.
setup-not-set-up = not set up
setup-on-machine = On this machine
setup-addons-only = add-ons only
setup-use = Use this one
setup-none-found = No Blender found: not installed, not in Steam, not unpacked a few folders deep on a disk.
setup-search = Search disks
setup-not-listed = Not in the list?
setup-not-listed-line = Search the disks again (a copy unpacked since), or pick its blender.exe yourself. Only the add-ons go into it.
setup-choose-file = Choose file...
setup-own-blender = The hub's own Blender
setup-own-blender-line = Blender { $version } ({ $size } download), kept in the hub's own folder with its own settings: no other Blender is touched.
setup-download = Download and install
setup-addons-note = The add-ons: Fauri Export (the engine's own, from this hub) and Skein (the components panel, 33 KB download when missing).
setup-compiler = Compiler
setup-not-complete = not complete
setup-rust-line = Rust { $version } ({ $size }), kept in the hub's own folder: nothing is put into the system. Needed to play and build a game from its code.
setup-no-rust = No Rust on this machine
setup-lacks = Before a game can be built: { $what }.

## Problems.

problems-none = No problems: every source is imported and every action ran.
problems-whole-text = The whole text of each: `fauri status` in the project folder.

## Updates of the hub.

update-you-have = You have { $version }.{" "}
update-found-line = { $now }{ $size } MB to download: only what changed ({ $pieces }). Projects and settings stay as they are.
update-available-card = Fauri Hub { $version } is available
update-available = { $version } is available
update-whats-new = What's new
update-later = Later
update-and-restart = Update and restart
update-updating = Updating to { $version }
update-keep-working = You can keep working while it downloads.
update-in-place = { $version } is in place
update-restarting-line = Starting the hub again... (after the job that is running, if one is)
update-downloaded-card = Fauri Hub { $version } is downloaded
update-downloaded = { $version } is downloaded
update-downloaded-line = It starts with the next launch. An open editor starts again by itself.
update-restart-now = Restart now
update-failed = The update did not work
update-failed-line = { $why } Nothing was changed.
update-dismiss = Dismiss
update-try-again = Try again
update-from-sources = Built from the sources
update-check = Check for updates
update-checking = Checking for updates...
update-up-to-date = Up to date
update-check-again = Check again
update-version = Fauri Hub { $version }

## Texts: the game's texts in each language.

page-texts = Texts
page-texts-line = The game's texts in each language: find a key, see what is missing or stale, fix a translation. A running game shows a saved text at once.
texts-none = This project has no texts yet (assets/locales/locales.ron). Start them with:
texts-search-hint = Search: key, table or text
texts-only-open = Only missing or stale
texts-edit = Edit
texts-save = Save
texts-cancel = Cancel
texts-edit-hint = key = text  (\n starts a new line)
texts-edit-help = The whole entry in Fluent, on one line: \n starts a new line (plural and select forms are written as they are in the file). Enter or Save writes it; a broken message is not written.
texts-source = Source text
texts-now = Now
texts-not-yet = (not translated: the source text is the start)
texts-too-long = This entry is too long to edit here: open its file.
texts-translated = translated
texts-missing = missing
texts-stale = stale
texts-same = same as source
texts-nothing-found = No key matches.
texts-more = { $count } more: narrow the search
texts-saved = saved; a running game shows it now
texts-stats = { $name } ({ $lang }): { $translated } translated, { $missing } missing, { $stale } stale / { $keys } keys
