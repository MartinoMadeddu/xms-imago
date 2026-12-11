# ISL: the ICE Scripting Language

ISL is code for ICE: written in a **Snippet**, run once per point, face,
corner or object, as an ICE graph is. It has the syntax, types and maths
library of OSL (the Open Shading Language), with ICE's attributes (`@P`),
contexts, and reading on other prims. Its own functions are named after the
ICE nodes they match (`get_data`, `near_points`).

Use it for what's awkward as nodes: a formula, a condition, a chain of maths
too long to wire.

```c
snippet inflate (
    float amount = 0.1 [[ float min = 0, float max = 2, string label = "Amount" ]],
    float freq   = 4   [[ string label = "Noise frequency" ]]
)
{
    @P += normalize(@N) * amount * noise(@P * freq);
}
```

Every function is in [ISL functions](isl-functions.md).

## Where it runs

| Where | Is |
|---|---|
| **Snippet** node | In an ICE graph (Add menu, **Snippets**). Its parameters are input ports, its `output` parameters output ports, then an **Execute** for the Execution Ports |
| **ISnippet** operator | In the scene graph (Add menu, **Modify**): an ICE operator holding one snippet, edited in its Parameters |

![The Mountain ISnippet: its code and parameters](img/isl-mountain.png)

- **Ctrl+Enter** (Cmd+Enter on macOS), or leaving the editor, applies the
  code. Errors show under it, with their line and column, and on the node.
- **Run Over** chooses the context the code runs over (the graph's own unless
  set).
- **Make Compound** turns a snippet into a compound, its parameters its ports.
- **Make ICE Graph** (on an ISnippet) puts an ICE operator beside it holding
  the nodes the snippet runs, to see how it works or carry on in nodes.
- The editor is dark in every theme unless set otherwise in **Settings >
  Interface > Scripting area**.

The **Mountain** of the trees-on-a-mountain example is an ISnippet:

```c
snippet mountain (
    float height    = 22  [[ string label = "Height" ]],
    float tree_line = 9   [[ string label = "Tree Line" ]]
)
{
    float r2 = @P.x * @P.x + @P.z * @P.z;
    float peak = exp(-r2 / 500);
    float ridges = 1 - abs(noise(@P * 0.06) * 2 - 1);
    @P.y = height * peak * (0.6 + 0.4 * ridges) + 2 * noise(@P * 0.15 + 1.3) - 1;
    float n = noise(@P * 0.3 + 7.1);
    float @pine = 1 - step(tree_line, @P.y + 3 * n);
    float @density = @pine * (0.4 + 0.6 * n) + (1 - @pine) * 0.25;
}
```

## How it runs

A snippet isn't interpreted: it's turned into ICE's own nodes and compiled with
the rest of the graph, so it costs what those nodes cost. That means:

- **Both sides of an `if` are worked out** for every element; the result
  picks between them.
- **A loop is unrolled when compiling,** so its count must be written in the
  code (at most 1,024), not come from a parameter.
- **A function is inlined** where it's called.

## A snippet

```c
float twice(float x) { return x * 2; }    // functions come first

snippet name [[ metadata ]] ( parameters )
{
    statements
}
```

### Parameters

| Written | Is | Example |
|---|---|---|
| `type name = value` | An input port, with its default | `float amount = 0.1` |
| `output type name = value` | An output port | `output int big = 0` |
| `geometry name = n` | The prims on Reference input `n` (1 if not given) | `geometry ground = 1` |
| `geometry name = get_reference(n, "path"…)` | Some of them | `geometry rocks = get_reference(1, "/set/rocks*")` |

### Metadata

Written `[[ type name = value, … ]]` after a parameter or the snippet's name:

| Metadata | On | Does |
|---|---|---|
| `string label = "Amount"` | A parameter | Its name in the Parameters |
| `float min = 0`, `float max = 1` | A parameter | Its slider range |
| `string help = "…"` | A parameter | Its tooltip |
| `string context = "face"` | The snippet | Pins its context: a different Run Over is an error |

## Types

| Type | Is |
|---|---|
| `int`, `float` | A whole number, a number. An int meeting a float is a float |
| `point`, `vector`, `normal`, `color` | Three numbers. Their role decides how `transform` treats them |
| `vector2`, `vector4` | Two, four numbers. A `vector2` is a Param UV |
| `quat` | A rotation |
| `matrix` | A 4×4 matrix |
| `geometry` | Prims on a reference input (parameters only) |
| `string` | Text, as an argument only: a context, a noise's name, a path |
| `type name[]` | A list |

