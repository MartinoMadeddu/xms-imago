# Your first scene

A ten-minute tour of Imago on one example: a mountain built in code, with
pines and stones scattered on it. You'll change the scene, look inside an
ICE graph, render it live and save it.

![The trees-on-a-mountain example rendered live with Rray in the Viewer](img/start-mountain-render.png)

## 1. Open the example

1. Choose **File > Examples > ICE > Instancing: trees on a mountain**.
2. If the graph already has operators, click **Open as new**.

The graph has four operators:

| Operator | Does |
|---|---|
| **Ground** | Makes a flat grid |
| **Mountain** | Lifts the grid into a peak with a short ISL script, and marks where pines grow |
| **Library** | Loads a pine and a stone from a USD file |
| **Forest** | An ICE graph that scatters copies of the pine and the stone over the mountain |

![The four operators in the Node Graph, Forest with the View flag](img/start-graph.png)

## 2. Look around

- Orbit, pan and zoom the Viewer with your
  [navigation style](navigation.md). The default is **Alt** with the left,
  middle or right mouse button.
- Press **A** over the Viewer to frame everything, or select something and
  press **F** to frame it.
- Click the mountain to select it. Its prim, `/terrain/ground`, is selected
  in the [Scene Explorer](scene-explorer.md) too.

## 3. Change the mountain

1. Click **Mountain** in the Node Graph.
2. In the **Parameters** pane, drag **Tree Line** up. Pines climb higher up
   the slope, and stones cover the rest.
3. Change **Height** to make the peak taller or lower.

Everything after Mountain updates as you drag: nothing is baked.

## 4. Look inside the Forest

1. Select **Forest** and press **↓** (or **Enter**) to go into its ICE graph.
2. Select **Scatter on Surface** and change its **Count** to scatter more or
   fewer copies.
3. Press **↑** to come back out.

An ICE graph runs over every point, face or corner of the geometry coming
in. See [ICE graphs](ice.md).

## 5. Render it live

At the top right of the Viewer, switch from **Viewport** to **Rray**. Rray,
Imago's built-in path tracer, renders the scene through the Viewer's camera,
and keeps rendering as you move the camera or change a parameter. Switch
back to **Viewport** to stop.

## 6. Undo, save

- **Ctrl+Z** undoes your last change; the **History** pane lists every step.
  See [Undo and History](undo.md).
- **File > Save As** saves the graph as an `.xms` file.

## Next

- [Node Graph](node-graph.md): adding and wiring your own operators
- [Viewer](viewer.md): selecting, moving, shading and lighting tools
- [Examples](examples.md): a graph for every area of Imago
- [USD in Imago](usd.md): how Imago's scenes are built
