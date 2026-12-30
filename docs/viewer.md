# Viewer

The Viewer shows the scene made by the operator with the View flag. Select
and move prims in it, change how it's drawn, render it live, and write it out
as a movie.

![The Viewer with the mountain selected and the Move handles shown](img/viewer-overview.png)

## The Viewer's bar

| Where | Holds |
|---|---|
| **?** (top left) | Shows the navigation keys of your style. See [Viewer navigation](navigation.md) |
| **Shading** | **Wireframe**, **Hidden Lines**, **Shaded**, **Textured** or **Random ID** (each prim its own colour), plus **Wireframe on Shaded**, **Curve Shading** and **Points** |
| **Camera** | **Perspective** (the Viewer's own camera), or a camera of the scene to look through |
| **Show** | What this Viewer shows: **Meshes**, **Bones**, **Curves**, **Guides & Spines** and **Lights**; **All** shows everything. What is hidden is not picked either. With **Curves** off, grooms are cooked without their hair, so combing guides and spines is quick (see [Interactive Groom](groom.md#interactive-groom)) |
| **Viewport / Arnold / Rray** (top right) | Draw the scene, or render it live with Arnold or Rray. See [Rendering in the Viewer](image-viewer.md#rendering-in-the-viewer) |

Hidden Lines is the shading every time Imago starts. Each Viewer tab has its
own camera and shading.

## Selecting

| To | Do this |
|---|---|
| Select a prim | Click it |
| Add to or remove from the selection | **Shift**+click, **Ctrl**+click |
| Select everything a box touches | Drag a box, including prims behind others. **Shift** adds, **Ctrl** removes |
| Frame the selection | **F** |
| Frame everything | **A** |

Curves, points, lights and cameras are picked by their lines. Selecting a prim
also selects the operator that made it in the Node Graph, and the other way
round for lights, cameras and shapes. The Selection bar's **Select** section
chooses whether a click picks prims, models, instances or prototypes. See
[Panes and layouts](layout.md#selection-bar).

## Moving prims

| Key | Tool |
|---|---|
| **Q** | Select |
| **W** | Move |
| **E** | Rotate |
| **R** | Scale |

With Move, Rotate or Scale active, a **middle-button drag** anywhere in the
Viewer repeats the handle you last used. Each drag is one undo step.

A move is written into the operator that made the prim when it can be, or
into the Interactive Edit Session otherwise. See
[Interactive Edit Session](primitives.md#interactive-edit-session).

## Right-click menu

Right-click (without dragging) for a menu. On a selection: Edit Primitive, Go
to Operator, Show in Scene Explorer, Inspect, Select (Parent, Children,
Model, Prototype), Hide, Show, Isolate, Reset Transform, Move Pivot, Bind
Material, Look Through and Frame Selected. On empty space: Frame All, Select
All or None, Show All, Shading, Camera, and **Create** a shape, light or
camera where you clicked. Every item is in [Menus](menus.md#the-viewers-menus).

## Display buttons

A column of square buttons sits at the Viewer's top left.

| Button | Does |
|---|---|
| **A** | Draws attributes over the prims. See [Showing attributes](#showing-attributes) |
| Cube | **Show all geometry**: draws every stage as geometry instead of boxes for closed prims (the same toggle as in the Scene Explorer) |
| Grid | **Wireframe on Shaded** |
| Light bulb | Draws lights so you can see and pick them, also over a render. On by default |

## Light tool

With one light selected, buttons under the light bulb place it by clicking a
surface:

| Button | Places the light |
|---|---|
| **Specular** | So its highlight lands on the point you click |
| **Diffuse** | Along the surface normal, lighting the point most |
| **Aim** | Where it is, turned towards the point |
| **Look Through** | Looks through the light; navigating moves it |

The light keeps its distance to the point. Drag to slide the point over the
surface; **Shift**+drag up or down moves the light nearer or further.

![The Light tool's buttons with a rect light selected](img/viewer-light-tool.png)

## Camera tool

With one camera selected, buttons at the Viewer's left:

| Button | Does |
|---|---|
| **Lock View** | Looks through the camera; navigating moves it |
| **Focus Point** | Click a surface to set the camera's focus distance to it |
| **DoF View** | Shows the in-focus plane (green) and the near and far limits of sharpness (orange) |

Changes go into the operator that made the camera, or into the Interactive
Edit Session for a camera from a file.

## Showing attributes

**Curve Shading** (on to start with) draws curves as ribbons at their
widths, turned to the camera. Hair thinner than a pixel is drawn a pixel wide but covering only
its share of it (a hair a third of a pixel wide covers about a third),
which parts of the pixel picked at random, so hairs overlapping far away
add up as real hair does: a groom keeps its volume as you zoom out, while
fine hair up close looks as light as it is. The
ribbons are lit as hair: bright where the light is square to them, a
highlight along them, rounder across, darker towards the root. It works in Shaded, Textured and Random ID; Hidden Lines and Wireframe
draw curves as lines. Settings > Viewer can start it on, and sets how it
lights hair: **Hair Colour**, **Highlight**, **Highlight Width** and **Root
Darkening**, seen at once.

Click **A** to open the **Attributes** box. Tick **Show attributes**, click
**+ Attribute**, and type a name or pick one from the list, intrinsics
included.

| Attribute type | Drawn as |
|---|---|
| Float, boolean | Colour through a ramp (Grey or Heat). Set **Min** and **Max** to fix the range |
| Colour | The surface in that colour |
| 2D vector (UVs) | Red for u, green for v |
| 3D vector, normal | A line from each element, scaled by **×** |
| Integer, text, list | A label on each element |

A colour on curves (a float's through its ramp, a colour, UVs) colours them
along their length: point by point, or a whole curve by its per-curve value.
Points are coloured as dots.

**On** chooses the selected prims (the default) or all. The list is saved
with the graph; **Show attributes** is off when Imago starts.

![The mountain's density shown with the Heat ramp, and the Attributes menu](img/viewer-attributes.png)

## Painting

With a Paint operator selected, the left mouse button paints in the Viewer.
**[** and **]** resize the brush. See [Paint](paint.md).

## Heavy scenes

The Viewer draws up to 20 million triangles a frame. Past that, the heaviest
prims are drawn as boxes and the Viewer says so. A prim set to **Geometry** in
the Scene Explorer is always drawn in full.

## Viewing images

When an image operator has the View flag, the Viewer shows the image, with the
Image Viewer's controls: layer, channel, exposure, gamma, **Fit** and **1:1**.
Scroll to zoom, drag to pan, **F** or double-click to fit. Right-click to save
the image. Give a 3D operator the View flag to return to the scene.

## Export Movie

**File > Export Movie**, or **Export Movie** on the timeline's right-click
menu, writes the timeline's frames, as the Viewer shows them, to an MP4. It
needs [ffmpeg](https://ffmpeg.org) on your `PATH`.

1. Choose a **Codec** (H.264 or H.265), a **Size** (the Viewer's, or 1280,
   1920 or 3840 wide) and a **Quality**.
2. Click **Export Movie…** and choose where to save.

Frames go through the camera you're looking through and the Viewer's colour
view. While a movie is made, the Viewer's bar shows how far it has got;
**Stop** there keeps the frames written so far.

## Overlays

**File > Settings > Viewer > Overlays** shows information at the Viewer's top
right: frame rate, memory, the camera, the selection's size, and how a live
render is going; and **Origin**, "0,0,0" at the world's origin (drawn over
everything, so off to start). See [Settings](settings.md).
