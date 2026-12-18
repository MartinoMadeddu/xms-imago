# Image Viewer and live rendering

The **Image Viewer** is the pane for renders and images. By default it's a tab
behind the Viewer; otherwise open it from **Window > Image Viewer**. It renders
the scene with the View flag, with no Write USD or Render Command needed.

![The Image Viewer: a render of the mountain with its AOVs in the Layer menu, the snapshot bar below](img/image-viewer.png)

## Rendering

| Control | Does |
|---|---|
| **RenderSettings** | Which of the scene's RenderSettings prims to render |
| **Camera** | The settings' own camera, or any camera of the scene. With none, the Viewer's view |
| **Render** | Renders the current frame. The first time, the stages' render geometry is read first (the Viewer shows proxies without it): **Loading renderable geometry** shows, and the render starts by itself once it is read |
| **IPR** | On (default): renders in passes from few samples up, and sends each change to the renderer while it renders. Off: renders once, bucket by bucket |
| **Stop** | Stops the render, or one waiting for its geometry |
| **Log** | What the renderer prints |
| **⚙** | The command line used for other renderers, and a file to open |

**Rray** and **Arnold** render inside Imago: the image comes in bucket by
bucket, with every AOV. Any other renderer (Karma) runs a command line on the
scene written to a temporary folder, and its image comes in as it's saved.

**What updates live.** In IPR, moves, visibility, lights, shader values, Render
Settings, and changed points and primvars go straight to the renderer. A change
of structure (a prim added, a material's network, a camera's lens, another
frame) loads the scene again.

## Rendering in the Viewer

Choose **Arnold** or **Rray** at the top right of the Viewer to render the
scene there, live, through the Viewer's camera at the pane's size. Handles and
wireframes are drawn over it. Only the beauty is rendered. With no Render
Settings in the scene, the renderer's **Viewport Render Settings** (File >
Settings > Viewer > Renderers) are used.

Rray shows a quick pass first, then refines in passes from the centre out.
**Restart IPR** in the same menu renders again from the start.

## Looking at the image

| Control | Does |
|---|---|
| **Layer** | The image's layers (AOVs), the beauty first |
| **RGB** | RGB, R, G, B, A, or L (luminance) |
| **E**, **G** | Exposure in stops, gamma. **Reset** puts them back |
| **View**, **Display** | The colour transform: see [Colour](colour.md) |
| **Proxy** | Full, ½ or ¼: the resolution a sequence plays at. Smaller holds four or sixteen times more frames in memory and shows them sooner; a plain EXR still takes as long to read. Stopped, the frame is shown in full. See [Playing a sequence](image-operators.md#load-image) |

| To | Do this |
|---|---|
| Zoom | Scroll, about the pointer |
| Pan | Drag |
| Fit | **F**, double-click, or **Fit** |
| See pixels 1:1 | **H**, or **1:1** |
| Read a pixel | Hover: the bottom corner shows every channel there |
| Save the image | Right-click: **Save Raw Image…** (every layer, linear, EXR) or **Save Image…** (as shown, PNG, JPEG or TIFF) |

## Snapshots

The bar under the image keeps renders to compare:

| Control | Does |
|---|---|
| **📷 Snap** | Keeps the current image as *Snap 1*, *Snap 2*… |
| Menu, slider, **−** and **+** | Steps between snapshots, oldest first; **Active Render** is always last |
| Name field | Renames the snapshot shown |
| **✕** | Drops it |

A snapshot keeps every layer, so any AOV can be compared. The Viewer has the
same bar behind the **📷** at its bottom left: snap a live render there, then
compare it in the Image Viewer. Snapshots last while Imago runs.

## Arnold in Imago

Arnold is loaded from its SDK: set its folder in **File > Settings >
Renderers** (see [Renderers](renderers.md)). Arnold 7 or later; without a
licence its images are watermarked.

- Materials are checked before Arnold renders: a network that would crash it
  isn't rendered, and the Log says which material, node and why.
- Arnold makes `.tx` files of new textures the first time, so the first pass
  can be slow.
- The scene Arnold loads is light: geometry changed by deformers and ICE goes to
  it in memory, not written to disk.
- Arnold's own warnings and errors are in the **Log**, with Imago's notes on
  which changes went live and which reloaded the scene.
- Arnold stays loaded after Stop, so rendering again is quick.

## Limits

- No frame sequences on the timeline, and no wipe between two images yet.
- A render from an external command comes in as it's saved, not bucket by
  bucket.
