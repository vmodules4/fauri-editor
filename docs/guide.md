# Guide

How to work with the hub and the editor: projects, scenes, prefabs, materials, shaders.
[По-русски](guide-ru.md)

1. [How it fits together](#how-it-fits-together)
2. [First start](#first-start)
3. [The hub](#the-hub)
4. [Scenes](#scenes)
5. [Prefabs](#prefabs)
6. [The editor](#the-editor)
7. [Materials](#materials)
8. [Shaders](#shaders)
9. [Languages](#languages)
10. [Run and build the game](#run-and-build-the-game)
11. [When something is wrong](#when-something-is-wrong)
12. [Keys](#keys)

## How it fits together

| Program | What you do in it |
|---|---|
| **Hub** (`fauri-hub`) | Pick a project, open its scenes, build and run the game, install Blender and Rust |
| **Blender** | Make everything: move objects, change materials, place prefabs |
| **Editor** (`fauri-editor`) | Look at the result the way the game draws it. It does not move objects or change values |

You edit in Blender and press **Ctrl+S**. The file is imported and the editor shows the change a
moment later. You do not export or build anything.

A game's folder:

```
my-game/
  project.ron          what the project is called, what its buttons do
  art/scenes/          your scenes, .blend files          <- you edit these
  art/prefabs/         your prefabs, .blend files         <- you edit these
  assets/scenes/       scenes for the game, .bsn          <- made by the import
  assets/prefabs/      prefabs for the game, .bsn         <- made by the import
  assets/materials/    materials                          <- made by the import, and your own
  assets/shaders/      shaders, .wgsl                     <- you write these
```

Do not edit a file the import made: the next save in Blender overwrites it.

## First start

1. Download the archive from [Releases](https://github.com/vmodules4/fauri-editor/releases),
   unpack it anywhere and start `fauri-hub`. There is nothing to install. The archive is
   `FauriHub-windows-x64.zip` for Windows, `FauriHub-linux-x64.tar.gz` for Linux and
   `FauriHub-macos-arm64.tar.gz` for macOS. The hub downloads the other files in the list itself
   when it updates.
2. Get a project:
   * **Add project folder...** for one that is already on your disk;
   * **Get from Git...** to download one. Paste the repository's address and press **Download**.
     Git must be installed;
   * **New game...** to start one. Type its name and press **Create**.
3. Press **Open** on the project and go to **Setup**. An orange `!` beside it means Blender is
   not ready yet.

![The Setup page](images/hub-setup.png)

**Blender.** Version 5.2 or newer is needed. Choose one way:

* your Blender is in the list: press **Use this one**. Only two add-ons are put into it, your
  settings stay as they are;
* it is not in the list: press **Search disks**, or **Choose file...** and point to `blender.exe`;
* you have none: press **Download and install** (Windows). You get a separate copy, about 390 MB.

When it says **ready** beside Blender, you can work.

**Compiler.** Needed only to play and build the game. If you only make scenes, skip it.

* you have Rust: the hub finds it and says **ready**. If you installed Rust while the hub was open,
  start the hub again;
* you have none: press **Download and install**. It downloads about 305 MB and takes 1.4 GB on the
  disk. The compiler stays in the hub's folder, nothing changes in the system.

**A new game** is a small game that already runs: on this computer and on a Quest. The same from a
terminal in the hub's folder: `fauri new game D:\Games\my-game`.

## The hub

| Page | What is there |
|---|---|
| **Scenes** | Every scene. Create, open |
| **Prefabs** | The same for prefabs |
| **Run** | Play the game, build it, send it to a headset |
| **Setup** | Blender and the compiler |
| **Texts** | The game's texts in each language: missing, stale, edit and save |
| **Problems** | What failed, in which file, and why |

**Texts.** Pick a language: each key shows its source text, its text in that language and its
state (translated, missing, stale, same as source); search by key, table or text, or show only
the missing and stale ones. **Edit** opens the whole entry as Fluent text on one line (`\n`
starts a new line, plural forms are written as in the file). **Save** checks it first (syntax,
an unknown `$value`, markup, plural forms): a broken entry is shown and not written. A saved
entry goes into its `.ftl` with its comments kept and is no longer stale. A running game
shows it at once: it re-reads a changed table by itself. A project without
`assets/locales/locales.ron` starts its texts with `fauri loc init`. More in
[Languages](#languages).

Anything that takes time shows a progress bar with what it is doing, the percentage and the time.
The line at the bottom shows the same from any page.

**Updates.** The hub looks for a new version when it starts and offers **Update and restart**. You
can also press **Check for updates** at the bottom left. Only the parts that changed are
downloaded. A hub built from the sources does not update itself.

**Keep the hub open while you work.** It does the importing and connects Blender with the editor.

## Scenes

![The Scenes page](images/hub-scenes.png)

**Create a scene.** On the Scenes page type a name (small Latin letters, digits and `_`, not a
digit first) and press **Create scene** or Enter. You get a floor, a cube and a lamp, and the
scene opens.

**Open a scene.** Two buttons:

* **Open** starts Blender, with the engine's view inside its window;
* **Editor** starts the editor alone, to have a look.

![Blender on the left, the engine's view on the right](images/blender.png)

On the left is Blender. On the right is the same scene as the game draws it. Selection and camera
are shared: pick an object on one side and it is selected on the other.

**Alt+F7** switches the layout: Blender only, both, the engine's view only.

The view inside Blender works on Windows. On Linux and macOS the editor is a window of its own
beside Blender.

**Change it.** Move objects, add your own, change materials. Then **Ctrl+S**.

**Give a new object a material at once.** Select the object, open the **Material** tab of the
Properties editor and press **New**. A file with an object that has none is not imported: Blender
shows "a mesh without a material" with the object's name, and the game keeps the scene as it was.
The same goes for prefabs.

### What gets into the game

| In Blender | In the game |
|---|---|
| Objects, their parents, position, rotation, scale | The same |
| Point and spot lights | The same. Watts in Blender are lumens in the game, so tens of watts are enough. The reach of a lamp is its **Custom Distance** |
| The object `RenderSettings` | The scene's ambient light and sky |
| Materials | See [Materials](#materials) |
| Components in **Skein Bevy Panel** | Components on the entity |

### Components

A component is data the game's code reads: "this can be grabbed", "this is a collider".

1. Select the object.
2. In the Properties editor, **Object** tab, find **Skein Bevy Panel**.
3. Pick a type in **type** and press **Insert Component Data (Object)**.
4. Fill in the values and save.

The list comes from `registry.json` in the game's folder. Your programmer adds the game's own
types to it.

### The Engine panel

In the 3D view press **N** and open the **Engine** tab.

* **Export on save**: keep it on, or Ctrl+S will not update the game.
* **Linked with the editor**: Blender and the editor hear each other. If it says "No hub open",
  start the hub.
* **Export to Engine**: import now, without saving by Ctrl+S.
* **Game Look**: show the file in Blender with the game's light and colours again.
* **Blender / Split / View**: the same as Alt+F7.
* **Text** (a label selected: an object with `Label3d`, or a text object): **Key** is the label's
  text key, with a search over the game's texts; under it the text. A text object shows the text
  in the viewport; in the game the label draws it, the object's own letters are not exported.

## Prefabs

A prefab is a thing you place many times: a lamp, a chair, a door. Change the prefab and every
copy changes, in every scene.

**Create.** Prefabs page, type a name, **Create prefab**. In Blender the prefab is a collection
with the same name as the file. Keep all its objects in that collection.

**Place it in a scene:**

1. Open the scene in Blender.
2. **File > Link...**
3. Choose `art/prefabs/<name>.blend`, then **Collection**, then `<name>`.
4. Move it where you want. Repeat, or duplicate it with **Alt+D**.
5. **Ctrl+S**.

Use **Link**, not Append. Append makes a separate copy that no longer follows the prefab.

**Change it.** Open the prefab from the Prefabs page, edit, save. All scenes are updated.

You can give each copy its own position, rotation, scale and components. You cannot change what is
inside one copy. For that make another prefab.

In the editor, select something inside a copy and press **Enter**: Blender opens the prefab's file.

## The editor

![A scene in the editor](images/editor-scene.png)

* **Hierarchy**, top left: the objects of the open file. Click to select, `+` and `-` fold.
* **Project**, bottom left: scenes, prefabs, materials and shaders. Click to open.
* **Inspector**, right: what the selected object is made of. Read only, except a label's text
  key (below).
* **Toolbar**, top: switches and buttons, each with its key. A blue one is on.

Click an object in the view to select it.

**Fly:** hold the right mouse button and use WASD, Q and E for down and up. Shift is faster, Ctrl
slower. The wheel moves forward and back. **F** brings the selected object into view.

| Button | What it does |
|---|---|
| **Studio light [L]** | An extra light, for files that have none (prefabs, materials) |
| **Quest look [K]** | Light as on a Quest headset: no shadows, at most 8 point lights |
| **Camera link [V]** | The camera follows Blender's and the other way round |
| **Renderer [F9]** | Bevy's renderer or the native one, which the headset uses |
| **Rebuild [F5]** | Builds the editor again after a change in code. Needs the sources and Rust |
| **Blender [Enter]** | Shows the selected object in Blender |

When the editor is inside Blender the side panels are hidden. **Tab** shows them.

### Texts

A game with translated texts (`assets/locales/`) shows its labels as the game does.

* **Text en ru qps-ploc qps-keys** in the toolbar: the language the labels are shown in.
  `qps-ploc` makes every text longer, with accents; `qps-keys` shows the keys. Nothing is saved.
* Select a label. The Inspector shows its **key** and the text in that language, or what is
  wrong: no such key, not translated yet. A label with its own text says so.
* Click the key: type to search keys and texts, click one to give it to the label. To make a new
  key type `menu-start = Start` and press **Add** (or Enter): it goes to the game's table.
* A scene made in Blender gets the key in Blender: save it there. A label inside a prefab copy
  gets its key in the prefab.
* Change an `.ftl` file and the labels change at once.

How texts are written and checked: [Languages](#languages).

## Materials

There are four ways to make one. Start from the top and go down only when you need more.

| You need | Way |
|---|---|
| An ordinary surface: colour, texture, metal, glow | [Principled BSDF](#1-an-ordinary-material) |
| A glow, scrolling, flicker, without code | [Blender nodes](#2-a-material-from-nodes) |
| Your own shader, values set in Blender | [A shader component](#3-your-own-shader-values-in-blender) |
| Your own shader, one material for many objects | [A material file](#4-a-material-file) |

In the editor click a material in **Project** and it is shown on a ball, with all its values in
the Inspector.

![A material in the editor](images/editor-material.png)

### 1. An ordinary material

Use **Principled BSDF**, as always in Blender. What the game takes:

* base colour and its texture;
* metallic and roughness, as numbers;
* emission: colour, strength, texture;
* a normal map: an Image Texture (Non-Color) through a Normal Map node into Normal, at strength 1;
* vertex colours: a Color Attribute node into Base Color;
* alpha: blended or clipped;
* backface culling.

What it does not take: roughness maps, ambient occlusion maps, and other nodes before the
Principled BSDF. Bake those into the colour texture.

### Fog and the finished picture

Both are components on any one object of the scene (the Skein panel), and Blender's own view
follows them when you save.

* **SceneFog**: a colour, a falloff and a density (or a start and an end). Blender mixes it in
  with its compositor, by the same formulas as the game, and like the game leaves the backdrop
  clear. Towards the edges of a wide view Blender shows slightly less fog than the game.
* **ScenePost**: the tone curve (Standard, Filmic and AgX are Blender's own View Transforms),
  exposure in stops, bloom, and FXAA. Blender shows bloom with its compositor, close to the
  game's but not the same blur. A headset and the `--native` renderer draw none of ScenePost:
  they draw straight to the screen.

### 2. A material from nodes

If the surface is **not** a Principled BSDF, the import turns the nodes into a shader. What you
see in Material Preview is what the game draws.

A simple glow: delete the Principled BSDF, add **Emission**, connect it to Material Output.

* **Values you can tune later** are separate **RGB** and **Value** nodes. Name the node (F2): that
  is the parameter's name in the game.
* **See-through:** **Mix Shader** with **Transparent BSDF**.
* **Light added on top**, like a flame: **Add Shader** with **Transparent BSDF**.
* **Movement:** **Add > Group > Engine Time** gives seconds. Multiply it and put it into the
  Location of **Mapping**. In Blender it moves while the timeline plays.
* **Always facing the camera:** the group **Engine Billboard**, last before Material Output.

Nodes you can use:

| | |
|---|---|
| Surface | Emission, Diffuse BSDF, Transparent BSDF, Mix Shader, Add Shader |
| Texture | Image Texture, up to four different images |
| Coordinates | Texture Coordinate (UV), UV Map, Mapping (move and scale, no rotation) |
| Maths | Math, Clamp, Map Range, Vector Math, Separate XYZ, Combine XYZ |
| Colour | Mix, Color Ramp with two colours, Separate Color, Combine Color |
| Data | Value, RGB, Geometry (Position, Normal), Object Info (Location), Camera Data (View Z Depth) |
| Rim | Fresnel, Layer Weight (Fresnel and Facing): a light at the edges of a surface |

A material from nodes takes the scene's fog by itself.

Noise, Voronoi and other procedural textures do not work: bake them into an image. Your own node
groups do not work either: ungroup them. Images must be files in the game's folder, not packed
into the `.blend`.

If a node cannot be used, the hub's **Problems** page names the material and the node.

### 3. Your own shader, values in Blender

First the shader itself must exist: see [Shaders](#shaders). Then:

1. Open the project in the editor (close it first if it is open). When it starts, it adds new
   shaders to `registry.json`. (If the project
   has its own types package, your programmer runs that instead.)
2. Open the `.blend` again, so Blender reads the new list.
3. Select the object. Properties editor, **Material** tab, **Skein Bevy Panel**.
4. In **type** pick `shader::<name of the file>`, for example `shader::stripes`, and press
   **Insert Component Data (Material)**.
5. Set the shader's values, textures (a path such as `textures/noise.png`) and:
   * **blend**: `Opaque` for solid things, `Mask` for cut-outs, `Blend` for see-through, `Add` for
     light;
   * **depth_write**: turn it **on** for solid things. It is off at first, and without it objects
     behind can show through;
   * **cull**: `Back` hides the inner side, `None` shows both.
6. **Ctrl+S**.

Blender cannot draw such a shader and shows a plain colour. Look at the engine's view.

### 4. A material file

A material is a small text file. Save this as `assets/materials/stripes.bsn`:

```
// jackdaw asset fauri_material::ShaderMaterial
#stripes
fauri_material::ShaderMaterial {
    shader: "shaders/stripes.wgsl",
    params: map[
        ("color_a", [0.9, 0.3, 0.2, 1.0]),
        ("color_b", [0.95, 0.9, 0.8, 1.0]),
        ("count", [8.0]),
        ("speed", [0.2]),
    ],
}
```

The first line must be there as it is. Other fields, when you need them:

| Field | Values | If left out |
|---|---|---|
| `blend` | `Opaque`, `Mask`, `Blend`, `Add` | `Opaque` |
| `cull` | `Back`, `Front`, `None` | `Back` |
| `depth_write` | `true`, `false` | `true` |
| `order` | a number, larger is drawn later (see-through only) | `0.0` |
| `texture0` ... `texture3` | `"textures/noise.png"` | none |

To put it on an object in Blender:

1. Give the object a material, with any name.
2. **Material** tab, **Custom Properties**, **New**. Press the gear beside the new property: type
   **String**, name `bsn_material`. Then set the value to `materials/stripes.bsn`.
3. **Ctrl+S**.

Edit the file in any text editor. An open editor shows the change as soon as you save.

### One material in several files

A material used in more than one `.blend` should live in one place. Select the object and press
**Share Material** in the Engine panel. It moves to `art/materials.blend` and is linked back.

* **shared**: change it with **Open Shared Materials**. Every file that uses it is updated.
* **the library has its own**: press **Use the Shared One**, or rename yours.

## Shaders

A shader is a `.wgsl` file in `assets/shaders`. This one draws moving stripes. Save it as
`assets/shaders/stripes.wgsl`:

```wgsl
#import fauri

struct Material {
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    count: f32,
    speed: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> material: Material;

@vertex
fn vertex(v: fauri::VertexIn) -> fauri::VertexOut {
    return fauri::standard_vertex(v);
}

@fragment
fn fragment(in: fauri::VertexOut) -> @location(0) vec4<f32> {
    let wave = fract(in.uv.x * material.count + fauri::time() * material.speed);
    let color = mix(material.color_a.rgb, material.color_b.rgb, step(0.5, wave));
    let light = fauri::diffuse_light(normalize(in.normal), in.world, in.clip);
    return vec4(color * light, 1.0);
}
```

Add the [material file](#4-a-material-file) from above, open it in the editor and you see the
ball. Change the shader, save, and the ball changes.

What to remember:

* The fields of `struct Material` are the parameters. Their names are what you write in `params`.
* Both functions are needed, named `vertex` and `fragment`.
* All parameters together take at most 256 bytes: 16 colours, for example.
* A parameter you do not set is zero.
* The same file works in both renderers, on a monitor and in a headset.

What the engine gives you:

| Name | What it is |
|---|---|
| `fauri::standard_vertex(v)` | The usual vertex shader |
| `in.uv`, `in.normal`, `in.world` | Texture coordinates, normal, place in the world |
| `fauri::time()` | Seconds |
| `fauri::diffuse_light(normal, world, clip)` | The scene's light at this point |
| `textureSample(fauri::texture0, fauri::sampler0, in.uv)` | A texture: 0 to 3 |
| `fauri::additive(rgb)` | Return this when `blend` is `Add` |
| `fauri::fogged(rgb, world, view)` | The colour seen through the scene's fog |
| `fauri::fog_amount(world, view)` | How much fog is in the way, 0 to 1: fade added light by it |
| `fauri::camera_position(v)` | The camera's place. In the vertex function only |

More samples are in the engine's repository:
[`crates/fauri-material/src/shaders/samples`](https://github.com/vmodules4/fauri/tree/main/crates/fauri-material/src/shaders/samples).

**A mistake in a shader** makes the object disappear; if it is selected, its outline is left. Nothing is lost:
fix the file, save, and it comes back. The message with the line number goes to the editor's
output. To read it, start the editor from a terminal in the hub's folder:

```
fauri-editor --project D:\Games\my-game --open materials/stripes.bsn 2> editor.log
```

Files in `assets/shaders/nodes` are made from Blender nodes. Do not edit them.

## Languages

A game can speak many languages. Its texts live in files, one folder per language. The code and
the scenes hold only keys.

### What a game needs

```
assets/locales/
  locales.ron          the list of languages, the fonts
  en/ui.ftl            the texts, one file per table
  ru/ui.ftl
```

`locales.ron` names the source language (the one the author writes in), every language with its
own name, and the tables:

```ron
(
    source: "en",
    languages: [
        (id: "en", name: "English"),
        (id: "ru", name: "Русский"),
    ],
    tables: ["ui"],
)
```

Start in a game's folder:

```
fauri loc init --lang en --name English
fauri loc add ru --name "Русский"
```

`add` makes the folder, an empty file per table and the entry in `locales.ron`. A language id is
like `ru`, `pt-BR`, `zh-Hans`. A key is in one table only.

### Writing texts

A text file is [Fluent](https://projectfluent.org). A key, then the text:

```
menu-play = Play
# $modules: how many modules are left
hud-left = { $modules ->
    [one] { $modules } module left
   *[other] { $modules } modules left
}
```

* **Values** come in as `{ $name }`. The code gives them.
* **Plural forms.** Each language has its own. Russian has three:

  ```
  hud-left = { $modules ->
      [one] Остался { $modules } модуль
      [few] Осталось { $modules } модуля
     *[many] Осталось { $modules } модулей
  }
  ```

  A missing form is an error in the check.
* **Capitals are not typed.** Write `Play`, not `PLAY`. A label that shows capitals draws them
  by the language's rules (`TextCase::Upper`).
* **Markup:** `Get <gold>{ NUMBER($amount) }</gold> <icon coin/>`. The game decides what `gold`
  looks like. A literal `<` is `<<`.
* **Numbers, time, lists** are written in the text, and the language shapes them:
  `NUMBER($n)` (`NUMBER($n, sign: "always")` for `+3`), `TIME($seconds)` (`1:02:03`),
  `LIST($names)` ("A, B and C"), `JOIN($phrases, "  ·  ")` (whole phrases in a row, with a
  separator the translator can change).
* **Comments** go to the translator. `# max: 14` over a text is a limit in letters: the check
  says which translation is longer. `# same: on purpose` says a translation equal to the source
  is right (a name, "min").

### In code

```rust
app.add_plugins(LocalePlugin::default());
commands.spawn((
    Label3d::new("", 0.1, WHITE),
    Localized::new(loc!("hud-left", modules = 3)),
));
```

`Localized` keeps a key and values; the label is rewritten when the language, the file or a
value changes. `localized.set("modules", 2)` changes a value.

* `loc!("key")`, `loc!("key", name = value)`: a text not yet turned into a string.
* `Loc::raw(player_name)`: a text that is not translated, like names and room codes.
* `Loc::number(70)`: a number alone, by the language's rules.
* A message between players or into a save goes as `Loc`, not as a string: each player sees it in
  their language.

**The language at start**, the first that is found:

1. `--lang ru` on the command line (or what the game itself sets);
2. the player's last choice, if `locales.ron` still lists it;
3. the system's language;
4. `source` from `locales.ron`.

**A language button:** `locale.set_lang(...)` changes the language on the go, and
`locale.next_lang()` gives the next one in the menu's order. The choice is remembered when the
game gives a place for it. The phones have no command line: the game passes the language itself.

### In scenes, the editor and Blender

A label with a key in a scene file:

```
Label3d { size: 0.12 },
Localized { key: "menu-play" },
```

In Blender a label (an object with `Label3d`, or a text object) has a **Key** field in the Engine
panel, with a search. In the editor the Inspector shows the key and the text, and the toolbar's
**Text** buttons pick the language to look at. See [Texts](#texts) in the editor. A label that
keeps its own text on purpose (a logo, a version) is marked in the scene file with a comment
`// loc-raw` among its components; `// loc-raw: *` marks the whole file. Blender cannot set it.

### Fonts

Noto Sans (Latin, Cyrillic, Greek) is the engine's own font, and the last one tried for every
letter. A game with Latin, Cyrillic or Greek texts needs nothing more. A game that wants its own
look names fonts by role in `locales.ron`:

```ron
fonts: {
    "body":  [(file: "fonts/geologica.ttf"), (file: "fonts/noto-jp.otf", only: ["ja"])],
    "title": [(file: "fonts/my-title.ttf")],
},
```

A letter is taken from the first font in the role's list that has it. `only` limits a font to
those languages, so a big font with ideographs is not loaded for the others. Other scripts
(Arabic, Hebrew, Thai, Chinese, Japanese, Korean) are not in the default: each needs a font file,
added for its language with `only`, as in the example. A font built into the game's code is named in `built_in`, so that
the tools know its letters.

### Checking

```
fauri loc check       every check; exit 1 on errors
fauri loc stats       per language: translated, missing, stale, words left
fauri loc extract     keys of loc!() and scenes into the source language's table
fauri loc fonts       the letters of each language, and which no font draws
```

`check` finds a text that does not parse, a plural form that is missing, a value the source does
not have, a text over its `# max:`, a letter no font draws, and a key that code or a scene uses
and no table has. Those are errors and `fauri check` fails on them. Not translated, stale (the
source changed after the translation), equal to the source, `TODO` left by `extract`: warnings.
`fauri loc mark <lang>` says a stale translation is still right. Keep
`locales/<lang>/.state.ron` in git: it remembers what each translation was made from. A key built
at run time is marked with a comment `// loc-used: level-* boss-intro`.

Two languages that need no files:

* `--lang qps-ploc` makes each text longer, with accents. A text that does not fit shows at once;
  a text with no accents is in the code and not in a table; a letter a font lacks shows as `?`.
* `--lang qps-keys` shows the key instead of the text: what is this label's key?

### Translators

* **The hub's Texts screen** (see [The hub](#the-hub)): a translator edits the texts by language
  and saves.
* **A spreadsheet:** `fauri loc export --to csv` writes a table: `table, key, comment, max`, the
  source language, then the translations. A plural text takes a row per form (`hud-left [few]`),
  a dash marks a form the language does not have. `fauri loc import file.csv` takes it back and
  changes only what changed in the table; an empty cell removes nothing (`--clear-empty` does).
  A sheet published to the web as CSV is named in `locales.ron` (`sheet: "https://..."`), and
  `fauri loc pull` imports it.
* **XLIFF:** `fauri loc export --to xliff`, a file per language, for translation services.
* Older texts (`{{name}}` JSON, `key<TAB>text`) become a table once with `fauri loc convert`.

### Phones

The app's name is the message `app-name` in the tables, with no values. `fauri android` writes it
into the Android resources for each language. For iOS:

```
fauri loc app-name --ios <folder>
```

It writes `<lang>.lproj/InfoPlist.strings` and `Info.plist.part` to copy into the iOS app; the
iOS build plugin does not do this by itself yet. In the Android manifest the activity needs
`locale` and `layoutDirection` in `android:configChanges`, or a change of the system's language
restarts the game. The check warns if they are missing and never rewrites the manifest.

### Languages added after release

A language can be marked in `locales.ron` with a pack (`pack: "lang-ja"`), and the game
downloads its signed pack when the player picks it. Until it arrives the game stays in the old
language, and if the download fails it stays there. A downloaded language is kept and works
without the network. This part is minimal: the list of languages still comes only from the
game's own `locales.ron`, the pack's fonts and assets are not connected, and there is no
progress. `fauri loc pack <lang> --key <file>` builds the pack of one language. Do not plan a
release around it yet.

### Not done yet

* Right-to-left languages (Arabic, Hebrew) and complex scripts: the layout is not built.
* Everything here was checked on a computer, not on a phone or a headset. The remembered
  language on Android is probably not kept.
* The iOS plugin does not write the app's name by itself.
* `TIME` writes a clock (`0:11`). A duration in words ("2 h 5 min") is written by hand in the
  text.
* Parts of the hub's and the editor's own interface are still in English.

## Run and build the game

![The Run page](images/hub-run.png)

You need the [compiler](#first-start).

1. Open the project and go to **Run**.
2. Press **This computer > Build and run**. The first build takes minutes, the next ones much less.
   The bar shows how far it is.
3. The game starts by itself.

The finished game is in the project, in the `dist/` folder. You can hand the whole folder to
someone: they need no compiler. **Open folder** shows it, **Play** beside it starts the game again.
It is built for the system you are on.

Also on this page:

* **Actions > Play > Run** builds and starts the game without the `dist/` folder, for a quick look;
* **Build for Quest** and **Install on Quest** build it for the headset;
* **Devices** shows a connected headset.

### Show a scene in the game

A new game draws a cube made in code. To show your scene instead, open `src/lib.rs` in the game's
folder in any text editor, find this line near the top

```rust
const SCENE: Option<&str> = None;
```

and name your scene in it:

```rust
const SCENE: Option<&str> = Some("scenes/room.bsn");
```

Save and press **Play > Run**.

**A game made before version 0.3.9** does not have this line. A programmer adds two crates to its
`Cargo.toml`, with the same `git` and `tag` as `fauri-scene` has: `fauri-material` and
`fauri-graphics-core`. Then in `src/lib.rs`:

```rust
app.add_plugins((
    ScenePlugin,
    fauri_material::ShaderMaterialPlugin,              // your own shaders and node materials
    fauri_graphics_core::SceneLightPlugin::default(),  // the scene's ambient light and sky
))
```

and loads the scene in a startup system with
`commands.spawn(fauri_scene::SceneInstance(assets.load("scenes/room.bsn")))`. Without the two
plugins, objects with your own shaders are not drawn and the light differs from the editor's.

## When something is wrong

Look at **Problems** in the hub first. Fix the cause and save again: the problem leaves the list.

| What you see | What to do |
|---|---|
| I saved, nothing changed | Is the hub open? Is **Export on save** on in the Engine panel? Anything in Problems? |
| "... a mesh without a material" | Give that object a material: **Material** tab, **New** |
| "No Rust on this machine" | **Setup**, under Compiler, **Download and install** |
| "Blender is not set up" | **Setup**, then **Use this one** or **Set up add-ons** |
| "No hub open: not linked" in Blender | Start the hub and open the project |
| "Nothing is made of this file" | The `.blend` must be in `art/scenes` or `art/prefabs` |
| "collection ... is no prefab" | Link a collection from a file in `art/prefabs` |
| "made by ... too, differently: rename one of the two" | Two files have a material, mesh or image of the same name. Rename one, or [share the material](#one-material-in-several-files) |
| The object is gone | A mistake in its [shader](#shaders) |
| My shader is not in the Skein list | Close the editor, open it again, then open the `.blend` again |
| No engine view in Blender | Press **Alt+F7**. On Linux and macOS it is a separate window |
| The scene is too bright | Lower the watts of the lamps: in the game they are lumens |

## Keys

| Key | Where | What |
|---|---|---|
| **Ctrl+S** | Blender | Save and update the game |
| **Alt+F7** | Blender, editor | Next layout |
| **N** | Blender | The sidebar with the Engine tab |
| Right mouse + **WASD**, **Q**, **E** | Editor | Fly |
| **Shift** / **Ctrl** | Editor | Faster / slower |
| Wheel | Editor | Forward and back; with the right button held, the speed |
| **F** | Editor | Show the selected object |
| **1** ... **9** | Editor | The project's viewpoints, if it has any |
| **Tab** | Editor | Show or hide the panels |
| **Enter** | Editor | The selected object in Blender |
| **Page Down** / **Page Up** | Editor | Next, previous file |
| **L**, **K**, **V** | Editor | Studio light, Quest look, camera link |
| **F9**, **F5** | Editor | The other renderer, rebuild |

With the editor inside Blender, keys go to the side the mouse is over.
