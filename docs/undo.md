# Undo and History

Every change to the scene can be undone, and the **History** pane lists each
one as a step you can go back to.

![The History pane: a bypass, a backdrop added and named, a move, and two undone steps kept as a branch](img/undo-history.png)

| To | Do this |
|---|---|
| Undo | **Ctrl+Z**, or **Undo** in the History pane |
| Redo | **Ctrl+Shift+Z** or **Ctrl+Y**, or **Redo** |
| Go to any step | Click it in the History pane |
| Return to undone steps after a new change | Click the branch row under the step where they split off |
| Keep a step no matter what | Right-click it and choose **Pin: keep this step** |
| See only one operator's steps | Select the operator and tick **Selected node** |

While you're typing in a field, **Ctrl+Z** undoes the typing.

## What is undone

Everything a saved graph holds: operators, parameters, Edit Poly operations,
names, bypass, wires, positions in the graph, and which operator has the View
flag. Opening a graph or an example is a step too.

The interface is not undone: the camera, layout, theme, playhead, graph
panning and zoom, and the selection. Undoing does select the operator the step
changed.

## Steps

One gesture is one step. A drag, however long, becomes one step when you let
go; typing becomes one step when you leave the field. Steps are named after
what changed, such as "Add Cube", "Bypass Cube" or "Move 3 nodes".

In Edit Poly, picking elements is part of the operation that uses them:
picking 12 polygons and extruding them is one step.

## Branches

Undo, then change something, and the undone steps are kept as a branch: one
row under the step where they split off. Click it to go back to that branch.

## Memory

Each step stores only what changed. All steps together may use up to 256 MB;
past that, the oldest go first, side branches before the main line. The
current step and pinned steps always stay.

## Limits

- Changes inside an ICE graph are not in the History.
- The History is not saved with the graph.
