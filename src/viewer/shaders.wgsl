// The Viewer's 3D view. Colours are linear light; the view is drawn into an
// sRGB texture, so blending happens in linear light, as Bevy drew it.

struct View {
    view_proj: mat4x4<f32>,
    eye:       vec4<f32>,
    // The picture's size in pixels (x, y).
    viewport:  vec4<f32>,
};
@group(0) @binding(0) var<uniform> view: View;

// A material's textures; a white pixel where there is none.
@group(1) @binding(0) var colour_map:   texture_2d<f32>;
@group(1) @binding(1) var emissive_map: texture_2d<f32>;
@group(1) @binding(2) var map_sampler:  sampler;
// Where each map is read from: UVs scaled (xy) then offset (zw). An
// ordinary texture is read as it is; a UDIM texture's tiles lie side by
// side in one image, 1001 at the bottom left.
struct MapPlace {
    colour:    vec4<f32>,
    emissive:  vec4<f32>,
    roughness: vec4<f32>,
};
@group(1) @binding(3) var<uniform> map_place: MapPlace;
// Read for its grey (as authored: its sRGB curve undone below).
@group(1) @binding(4) var roughness_map: texture_2d<f32>;

struct MeshIn {
    @location(0) pos:    vec3<f32>,
    @location(1) nrm:    vec3<f32>,
    @location(2) m0:     vec4<f32>,
    @location(3) m1:     vec4<f32>,
    @location(4) m2:     vec4<f32>,
    @location(5) m3:     vec4<f32>,
    @location(6) colour: vec4<f32>,
    // x: lit, y: colour map, z: emissive map, w: cut out by the colour map's alpha.
    @location(7) flags:  vec4<f32>,
    @location(8) uv:     vec2<f32>,
    // The vertex's own colour: an attribute shown, white else.
    @location(9) vcol:   vec4<f32>,
    // x: roughness, y: metallic, z: transmission, w: roughness map.
    @location(10) shade: vec4<f32>,
};

struct MeshOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) nrm:    vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) flags:  vec4<f32>,
    @location(3) uv:     vec2<f32>,
    @location(4) shade:  vec4<f32>,
    @location(5) world:  vec3<f32>,
};

fn mesh_out(v: MeshIn) -> MeshOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var o: MeshOut;
    let world = m * vec4<f32>(v.pos, 1.0);
    o.clip = view.view_proj * world;
    o.world = world.xyz;
    o.shade = v.shade;
    // Normals by the cofactor matrix (the inverse transpose up to its scale):
    // right under scaling that differs along the axes, as `m` alone is not.
    let a = m[0].xyz;
    let b = m[1].xyz;
    let c = m[2].xyz;
    o.nrm = mat3x3<f32>(cross(b, c), cross(c, a), cross(a, b)) * v.nrm;
    o.colour = v.colour * v.vcol;
    o.flags = v.flags;
    o.uv = v.uv;
    return o;
}

@vertex
fn vs_mesh(v: MeshIn) -> MeshOut {
    return mesh_out(v);
}

@fragment
fn fs_mesh(i: MeshOut) -> @location(0) vec4<f32> {
    // Textures are read before any branch: sampling needs every pixel of a
    // quad to take the same path.
    let colour_uv = i.uv * map_place.colour.xy + map_place.colour.zw;
    let emissive_uv = i.uv * map_place.emissive.xy + map_place.emissive.zw;
    let tex = mix(vec4<f32>(1.0), textureSample(colour_map, map_sampler, colour_uv), i.flags.y);
    let glow = textureSample(emissive_map, map_sampler, emissive_uv).rgb * i.flags.z;
    let rough_uv = i.uv * map_place.roughness.xy + map_place.roughness.zw;
    let rough_tex = textureSample(roughness_map, map_sampler, rough_uv).r;
    let base = i.colour * tex;
    if i.flags.w > 0.5 && base.a < 0.5 {
        discard;
    }
    if i.flags.x < 0.5 {
        return base;
    }
    // A key light and the sky, lighting both sides alike.
    let len = length(i.nrm);
    let n = select(vec3<f32>(0.0, 1.0, 0.0), i.nrm / len, len > 1e-8);
    let light = normalize(vec3<f32>(0.4, 0.8, 0.45));
    let key = abs(dot(n, light));
    let sky = 0.5 + 0.5 * abs(n.y);
    let lit = base.rgb * (0.22 + 0.18 * sky + 0.6 * key) + glow;
    // The key light's highlight, as broad and as faint as the surface is
    // rough: Blinn-Phong normalised, the normal turned to the eye (both sides
    // are lit alike). A dielectric's 4%, the colour's for a metal.
    let to_eye = normalize(view.eye.xyz - i.world);
    let facing = select(-n, n, dot(n, to_eye) >= 0.0);
    let rough = mix(i.shade.x, srgb_to_data(rough_tex), i.shade.w);
    let a = max(rough * rough, 0.02);
    let power = clamp(2.0 / (a * a) - 2.0, 1.0, 4096.0);
    let half_way = normalize(light + to_eye);
    let peak = (power + 8.0) / 25.13274;
    let spec = pow(max(dot(facing, half_way), 0.0), power) * min(peak, 40.0)
        * max(dot(facing, light), 0.0);
    let f0 = mix(vec3<f32>(0.04), base.rgb, i.shade.y);
    // None at all for what has no material (`PLAIN`: roughness 1, no map).
    let plain = i.shade.x >= 0.999 && i.shade.w < 0.5;
    let highlight = select(f0 * spec, vec3<f32>(0.0), plain);
    // A highlight on glass stays as bright where the glass is see-through.
    let alpha = clamp(base.a + max(highlight.r, max(highlight.g, highlight.b)) * i.shade.z, 0.0, 1.0);
    return vec4<f32>(lit + highlight, alpha);
}

