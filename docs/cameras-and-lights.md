# Cameras and lights

Cameras and lights are primitives with no geometry. Load USD reads a file's;
the **Camera** and **Light** operators make new ones. Both are placed by a
[Transform group](shapes-and-instancing.md#the-transform-group), moved by
Transform and the Viewer's handles, and listed in the Primitive Inspector.

## Cameras

The **Camera** operator (Add menu, **Create**) makes a camera at its Primitive
Location (`/camera` by default). It looks down its −Z axis with +Y up.

![A Camera's Parameters, and the Viewer looking through it at the mountain](img/cameras-camera.png)

| Parameter | Does |
|---|---|
| **Projection** | Perspective or orthographic |
| **Focal length** | In tenths of a scene unit, as USD has it: millimetres in a centimetre scene |
| **Filmback** | The gate. **Filmback Presets** sets common sensors (full frame, Super 35, ALEXA Mini and LF) |
| **Filmback offset** | Shifts the gate |
| **Clipping** | Near and far clipping planes |
| **f-stop**, **Focus distance** | Depth of field, for renders |

The field of view is shown under the lens values.

**Looking through.** Choose a camera from the Viewer's camera menu (🎥
**Perspective**, next to the display mode), or press **Look through** on a
Camera operator. Outside the gate is darkened. Orbiting, panning or zooming
goes back to the Viewer's own camera, starting from where the camera was.

The Viewer draws each camera as a pyramid from its eye to its gate. Click it to
select it.

## Lights

The **Light** operator makes a UsdLux light. The Add menu's **Lights**
category has an entry for each type, all the same operator: Dome Light, Rect
Light, Point Light and so on. Changing **Type** keeps the values both types
share.

![A Rect Light lighting the mountain, drawn as its rectangle in the Viewer](img/lights-light.png)

| Group | Parameters |
|---|---|
| **Primitive Location** | `/lights/$OPNAME` by default, so `/lights/KeyLight` |
| **Transform** | Translate and Rotate. A new light starts 2 m up and 4 m back, tilted 30° down |
| **Light** | Intensity, Exposure (stops), Colour, Use Temperature and Temperature (kelvin), Normalize |
| **Contribution** | Diffuse and Specular multipliers, Light Group |
| **Shape** | The type's own: see below |
| **Renderers** | A tab per renderer with settings for lights: see below |

| Type | Shape parameters | Drawn as |
|---|---|---|
| **Dome** | Texture, Format, Pole Axis, Guide Radius | Half a sphere with a compass on the ground (N along −Z) |
| **Rect** | Width, Height, Texture | Its rectangle with an arrow along −Z |
| **Point** | (a sphere light with **Treat as Point** on) | A small star |
| **Sphere** | Radius, Treat as Point | Three circles |
| **Disk** | Radius | A circle and an arrow along −Z |
| **Cylinder** | Length, Radius, Treat as Line | A circle at each end, along X |
| **Distant** | Angle | Parallel arrows along −Z |

### Renderers' settings

Below the USD values, **Renderers** has a choice per renderer with settings
for lights, and Rray. None is chosen to start with, so the panel shows only
USD's values; choose a renderer to see its settings, click it again to hide
them. A renderer with settings ticked shows how many: **Arnold (2)**. As in
Geometry Render Settings, **tick a setting to write it**: unticked, the
renderer's own default applies, and the light stays plain USD.
Changing the light's type keeps them, except those the new type has not.

| Renderer | Settings |
|---|---|
| **Arnold** | Samples, Volume Samples, Max Bounces; Camera, Transmission, SSS, Indirect and Volume contributions; Volumetric Shadows; Spread (rect, disk), Roundness and Soft Edge (rect); Resolution and Portal Mode (dome) |
| **Rray** | None yet: Light Group, above, is read by both |

Arnold's names (`primvars:arnold:samples`…) are written as Light Group's
is, but not yet checked against Arnold: Samples at 0 turning the light off
in a render confirms them.

Each value starts at UsdLux's default. A changed value has a dot after its
label and its default in its tooltip; **Reset to the schema's** restores them
all.

**In line.** The Light operator's input is optional: wired, it passes on the
scene with the light added, so lights can be chained; unwired, it makes the
light alone.

## Light linking

The **Light Linker** (Add menu, **Lights**) says which prims each light lights
and shadows, as a table with one row per link.

![The Light Linker pane: the rect light not lighting the stones](img/lights-light-linker.png)

| Column | Is |
|---|---|
| **Lights** | A path (the lights at and below it), a pattern or `%collection`. ⏷ picks one |
| **Prims** | A path (the prim and everything below it), a pattern or `%collection`. Drop prims from the Scene Explorer on it |
| **Light** | On: those lights light those prims. Off: they don't |
| **Shadow** | On: those lights cast shadows on them. Off: they don't |

- A light lights and shadows everything until linked.
- Rows apply in order; a later row wins on the same prim, and the nearest prim
  set above another decides: `/set` off, then `/set/hero` on, lights only the
  hero.
- Right-click a toggle to leave it as it comes in (—).
- **+ Add Link** makes a row for each prim selected in the Scene Explorer.

**The Light Linker pane**, a tab beside the Scene Explorer, shows the table
larger, with the lights listed beside it: click a light to see only its rows.
**+ New** adds a Light Linker after the viewed operator.

Links are written as the light's `lightLink` and `shadowLink` collections.
Arnold and Rray both render them.

## Limits

- The Viewer isn't lit by the scene's lights, and a dome's image isn't shown
  as the background.
- A file's light's values can't be edited in a Light operator; use
  [Edit Primitive](primitives.md#edit-primitive), whose Light type has the
  same Renderers group.
- ShapingAPI, ShadowAPI and portals aren't in the Light operator yet.
- Gate offsets and depth of field aren't shown in the Viewer.
- Links aren't shown in the Viewer.
