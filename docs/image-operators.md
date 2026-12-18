# Images and compositing

**Load Image** brings images and sequences into the graph, and the image
operators (Add menu, **Image**) grade, merge, reformat and write them. Viewed,
an image shows in the [Image Viewer](image-viewer.md) with the same layers,
channels and exposure as a render.

![A render merged over a plate and colour corrected, in the Image Viewer](img/image-operators.png)

## Load Image

**Load Image** (Add menu, **File**) reads an image or a sequence: every layer
and channel of an EXR, and PNG, JPEG, TIFF, TGA and HDR as RGBA.

| | |
|---|---|
| **Sequences** | `$F4` in the name is the frame in four digits (`plate.$F4.exr`); `$F`, `$F2` to `$F9` and `####` work too. Picking one frame in the file browser takes the whole sequence |
| **Frames** | Its Parameters show the sequence's frames on disk; **Use as Scene Range** sets the timeline to them |
| **Colour Space** | What the file's pixels are in, from the colour config. **Automatic**: EXR and HDR as the rendering space, the rest as sRGB |
| **Cache** | Frames seen are kept (up to about a gigabyte), so scrubbing back is instant |

**Playing a sequence.** While the timeline plays a viewed Load Image's
sequence, its frames are read ahead of the playhead on threads of their own
and kept ready to show: the beauty only, at the **Proxy** chosen in the
Image Viewer (Full, ½, ¼). The first pass goes as fast as the computer
decodes; looped, the frames play from memory. The timeline marks the frames
kept with a green bar under its ruler, and the image's title shows the frames
shown a second. A frame not read yet is skipped and the last one stays up;
with the timeline's **Every Frame** speed, it waits for it. Stopped, the frame
is shown in full, every layer. How much memory the frames may take is
**Playback Cache** in File > Settings > Viewer; viewing anything else lets
them go.

**Choosing a colour space.** For a picture made for a screen (a screenshot, a
JPEG of a render), choose the display space it was made for (`sRGB -
Display`): it then looks as it did. To see values exactly as stored, choose
**Raw** here and the **Raw** view in the Image Viewer. Only colour channels are
converted, never an EXR's data layers.

## Image operators

They work in the **rendering space (ACEScg)**, with **premultiplied alpha**: an
image in another space is brought into it first. Images of different sizes
line up by their frames.

| Operator | Does |
|---|---|
| **Image Merge** | Lays each A over B (its first input): Over, Under, Plus, Minus, Multiply, Screen, Max, Min, Difference, In, Out, Atop, Mask, Stencil, with a **Mix** |
| **Colour Correct** | Exposure, contrast, saturation, gamma, gain and offset (per channel), clamps |
| **Shuffle** | Red, green, blue and alpha each from any channel, the second input, or a number |
| **Delete Channels** | Deletes channels, or keeps only some, by name (`depth.* P.?`) |
| **Constant** | A flat colour of a size |
| **Crop** | The pixels inside a box |
| **Reformat** | A new size: fitted, filled, stretched or cropped; Box, Bilinear or Cubic filtering |
| **Transform 2D** | Move, rotate and scale about a pivot |
| **Blur** | Gaussian or box |
| **Defocus** | Out of focus, as a lens: bright points become discs |
| **Invert** | 1 − the value, in the channels chosen |
| **Premultiply**, **Unpremultiply** | Multiplies or divides colour by alpha |
| **Write Image** | Writes the image when **Write** is pressed (see below) |

Colour Correct, Blur, Defocus and Invert have a **Mask** input on their right:
they change only where the mask's alpha is.

A changed value has a dot by its name and a ↺ to reset it. A colour shows as
one value until its channels differ.

## Write Image

| Format | Written as |
|---|---|
| **EXR** | Every channel as floats, in the rendering space |
| **PNG**, **JPEG**, **TIFF**, **TGA** | 8-bit, straight alpha, as the Image Viewer shows it (its view and display baked in, not its exposure), so the file matches the screen |

Or convert to a colour space you choose. It writes one frame, the scene's
range, or its own range (`$F4` in the name).

The operators run on every CPU core; the Image Viewer shows their result on
the GPU.