// A value stored on sRGB's curve, back as it was authored (a roughness map
// is data, but every texture is read as colour).
fn srgb_to_data(x: f32) -> f32 {
    return select(1.055 * pow(x, 1.0 / 2.4) - 0.055, x * 12.92, x <= 0.0031308);
}

// Polygon edges: a mesh's edges drawn at each of its copies, as the surfaces
// are. A little towards the camera, in proportion to the distance, so an
// edge wins over the surface it lies on.
@vertex
fn vs_edge(v: MeshIn) -> MeshOut {
    var o = mesh_out(v);
    o.clip.z = o.clip.z * 1.002;
    return o;
}

struct LineIn {
    @location(0) pos:    vec3<f32>,
    @location(1) colour: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

fn line_out(v: LineIn) -> LineOut {
    var o: LineOut;
    o.clip = view.view_proj * vec4<f32>(v.pos, 1.0);
    o.colour = v.colour;
    return o;
}

@vertex
fn vs_line(v: LineIn) -> LineOut {
    return line_out(v);
}

// A line on its surface (Edit Poly's wireframe): a little towards the
// camera, in proportion to the distance.
@vertex
fn vs_line_raised(v: LineIn) -> LineOut {
    var o = line_out(v);
    o.clip.z = o.clip.z * 1.002;
    return o;
}

@fragment
fn fs_line(i: LineOut) -> @location(0) vec4<f32> {
    return i.colour;
}

// Edit Poly's vertices: a round dot of a fixed size in pixels, facing the
// camera, hidden by the surfaces in front of it. Each dot is a quad of two
// triangles made from its corner number.
struct PointIn {
    @builtin(vertex_index) corner: u32,
    @location(0) pos:    vec3<f32>,
    @location(1) colour: vec4<f32>,
    // Radius, in pixels.
    @location(2) size:   f32,
};

struct PointOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) colour: vec4<f32>,
    @location(1) uv:     vec2<f32>,
};

@vertex
fn vs_point(v: PointIn) -> PointOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = corners[v.corner];
    var o: PointOut;
    o.clip = view.view_proj * vec4<f32>(v.pos, 1.0);
    // On its surface, a little towards the camera.
    o.clip.z = o.clip.z * 1.004;
    o.clip = vec4<f32>(o.clip.xy + c * v.size * 2.0 / view.viewport.xy * o.clip.w, o.clip.zw);
    o.colour = v.colour;
    o.uv = c;
    return o;
}

@fragment
fn fs_point(i: PointOut) -> @location(0) vec4<f32> {
    let d = length(i.uv);
    if d > 1.0 {
        discard;
    }
    // A dark rim, so a dot reads on any surface.
    if d > 0.7 {
        return vec4<f32>(0.01, 0.01, 0.012, 0.85);
    }
    return i.colour;
}

