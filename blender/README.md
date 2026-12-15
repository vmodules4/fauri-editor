# Blender for artists

You make scenes and prefabs in Blender. Saving the file updates the game.

## Once

Open the hub (`fauri-hub.exe`), press **Open** on the project and go to **Setup**. Pick your
Blender 5.2+ with **Use this one** (only two add-ons are installed, Fauri Export and Skein; your
settings stay as they are), or press **Download and install** for a separate copy.

## Every day

1. Hub, **Open** on the project, then **Scenes** or **Prefabs**.
2. **Open** on a scene. Blender starts with the file, and the right half of its 3D view shows the
   scene as the game draws it.
3. Move things, change materials, add components in the Skein panel of an object.
4. **Ctrl+S**. The status bar says "Engine: ... updated" and the engine view shows the change.

New scene or prefab: type a name (small Latin letters, digits, `_`) and press Enter. A `.blend`
you drop into `art/scenes` or `art/prefabs` yourself is picked up too.

In the engine view: right mouse and WASD fly, F frames the selection, Tab shows the panels,
Enter shows the selected object in Blender. **Alt+F7** cycles Blender only, split, engine only.

## If something is wrong

The hub's **Problems** page lists what failed, for which file, and what the tool said. Fix the
file and save again; the problem goes away by itself.

More detail, in Russian for now: `../docs/blender-ru.md` (what survives the import and what does
not, materials from nodes, notes for programmers).