There's no boolean: a comparison gives an `int`, 1 or 0, and any number other
than 0 is true.

| Written | Gives |
|---|---|
| `point(0)`, `color(0.5)` | All three parts the same |
| `point(x, y, z)` | Three parts |
| `p.x`, `c.r`, `p[0]` | A part (set it the same way: `@P.y += 1;`) |
| `a[i]` | An item of a list |
| `int(2.7)` | 2: cut towards zero. Use `round`, `floor` or `ceil` to choose |

**Lists.** Maths on a list works item by item (`distance(pts, @P)`), a single
value going with every item. `sum`, `average` and `arraylength` make one value
of a list.

## Attributes

| Written | Does |
|---|---|
| `@P` | Reads the element's `P` |
| `@P = v;`, `@P += v;` | Sets it |
| `vector @vel;` | Declares an attribute's type |
| `float @mask = 0;` | Declares and sets it |
| `@intrinsic:area` | Reads an [intrinsic](ice-data.md#intrinsics) |

- **Types come from the geometry** or a declaration. `@kept = 1;` on a new
  attribute is an error (int or float?): declare it, `int @kept;`.
- **A declared attribute not on the geometry** reads as zero until set.
- **Your own writes are seen at once;** reads of other elements (`get_data`,
  `near_points`) see the values from before the snippet ran.
- **Another context's attribute** is read with `get_data`: `@N` in a face
  snippet, where `N` is per point, is an error that says so.
- **A snippet writes only to its own element:** it doesn't add or remove
  elements.

## Other prims

A `geometry` parameter reads prims on one of the operator's numbered
**Reference** inputs. Pass it last to the functions that read other prims:

```c
snippet stick (geometry ground = 1, float weight = 1)
{
    int face; vector2 uv; point hit;
    if (closest_point_on_surface(@P, ground, face, uv, hit))
        @P = mix(@P, hit, weight);
}
```

Its **References** rows, in the Parameters, choose some of the input's prims;
wiring the port from a Get Reference does the same. Positions, normals and
vectors read on another prim come into the snippet's space.

## Operators and statements

| Operators, highest first | Are |
|---|---|
| `f(…)`, `a[i]`, `p.x` | Call, item, part |
| `-x`, `!x` | Negative, not |
| `*`, `/`, `%` | Times, divided by, remainder |
| `+`, `-` | Plus, minus |
| `<`, `<=`, `>`, `>=`, `==`, `!=` | Comparisons |
| `&&`, `\|\|` | And, or |
| `c ? a : b` | `a` where `c` holds, else `b` |
| `=`, `+=`, `-=`, `*=`, `/=`, `++`, `--` | Assignment |

A number meeting a vector is spread over it (`@P + 1`). A point minus a point is
a vector. Dividing integers gives an integer; dividing by 0 gives 0.

```c
if (c) a; else b;
for (int i = 0; i < 4; i++) { … }
float bump(float x) { return x * x * (3 - 2 * x); }
void scale(output vector v, float k) { v = v * k; }
```

Functions come before the snippet, with `output` parameters for extra results.
`return` must be a function's last statement.

## Examples

Each point moved towards the middle of its nearest points:

```c
snippet relax (float weight = 0.5, int count = 6, float radius = 0)
{
    int near[];
    float d[];
    near_points(@P, count, radius, near, d);
    point mean = average(get_data(@P, near));
    @P = mix(@P, mean, weight);
}
```

A face snippet colouring large faces:

```c
snippet big_faces [[ string context = "face" ]] (
    float threshold = 0.5,
    color paint = color(1, 0, 0)
)
{
    if (@intrinsic:area > threshold)
        @Cd = paint;
}
```

More are in the ICE add menu's **Snippets** (roughen, relax, stick, and the
binding deformers' steps), and in **File > Examples > ICE**: roughen and
relax, stick to a surface, and the binding deformers as snippets.

## Limits

- No `while`, and no loops over a count per element.
- Noise only of a position: not of one, two or four numbers, and no vector
  noise.
- No `min` and `max` of a list, no `range`, no lists made in a snippet.
- `index()` isn't available per corner.

## Credits

ISL's noises are ported from [Open Shading
Language](https://github.com/AcademySoftwareFoundation/OpenShadingLanguage)
(BSD-3-Clause, Contributors to the Open Shading Language project).