// Curves as ribbons (Curve Shading): each point of a curve twice, one each
// side, its tangent where the normal goes, in the first UV its side times
// one plus its half width, in the second its place along the curve (0 root,
// 1 tip). Turned to the eye here, at least a pixel wide.
@vertex
fn vs_ribbon(v: MeshIn) -> MeshOut {
    let m = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let world = (m * vec4<f32>(v.pos, 1.0)).xyz;
    let t_len = length((m * vec4<f32>(v.nrm, 0.0)).xyz);
    let t = select(vec3<f32>(0.0, 1.0, 0.0), (m * vec4<f32>(v.nrm, 0.0)).xyz / t_len, t_len > 1e-8);
    let to_eye = normalize(view.eye.xyz - world);
    var across = cross(t, to_eye);
    if length(across) < 1e-6 {
        across = cross(t, vec3<f32>(0.0, 1.0, 0.0));
    }
    across = normalize(across);
    let side = sign(v.uv.x);
    var half = (abs(v.uv.x) - 1.0) * length(m[0].xyz);
    // Hair thinner than a pixel is drawn a pixel wide covering only its
    // share of it (alpha to coverage): the share, 1 for wider.
    var cover = 1.0;
    // A pixel wide at least: how many pixels a unit across makes here.
    let c0 = view.view_proj * vec4<f32>(world, 1.0);
    let c1 = view.view_proj * vec4<f32>(world + across, 1.0);
    if c0.w > 1e-6 && c1.w > 1e-6 {
        let px = length((c1.xy / c1.w - c0.xy / c0.w) * view.viewport.xy * 0.5);
        // At least a pixel wide; flat ones (shade.w, guides and spines)
        // that many pixels.
        // (Guides and spines: their colour's alpha, from the vertices, the
        // share of that width: lower clump levels' spines are thinner.)
        let least = select(0.5, 0.5 * v.shade.w * select(1.0, v.vcol.a, v.vcol.a > 0.0), v.shade.w > 0.0);
        if v.shade.w <= 0.0 {
            // Never quite gone: a lone far hair still shows a little.
            cover = clamp(2.0 * half * px, 0.15, 1.0);
        }
        half = max(half, least / max(px, 1e-6));
    }
    let p = world + across * side * half;
    var o: MeshOut;
    o.clip = view.view_proj * vec4<f32>(p, 1.0);
    o.world = p;
    o.nrm = t;
    o.colour = v.colour * v.vcol;
    o.flags = v.flags;
    o.uv = vec2<f32>(side, v.uv.y);
    o.shade = v.shade;
    // Hair (shade.w 0): its pixel share, as shade.w below 0.
    if v.shade.w <= 0.0 {
        o.shade.w = -cover;
    }
    return o;
}

// Hair lit along its tangent (Kajiya-Kay: bright where the light is square
// to the strand, a highlight where the half-way vector is), rounder across
// the ribbon, darker towards the root. The shade: x the highlight's
// strength, y its power (broad when low), z how much darker at the root.
struct RibbonOut {
    @location(0) colour: vec4<f32>,
    @builtin(sample_mask) mask: u32,
};

// A number from 0 to 1, from three.
fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Hair thinner than a pixel covers its share of the pixel's samples (of
// SAMPLES, 4), which samples picked at random for each fragment, so hairs
// overlapping in a pixel fill different ones and add up as real hair does
// when far away, rather than all covering the same.
fn hair_mask(cover: f32, at: vec4<f32>, world: vec3<f32>) -> u32 {
    let a = hash3(vec3<f32>(at.xy, world.x * 97.0 + world.y * 61.0 + world.z * 37.0));
    let b = hash3(vec3<f32>(at.yx * 1.37, world.z * 53.0 - world.x * 29.0));
    let n = u32(clamp(floor(cover * 4.0 + a), 0.0, 4.0));
    let all = (1u << n) - 1u;
    let turn = u32(b * 4.0) & 3u;
    return ((all << turn) | (all >> (4u - turn))) & 15u;
}

@fragment
fn fs_ribbon(i: MeshOut) -> RibbonOut {
    var o: RibbonOut;
    o.mask = 0xFFFFFFFFu;
    // Flat: guides and spines, in their colour.
    if i.shade.w > 0.0 {
        o.colour = vec4<f32>(i.colour.rgb, 1.0);
        return o;
    }
    let t = normalize(i.nrm);
    let to_eye = normalize(view.eye.xyz - i.world);
    let light = normalize(vec3<f32>(0.4, 0.8, 0.45));
    let tl = dot(t, light);
    let diffuse = sqrt(max(1.0 - tl * tl, 0.0));
    let half_way = normalize(light + to_eye);
    let th = dot(t, half_way);
    let spec = pow(sqrt(max(1.0 - th * th, 0.0)), max(i.shade.y, 1.0));
    let round = sqrt(max(1.0 - i.uv.x * i.uv.x, 0.0));
    let root = mix(1.0 - i.shade.z, 1.0, smoothstep(0.0, 0.6, i.uv.y));
    let base = i.colour.rgb;
    let lit = base * (0.2 + 0.8 * diffuse * (0.55 + 0.45 * round)) * root + vec3<f32>(i.shade.x * spec * round);
    // How much of the pixel it covers.
    let cover = select(1.0, -i.shade.w, i.shade.w < 0.0);
    o.colour = vec4<f32>(lit, 1.0);
    if cover < 1.0 {
        o.mask = hair_mask(cover, i.clip, i.world);
    }
    return o;
}
