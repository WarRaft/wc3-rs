'use strict'

/**
 * Draws a terrain as the editor's process worked it out (see
 * `editor/src/terrain.rs`): no tile is worked out here. The ground is a
 * quad per tile, its corners' heights fetched from a texture; its colour
 * the tile's up to four ground layers, each over the one before through
 * its blend mask (HiveWE's `terrain.frag`), lit by its ground's normal.
 * No ground under a cliff or a ramp: their models (the process placed
 * them) stand there, each vertex lifted by the ground under it (HiveWE's
 * `cliff.vert`), in its cliff type's texture.
 * The water is a quad per tile with water at a corner, at the water's
 * level, its colour by depth between the tileset's shallow and deep
 * colours, its texture animated.
 */
const EditorTerrain = (() => {
    // The brush under the mouse, over the ground and the cliffs.
    const BRUSH_GLSL = `uniform vec4 u_brush;
uniform ivec4 u_pathingBrush;
uniform uint u_mask[16];
uniform int u_maskN;
bool brushTakes(vec2 off) {
    int shape = int(u_brush.w + 0.5) % 4;
    float r = u_brush.z;
    vec2 a = abs(off);
    if (shape == 0) return length(off) <= r + 1e-4;
    if (shape == 2) return a.x + a.y <= r + 1e-4;
    if (max(a.x, a.y) > r + 1e-4) return false;
    if (shape == 1) return true;
    if (u_maskN <= 0) return false;
    ivec2 m = clamp(ivec2(floor((off + r) / (2.0 * r) * float(u_maskN))), ivec2(0), ivec2(u_maskN - 1));
    return ((u_mask[m.y] >> uint(m.x)) & 1u) != 0u;
}
vec3 drawBrush(vec3 c, vec2 pos) {
    if (u_pathingBrush.z > 0) {
        ivec2 cell = ivec2(floor(pos * 4.0));
        ivec2 rel = cell - u_pathingBrush.xy;
        int n = u_pathingBrush.z;
        if (rel.x >= 0 && rel.y >= 0 && rel.x < n && rel.y < n) {
            float mid = float(n - 1) * 0.5;
            vec2 d = abs(vec2(rel) - vec2(mid));
            float dist = u_pathingBrush.w == 1 ? max(d.x, d.y) : u_pathingBrush.w == 2 ? d.x + d.y : length(d);
            if (u_pathingBrush.w == 3) {
                ivec2 m = rel * u_maskN / n;
                if (u_maskN > 0 && ((u_mask[m.y] >> uint(m.x)) & 1u) != 0u) c = mix(c, vec3(0.0, 1.0, 0.0), 0.5);
            } else if (dist <= float(n / 2) + 1e-4) c = mix(c, vec3(0.0, 1.0, 0.0), 0.5);
        }
    } else if (u_brush.z > 0.0) {
        // What it takes (edit::Brush::reach): the corners in its reach, a
        // square round each, or (4 added to its shape) the cells; their
        // edge drawn, not the shape's.
        float corner = u_brush.w < 3.5 ? 0.5 : 0.0;
        vec2 q = pos + corner;
        vec2 at = floor(q) + 0.5 - corner - u_brush.xy;
        bool on = brushTakes(at);
        if (on) c = mix(c, vec3(0.2, 1.0, 0.4), 0.12);
        vec2 f = q - floor(q);
        vec2 px = max(fwidth(pos), vec2(1e-4));
        float d = 1e3;
        if (brushTakes(at + vec2(-1.0, 0.0)) != on) d = min(d, f.x / px.x);
        if (brushTakes(at + vec2(1.0, 0.0)) != on) d = min(d, (1.0 - f.x) / px.x);
        if (brushTakes(at + vec2(0.0, -1.0)) != on) d = min(d, f.y / px.y);
        if (brushTakes(at + vec2(0.0, 1.0)) != on) d = min(d, (1.0 - f.y) / px.y);
        c = mix(c, vec3(0.2, 1.0, 0.4), (1.0 - clamp(d - 0.5, 0.0, 1.0)) * 0.9);
    }
    return c;
}`

    /**
     * The shadow map laid as the game lays it (Terrain_DrawPieceFog
     * 0x6F75ED60): a texture of 16 by 16 cells over each 4 by 4 tiles
     * (its middle 15 of them: u = x * 0.9375 + 0.0390625), smooth inside
     * it, each cell a colour over the lit ground.
     */
    const SHADOW_GLSL = `uniform sampler2D u_shadows;
uniform bool u_showShadows;
vec4 shadowCell(ivec2 cell) {
    return any(greaterThanEqual(cell, textureSize(u_shadows, 0))) ? vec4(0.0) : texelFetch(u_shadows, cell, 0);
}
vec3 shadowed(vec3 c, vec2 pos) {
    if (!u_showShadows || any(lessThan(pos, vec2(0.0)))) return c;
    vec2 piece = floor(pos / 4.0);
    vec2 t = (pos - piece * 4.0) * 3.75 + 0.125;
    ivec2 from = ivec2(piece) * 16;
    ivec2 a = ivec2(t);
    ivec2 b = min(a + 1, 15);
    vec2 f = fract(t);
    vec4 s = mix(mix(shadowCell(from + a), shadowCell(from + ivec2(b.x, a.y)), f.x), mix(shadowCell(from + ivec2(a.x, b.y)), shadowCell(from + b), f.x), f.y);
    return mix(c, s.rgb, s.a);
}`

    const GROUND_VS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp usampler2D;
uniform mat4 u_mvp;
uniform ivec2 u_size;
uniform sampler2D u_heights;
uniform sampler2D u_ground;
uniform usampler2D u_tiles;
uniform usampler2D u_corners;
uniform usampler2D u_tileFlags;
out vec2 v_uv;
flat out uvec4 v_tex;
out vec3 v_normal;
out vec2 v_pos;
out float v_boundary;
out float v_dist;
out vec3 v_at;
uniform vec3 u_eye;
const vec2 P[6] = vec2[6](vec2(1, 1), vec2(0, 1), vec2(0, 0), vec2(0, 0), vec2(1, 0), vec2(1, 1));
void main() {
    int tw = u_size.x - 1;
    ivec2 tile = ivec2(gl_InstanceID % tw, gl_InstanceID / tw);
    vec2 p = P[gl_VertexID];
    ivec2 c = tile + ivec2(p);
    float z = texelFetch(u_heights, c, 0).r;
    float hL = texelFetch(u_ground, ivec2(max(c.x - 1, 0), c.y), 0).r;
    float hR = texelFetch(u_ground, ivec2(min(c.x + 1, u_size.x - 1), c.y), 0).r;
    float hD = texelFetch(u_ground, ivec2(c.x, max(c.y - 1, 0)), 0).r;
    float hU = texelFetch(u_ground, ivec2(c.x, min(c.y + 1, u_size.y - 1)), 0).r;
    v_normal = normalize(vec3(hL - hR, hD - hU, 2.0));
    v_uv = vec2(p.x, 1.0 - p.y);
    v_tex = texelFetch(u_tiles, tile, 0);
    v_pos = vec2(c);
    uint flags = texelFetch(u_corners, c, 0).r;
    v_boundary = (flags & 6u) != 0u ? 1.0 : 0.0;
    // No ground under a cliff or a ramp's side, but on a ramp
    // (terrain::tile::has_ground).
    uint tf = texelFetch(u_tileFlags, tile, 0).r;
    bool ground = (tf & 8u) == 0u && ((tf & 5u) == 0u || (tf & 2u) != 0u);
    v_at = vec3(vec2(c), z);
    v_dist = distance(v_at, u_eye) * 128.0;
    gl_Position = ground ? u_mvp * vec4(vec2(c), z, 1.0) : vec4(2.0, 0.0, 0.0, 1.0);
}`

    const GROUND_FS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2DArray;
uniform sampler2DArray u_layers;
uniform uint u_first[64];
uniform vec3 u_light;
${EditorLight.GLSL}
${SHADOW_GLSL}
uniform bool u_grid;
${BRUSH_GLSL}
uniform highp usampler2D u_pathing;
uniform highp usampler2D u_destructables;
uniform bool u_showDestructables;
uniform bool u_showFootprints;
uniform highp usampler2D u_spot;
uniform ivec4 u_spotAt;
uniform sampler2D u_regions;
uniform bool u_showPathing;
uniform bool u_showRegions;
// The pathing's colours as the game's pathing textures draw them (red no
// walking, green no flying, blue no building), half over (with the
// destructables' when they're shown); the regions' picture over that.
vec3 overlays(vec3 c, vec2 pos) {
    ivec2 cell = ivec2(floor(pos * 4.0));
    if (u_showPathing) {
        ivec2 size = textureSize(u_pathing, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size))) {
            uint f = texelFetch(u_pathing, cell, 0).r;
            // What the destructables lay when they stand: their flags
            // over, a bridge's deck (1) walked on.
            if (u_showDestructables) {
                uint d = texelFetch(u_destructables, cell, 0).r;
                if ((d & 1u) != 0u) f &= ~2u;
                f |= d & 14u;
            }
            vec3 p = vec3((f & 2u) >> 1, (f & 4u) >> 2, (f & 8u) >> 3);
            if ((f & 14u) != 0u) c = mix(c, p, 0.5);
        }
    }
    // While a thing with a footprint is placed: what the others cover,
    // and what it would (green, red where it can't, one of a brush's too).
    if (u_showFootprints) {
        ivec2 size = textureSize(u_destructables, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size)) && (texelFetch(u_destructables, cell, 0).r & 48u) != 0u) c = mix(c, vec3(1.0, 0.6, 0.0), 0.4);
        ivec2 rel = cell - u_spotAt.xy;
        if (all(greaterThanEqual(rel, ivec2(0))) && all(lessThan(rel, textureSize(u_spot, 0))) && texelFetch(u_spot, rel, 0).r != 0u) c = mix(c, u_spotAt.z != 0 && texelFetch(u_spot, rel, 0).r == 1u ? vec3(0.1, 1.0, 0.2) : vec3(1.0, 0.0, 0.0), 0.6);
    }
    if (u_showRegions) {
        ivec2 size = textureSize(u_regions, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size))) {
            vec4 r = texelFetch(u_regions, cell, 0);
            c = mix(c, r.rgb / max(r.a, 0.001), r.a);
        }
    }
    return c;
}
in vec2 v_uv;
flat in uvec4 v_tex;
in vec3 v_normal;
in vec2 v_pos;
in float v_boundary;
in float v_dist;
in vec3 v_at;
out vec4 color;
// Drawn again over what's under the see-through ground: only what the
// editor shows on it (the grid, the brush, the pathing, the regions).
uniform bool u_marks;
// The ground so far \`c\` (its colour times its alpha), a layer of a tile
// under it. As the game draws them (Game.dll 1.26a Terrain_DrawTiles
// 0x6F751D20): the map's first tile without its alpha, the others blended
// by theirs, nothing where it's under 4 of 255.
vec4 under(vec4 c, uint e) {
    uint t = e & 0xFFFFu;
    if (t == 0xFFFFu) return c;
    vec4 l = texture(u_layers, vec3(v_uv, float(u_first[t] + (e >> 16))));
    if (t == 0u) l.a = 1.0;
    if (l.a < 4.0 / 255.0) return c;
    return c + (1.0 - c.a) * vec4(l.rgb * l.a, l.a);
}
vec3 marks(vec3 c) {
    c = drawBrush(overlays(c, v_pos), v_pos);
    if (u_grid) {
        vec2 g = abs(fract(v_pos - 0.5) - 0.5) / fwidth(v_pos);
        c = mix(c, vec3(1.0), (1.0 - clamp(min(g.x, g.y), 0.0, 1.0)) * 0.25);
    }
    return c;
}
void main() {
    color = under(under(under(under(vec4(0.0), v_tex.a), v_tex.b), v_tex.g), v_tex.r);
    if (u_marks) {
        if (color.a > 0.0) discard;
        // How much they cover: what black and white under them differ by.
        vec3 c = marks(vec3(0.0));
        float a = 1.0 - dot(marks(vec3(1.0)) - c, vec3(1.0 / 3.0));
        if (a < 0.004) discard;
        color = vec4(c, a);
        return;
    }
    if (color.a == 0.0) discard;
    float alpha = color.a;
    color.rgb /= alpha;
    color.rgb = lit(color.rgb, v_normal, clamp((dot(-u_light, normalize(v_normal)) + 1.0) * 0.5, 0.0, 1.0), v_at, v_at.xy);
    color.rgb = shadowed(color.rgb, v_pos);
    color.rgb *= 1.0 - 0.55 * v_boundary;
    color.rgb = marks(color.rgb);
    color = vec4(fogged(color.rgb, v_dist) * alpha, alpha);
}`

    const CLIFF_VS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec3 a_normal;
layout(location = 3) in vec4 a_inst;
uniform mat4 u_mvp;
uniform ivec2 u_size;
uniform sampler2D u_ground;
out vec3 v_uv;
out vec3 v_normal;
out vec2 v_pos;
out float v_dist;
out vec3 v_at;
uniform vec3 u_eye;
float ground(ivec2 c) { return texelFetch(u_ground, clamp(c, ivec2(0), u_size - 1), 0).r; }
// Between the corners as the game does it (Game.dll 1.26a 0x6F741250).
float groundAt(vec2 p) {
    ivec2 c = ivec2(floor(p));
    vec2 f = p - floor(p);
    return mix(mix(ground(c), ground(c + ivec2(1, 0)), f.x), mix(ground(c + ivec2(0, 1)), ground(c + ivec2(1, 1)), f.x), f.y);
}
void main() {
    // The models lie a quarter turn round (HiveWE's cliff.vert).
    vec3 p = vec3(a_pos.y, -a_pos.x, a_pos.z) / 128.0 + a_inst.xyz;
    ivec2 c = ivec2(p.xy);
    vec3 terrain = normalize(vec3(ground(c - ivec2(1, 0)) - ground(c + ivec2(1, 0)), ground(c - ivec2(0, 1)) - ground(c + ivec2(0, 1)), 2.0));
    vec3 n = vec3(a_normal.y, -a_normal.x, a_normal.z);
    v_normal = normalize(vec3(n.xy + terrain.xy, n.z * terrain.z));
    float lift = groundAt(p.xy);
    v_uv = vec3(a_uv, a_inst.w);
    v_pos = p.xy;
    v_at = vec3(p.xy, p.z + lift);
    v_dist = distance(v_at, u_eye) * 128.0;
    gl_Position = u_mvp * vec4(p.xy, p.z + lift, 1.0);
}`

    const CLIFF_FS = `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_cliffs;
uniform vec3 u_light;
${EditorLight.GLSL}
${SHADOW_GLSL}
${BRUSH_GLSL}
uniform highp usampler2D u_pathing;
uniform highp usampler2D u_destructables;
uniform bool u_showDestructables;
uniform bool u_showFootprints;
uniform highp usampler2D u_spot;
uniform ivec4 u_spotAt;
uniform sampler2D u_regions;
uniform bool u_showPathing;
uniform bool u_showRegions;
// The pathing's colours as the game's pathing textures draw them (red no
// walking, green no flying, blue no building), half over (with the
// destructables' when they're shown); the regions' picture over that.
vec3 overlays(vec3 c, vec2 pos) {
    ivec2 cell = ivec2(floor(pos * 4.0));
    if (u_showPathing) {
        ivec2 size = textureSize(u_pathing, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size))) {
            uint f = texelFetch(u_pathing, cell, 0).r;
            // What the destructables lay when they stand: their flags
            // over, a bridge's deck (1) walked on.
            if (u_showDestructables) {
                uint d = texelFetch(u_destructables, cell, 0).r;
                if ((d & 1u) != 0u) f &= ~2u;
                f |= d & 14u;
            }
            vec3 p = vec3((f & 2u) >> 1, (f & 4u) >> 2, (f & 8u) >> 3);
            if ((f & 14u) != 0u) c = mix(c, p, 0.5);
        }
    }
    // While a thing with a footprint is placed: what the others cover,
    // and what it would (green, red where it can't, one of a brush's too).
    if (u_showFootprints) {
        ivec2 size = textureSize(u_destructables, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size)) && (texelFetch(u_destructables, cell, 0).r & 48u) != 0u) c = mix(c, vec3(1.0, 0.6, 0.0), 0.4);
        ivec2 rel = cell - u_spotAt.xy;
        if (all(greaterThanEqual(rel, ivec2(0))) && all(lessThan(rel, textureSize(u_spot, 0))) && texelFetch(u_spot, rel, 0).r != 0u) c = mix(c, u_spotAt.z != 0 && texelFetch(u_spot, rel, 0).r == 1u ? vec3(0.1, 1.0, 0.2) : vec3(1.0, 0.0, 0.0), 0.6);
    }
    if (u_showRegions) {
        ivec2 size = textureSize(u_regions, 0);
        if (all(greaterThanEqual(cell, ivec2(0))) && all(lessThan(cell, size))) {
            vec4 r = texelFetch(u_regions, cell, 0);
            c = mix(c, r.rgb / max(r.a, 0.001), r.a);
        }
    }
    return c;
}
in vec3 v_uv;
in vec3 v_normal;
in vec2 v_pos;
in float v_dist;
in vec3 v_at;
out vec4 color;
void main() {
    color = texture(u_cliffs, v_uv);
    // As the ground's layers (Terrain_DrawPieceCliffs 0x6F75CA30).
    float alpha = color.a;
    if (alpha < 4.0 / 255.0) discard;
    color.rgb = lit(color.rgb, v_normal, clamp((dot(-u_light, normalize(v_normal)) + 1.0) * 0.5, 0.0, 1.0), v_at, v_at.xy);
    color.rgb = shadowed(color.rgb, v_pos);
    color.rgb = overlays(color.rgb, v_pos);
    color.rgb = drawBrush(color.rgb, v_pos);
    color = vec4(fogged(color.rgb, v_dist) * alpha, alpha);
}`

    /**
     * A picture laid on the ground's cells it reaches (Terrain_MakeCover
     * 0x6F75A7B0): a unit's or an item's shadow, 3 units over them; a
     * building's splat, 0.8, lit as the ground, the shadows over it.
     */
    const IMAGE_VS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
layout(location = 0) in vec2 a_cell;
layout(location = 1) in vec4 a_rect;
layout(location = 2) in vec2 a_look;
layout(location = 3) in vec4 a_color;
uniform bool u_splat;
uniform sampler2D u_ground;
uniform mat4 u_mvp;
uniform ivec2 u_size;
uniform sampler2D u_heights;
uniform sampler2D u_water;
uniform vec3 u_eye;
out vec2 v_uv;
out float v_dist;
flat out float v_layer;
flat out vec4 v_color;
out vec3 v_normal;
out vec3 v_at;
float ground(ivec2 c) { return texelFetch(u_ground, clamp(c, ivec2(0), u_size - 1), 0).r; }
const vec2 P[6] = vec2[6](vec2(1, 1), vec2(0, 1), vec2(0, 0), vec2(0, 0), vec2(1, 0), vec2(1, 1));
void main() {
    vec2 at = a_cell + P[gl_VertexID];
    ivec2 c = clamp(ivec2(at), ivec2(0), u_size - 1);
    float z = texelFetch(u_heights, c, 0).r;
    if (a_look.y > 0.0) z = max(z, texelFetch(u_water, c, 0).r);
    z += (u_splat ? 0.8 : 3.0) / 128.0;
    v_normal = normalize(vec3(ground(c - ivec2(1, 0)) - ground(c + ivec2(1, 0)), ground(c - ivec2(0, 1)) - ground(c + ivec2(0, 1)), 2.0));
    v_color = a_color;
    v_at = vec3(at, z);
    v_uv = (at - a_rect.xy) / a_rect.zw;
    v_layer = a_look.x;
    v_dist = distance(vec3(at, z), u_eye) * 128.0;
    gl_Position = u_mvp * vec4(at, z, 1.0);
}`

    const IMAGE_FS = `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_images;
uniform bool u_splat;
uniform vec3 u_light;
${EditorLight.GLSL}
${SHADOW_GLSL}
in vec2 v_uv;
in float v_dist;
flat in float v_layer;
flat in vec4 v_color;
in vec3 v_normal;
in vec3 v_at;
out vec4 color;
void main() {
    vec4 t = texture(u_images, vec3(v_uv.x, 1.0 - v_uv.y, v_layer));
    if (any(lessThan(v_uv, vec2(0.0))) || any(greaterThan(v_uv, vec2(1.0)))) discard;
    color = t * v_color;
    if (color.a < 4.0 / 255.0) discard;
    if (u_splat) color.rgb = shadowed(lit(color.rgb, v_normal, clamp((dot(-u_light, normalize(v_normal)) + 1.0) * 0.5, 0.0, 1.0), v_at, v_at.xy), v_at.xy);
    color.rgb = fogged(color.rgb, v_dist);
}`

    const WATER_VS = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp usampler2D;
uniform mat4 u_mvp;
uniform ivec2 u_size;
uniform sampler2D u_heights;
uniform sampler2D u_water;
uniform usampler2D u_corners;
uniform vec4 u_colors[4];
out vec2 v_uv;
out vec4 v_color;
const vec2 P[6] = vec2[6](vec2(1, 1), vec2(0, 1), vec2(0, 0), vec2(0, 0), vec2(1, 0), vec2(1, 1));
const float MIN_DEPTH = 10.0 / 128.0;
const float DEEP = 64.0 / 128.0;
const float MAX_DEPTH = 72.0 / 128.0;
bool wet(ivec2 c) { return (texelFetch(u_corners, c, 0).r & 1u) != 0u; }
void main() {
    int tw = u_size.x - 1;
    ivec2 tile = ivec2(gl_InstanceID % tw, gl_InstanceID / tw);
    bool any = wet(tile) || wet(tile + ivec2(1, 0)) || wet(tile + ivec2(0, 1)) || wet(tile + ivec2(1, 1));
    vec2 p = P[gl_VertexID];
    ivec2 c = tile + ivec2(p);
    float water = texelFetch(u_water, c, 0).r;
    float ground = texelFetch(u_heights, c, 0).r;
    float value = clamp(water - ground, 0.0, 1.0);
    if (value <= DEEP) {
        value = max(0.0, value - MIN_DEPTH) / (DEEP - MIN_DEPTH);
        v_color = mix(u_colors[0], u_colors[1], value);
    } else {
        value = clamp(value - DEEP, 0.0, MAX_DEPTH - DEEP) / (MAX_DEPTH - DEEP);
        v_color = mix(u_colors[2], u_colors[3], value);
    }
    v_uv = vec2(p.x, 1.0 - p.y);
    gl_Position = any ? u_mvp * vec4(vec2(c), water, 1.0) : vec4(2.0, 0.0, 0.0, 1.0);
}`

    const WATER_FS = `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_frames;
uniform float u_frame;
uniform bool u_textured;
in vec2 v_uv;
in vec4 v_color;
out vec4 color;
void main() {
    vec4 t = u_textured ? texture(u_frames, vec3(v_uv, u_frame)) : vec4(1.0);
    color = t * v_color;
}`

    /** The light's direction, the ground's and the cliffs'. */
    const LIGHT = [-0.3, -0.3, -0.25].map(v => v / Math.hypot(0.3, 0.3, 0.25))

    function program(gl, vs, fs) {
        const shader = (type, src) => {
            const s = gl.createShader(type)
            gl.shaderSource(s, src)
            gl.compileShader(s)
            if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s))
            return s
        }
        const p = gl.createProgram()
        gl.attachShader(p, shader(gl.VERTEX_SHADER, vs))
        gl.attachShader(p, shader(gl.FRAGMENT_SHADER, fs))
        gl.linkProgram(p)
        if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p))
        const uniforms = {}
        const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS)
        for (let i = 0; i < n; i++) {
            const name = gl.getActiveUniform(p, i).name.replace(/\[0\]$/, '')
            uniforms[name] = gl.getUniformLocation(p, name)
        }
        return {program: p, uniforms}
    }

    /** A 2D texture of one channel per corner, read with texelFetch. */
    function dataTexture(gl, internal, format, type, w, h, data) {
        const t = gl.createTexture()
        gl.bindTexture(gl.TEXTURE_2D, t)
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
        gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, format, type, data)
        for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST)
        for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE)
        return t
    }

    function arrayTexture(gl, size, count, rgba, wrap) {
        const t = gl.createTexture()
        gl.bindTexture(gl.TEXTURE_2D_ARRAY, t)
        gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4)
        gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, gl.RGBA8, size, size, count, 0, gl.RGBA, gl.UNSIGNED_BYTE, rgba)
        gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
        gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
        for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D_ARRAY, k, wrap)
        gl.generateMipmap(gl.TEXTURE_2D_ARRAY)
        return t
    }

    /**
     * The heights' Gaussian pyramid (Burt and Adelson's): level 0 the
     * corners' heights, each next level the last convolved with the
     * binomial kernel [1 4 6 4 1] / 16 (a Gaussian of deviation 1 in its
     * samples) and taken every second sample. Level k is the heights
     * convolved with a Gaussian of deviation sqrt((4^k - 1) / 3) cells
     * (the deviations of its steps added in quadrature, each step's twice
     * the last's), sampled every 2^k cells. `at` reads the level whose
     * deviation is the one asked, between two levels linearly (a
     * continuous level, as a texture's trilinear mip).
     */
    class HeightPyramid {
        constructor(heights, w, h) {
            this.levels = [{w, h, data: Float32Array.from(heights)}]
            for (let last = this.levels[0]; last.w > 1 || last.h > 1;) {
                last = HeightPyramid.reduce(last)
                this.levels.push(last)
            }
        }

        /** One level down: blurred along x, then y (the kernel's separable), every second sample kept. */
        static reduce({w, h, data}) {
            const K = [1 / 16, 4 / 16, 6 / 16, 4 / 16, 1 / 16]
            const clamp = (v, n) => v < 0 ? 0 : v >= n ? n - 1 : v
            const nw = Math.ceil(w / 2)
            const nh = Math.ceil(h / 2)
            const rows = new Float32Array(nw * h)
            for (let y = 0; y < h; y++) {
                for (let i = 0; i < nw; i++) {
                    let s = 0
                    for (let k = -2; k <= 2; k++) s += K[k + 2] * data[y * w + clamp(2 * i + k, w)]
                    rows[y * nw + i] = s
                }
            }
            const out = new Float32Array(nw * nh)
            for (let j = 0; j < nh; j++) {
                for (let i = 0; i < nw; i++) {
                    let s = 0
                    for (let k = -2; k <= 2; k++) s += K[k + 2] * rows[clamp(2 * j + k, h) * nw + i]
                    out[j * nw + i] = s
                }
            }
            return {w: nw, h: nh, data: out}
        }

        /** Level `k` at `(x, y)` (cells): between its samples, bilinearly (an axis one sample long: that one). */
        sample(k, x, y) {
            const {w, h, data} = this.levels[k]
            const axis = (c, n) => {
                const u = Math.max(0, Math.min(n - 1, c / 2 ** k))
                const i = Math.min(Math.max(0, n - 2), Math.floor(u))
                return [i, Math.min(n - 1, i + 1), u - i]
            }
            const [i0, i1, fx] = axis(x, w)
            const [j0, j1, fy] = axis(y, h)
            const row = j => data[j * w + i0] * (1 - fx) + data[j * w + i1] * fx
            return row(j0) * (1 - fy) + row(j1) * fy
        }

        /** The heights convolved with a Gaussian of deviation `sigma` (cells), at `(x, y)`. */
        at(x, y, sigma) {
            // Level k's deviation: sqrt((4^k - 1) / 3), so the level of sigma's: log4(3 sigma^2 + 1).
            const level = Math.max(0, Math.min(this.levels.length - 1, Math.log(3 * sigma * sigma + 1) / Math.log(4)))
            const k = Math.min(this.levels.length - 2, Math.floor(level))
            if (k < 0) return this.sample(0, x, y)
            const f = level - k
            return this.sample(k, x, y) * (1 - f) + this.sample(k + 1, x, y) * f
        }
    }

    class Terrain {
        /** @param {WebGL2RenderingContext} gl */
        constructor(gl) {
            this.gl = gl
            this.ground = program(gl, GROUND_VS, GROUND_FS)
            this.waterProgram = program(gl, WATER_VS, WATER_FS)
            this.imageProgram = program(gl, IMAGE_VS, IMAGE_FS)
            this.cliffProgram = program(gl, CLIFF_VS, CLIFF_FS)
            /** Each cliff model's vertex array, index count and instances. */
            this.cliffs = []
            this.cliffTextures = null
            /** The pathing's and the regions' pictures, and which show. */
            this.pathing = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, 1, 1, new Uint8Array(1))
            this.destructables = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, 1, 1, new Uint8Array(1))
            this.regions = dataTexture(gl, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, 1, 1, new Uint8Array(4))
            /** What the thing being placed would cover (`setSpot`), null none. */
            this.spot = null
            this.spotCells = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, 1, 1, new Uint8Array(1))
            this.show = {pathing: false, regions: false, destructables: false}
            /** The shadow map as it's drawn: a colour a cell (`shadeCells`). */
            this.shadows = dataTexture(gl, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, 1, 1, new Uint8Array(4))
            this.showShadows = true
            /** The baked shadows (`war3map.shd`), those of what's placed (`Shades`), whose of them show (`castShadows`). */
            this.baked = null
            this.shades = null
            this.casts = {destructables: true, units: true}
            /** What's laid on the ground (`IMAGE_VS`), the units' and items' shadows and the splats: their textures, the cells they're on. */
            this.images = [0, 1].map(() => {
                const laid = {textures: null, count: 0, vao: gl.createVertexArray(), buffer: gl.createBuffer()}
                gl.bindVertexArray(laid.vao)
                gl.bindBuffer(gl.ARRAY_BUFFER, laid.buffer)
                for (const [i, n, from] of [[0, 2, 0], [1, 4, 2], [2, 2, 6], [3, 4, 8]]) {
                    gl.enableVertexAttribArray(i)
                    gl.vertexAttribPointer(i, n, gl.FLOAT, false, 48, from * 4)
                    gl.vertexAttribDivisor(i, 1)
                }
                return laid
            })
            gl.bindVertexArray(null)
            /** The light (`EditorLight.Light`), the hour, the camera's place: set before drawing. */
            this.light = null
            this.hours = 12
            this.eye = [0, 0, 0]
            /** The terrain brush's ring: x, y, radius (cells), shape (0 circle, 1 square, 2 diamond); radius 0 none. */
            this.brush = [0, 0, 0, 0]
            /** The pathing brush's grid cells: x0, y0, size (pathing cells), shape (0 circle, 1 square, 2 diamond); size 0 none. */
            this.pathingBrush = [0, 0, 0, 0]
            /** A drawn brush's cells (`mask`: n, rows from the south, a byte each), as bits a row. */
            this.maskRows = new Uint32Array(16)
            this.maskN = 0
            this.vao = gl.createVertexArray()
            this.terrain = null
            this.layers = null
            this.first = new Uint32Array(64)
            this.water = null
            this.grid = false
            /** Any of the ground seen through (`drawMarks`). */
            this.hollow = false
            /** What it couldn't do, for the page to say. */
            this.notes = []
        }

        setGround(msg) {
            const gl = this.gl
            const max = gl.getParameter(gl.MAX_ARRAY_TEXTURE_LAYERS)
            if (msg.count > max) this.notes.push(`${msg.count} ground layers, more than this GPU's ${max}: some ground isn't drawn.`)
            if (this.layers) gl.deleteTexture(this.layers)
            this.layers = arrayTexture(gl, msg.size, Math.min(msg.count, max), msg.rgba.subarray(0, msg.size * msg.size * 4 * Math.min(msg.count, max)), gl.CLAMP_TO_EDGE)
            this.first.fill(0)
            msg.textures.forEach((t, i) => { if (i < 64) this.first[i] = t.first })
            // Is any tile but the first seen through: a hole in a layer that fills a cell (0, 15, a wide one's second half)?
            const texels = msg.size * msg.size * 4
            const hole = n => {
                for (let i = n * texels + 3; i < (n + 1) * texels; i += 4) if (msg.rgba[i] < 4) return true
                return false
            }
            this.hollow = msg.textures.some((t, i) => i > 0 && !t.error && Array.from({length: t.count}, (_, k) => k).some(k => (k === (t.count > 16 ? 16 : 0) || k >= 15) && hole(t.first + k)))
        }

        setWater(msg) {
            const gl = this.gl
            if (this.water?.frames) gl.deleteTexture(this.water.frames)
            this.water = {
                rate: msg.rate || 1,
                count: msg.count,
                colors: new Float32Array(msg.colors.flatMap(c => [c[0] / 255, c[1] / 255, c[2] / 255, c[3] / 255])),
                frames: msg.count ? arrayTexture(gl, msg.size, msg.count, msg.rgba, gl.REPEAT) : null,
            }
        }

        setCliffs(msg) {
            const gl = this.gl
            for (const c of this.cliffs) {
                gl.deleteVertexArray(c.vao)
                c.buffers.forEach(b => gl.deleteBuffer(b))
            }
            // No textures (after an edit): the ones it has.
            if (msg.count) {
                if (this.cliffTextures) gl.deleteTexture(this.cliffTextures)
                this.cliffTextures = arrayTexture(gl, msg.size, msg.count, msg.rgba, gl.REPEAT)
                this.cliffTextureNotes = msg.textures.filter(t => t.error).map(t => `Cliff texture ${t.error}`)
            }
            this.cliffs = []
            this.cliffErrors = new Map()
            this.setCliffsPart(msg)
        }

        /** The models placed otherwise than before; one it has, by its path, without its mesh (`CliffsPart`). */
        setCliffsPart(msg) {
            const gl = this.gl
            for (const m of msg.meshes) {
                const had = this.cliffs.find(c => c.path === m.path)
                if (had) {
                    gl.bindBuffer(gl.ARRAY_BUFFER, had.places)
                    gl.bufferData(gl.ARRAY_BUFFER, m.instances, gl.STATIC_DRAW)
                    had.instances = m.instances.length / 4
                    continue
                }
                if (m.error) this.cliffErrors.set(m.path, m.error)
                if (m.error || !m.indices.length) continue
                const vao = gl.createVertexArray()
                gl.bindVertexArray(vao)
                const buffers = []
                const attribute = (location, data, size, divisor) => {
                    const b = gl.createBuffer()
                    buffers.push(b)
                    gl.bindBuffer(gl.ARRAY_BUFFER, b)
                    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW)
                    gl.enableVertexAttribArray(location)
                    gl.vertexAttribPointer(location, size, gl.FLOAT, false, 0, 0)
                    gl.vertexAttribDivisor(location, divisor)
                    return b
                }
                attribute(0, m.positions, 3, 0)
                attribute(1, m.uvs, 2, 0)
                attribute(2, m.normals, 3, 0)
                const places = attribute(3, m.instances, 4, 1)
                const ib = gl.createBuffer()
                buffers.push(ib)
                gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib)
                gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.indices, gl.STATIC_DRAW)
                gl.bindVertexArray(null)
                this.cliffs.push({path: m.path, vao, buffers, places, count: m.indices.length, instances: m.instances.length / 4})
            }
            this.cliffMissing = msg.notes.length + this.cliffErrors.size
            this.cliffNotes = [...(this.cliffTextureNotes ?? []), ...msg.notes, ...this.cliffErrors.values()]
        }

        /** The pathing and what the things placed cover (`Footprints`, `Overlays`). */
        setFootprints(msg) {
            const gl = this.gl
            gl.deleteTexture(this.pathing)
            gl.deleteTexture(this.destructables)
            const p = msg.pathing.width ? msg.pathing : {width: 1, height: 1, data: new Uint8Array(1)}
            const d = msg.destructables.width ? msg.destructables : {width: 1, height: 1, data: new Uint8Array(1)}
            this.destructables = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, d.width, d.height, d.data)
            this.pathing = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, p.width, p.height, p.data)
        }

        /** What the thing being placed would cover ({x, y, width, height, cells, why}); null, or one without a footprint: nothing shown. */
        setSpot(spot) {
            const gl = this.gl
            this.spot = spot?.width ? spot : null
            if (!this.spot) return
            gl.deleteTexture(this.spotCells)
            this.spotCells = dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, spot.width, spot.height, spot.cells)
        }

        setOverlays(msg) {
            const gl = this.gl
            this.setFootprints(msg)
            gl.deleteTexture(this.regions)
            const r = msg.regionPicture.width ? msg.regionPicture : {width: 1, height: 1, data: new Uint8Array(4)}
            this.regions = dataTexture(gl, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, r.width, r.height, r.data)
        }

        /** The map's shadows (`war3map.shd`): a byte a cell, rows from the bottom. */
        setShadows(grid) {
            this.baked = grid
            this.shadeCells()
        }

        /** The shadows and the splats of what's placed (`Shades`). */
        setShades(msg) {
            const gl = this.gl
            this.shades = msg
            this.shadeCells()
            this.images.forEach((laid, of) => {
                const pictures = msg.textures?.[of]
                if (pictures) {
                    if (laid.textures) gl.deleteTexture(laid.textures)
                    laid.textures = pictures.count ? arrayTexture(gl, pictures.size, pictures.count, pictures.rgba, gl.CLAMP_TO_EDGE) : null
                }
                const [list, n] = of ? [msg.splats, 9] : [msg.images, 6]
                const shadow = msg.color.map(c => c / 255)
                const out = []
                for (let i = 0; i < list.length; i += n) {
                    const [x, y, w, h, layer, ...more] = list.subarray(i, i + n)
                    const look = of ? [layer, 0, ...more] : [layer, more[0], ...shadow]
                    for (let cy = Math.floor(y); cy < y + h; cy++) for (let cx = Math.floor(x); cx < x + w; cx++) out.push(cx, cy, x, y, w, h, ...look)
                }
                laid.count = out.length / 12
                gl.bindBuffer(gl.ARRAY_BUFFER, laid.buffer)
                gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(out), gl.DYNAMIC_DRAW)
            })
        }

        /** Whose shadows show: what isn't drawn casts none. */
        castShadows(destructables, units) {
            if (this.casts.destructables === destructables && this.casts.units === units) return
            this.casts = {destructables, units}
            this.shadeCells()
        }

        /**
         * Each cell's colour: the fog of war's at its byte, by the baked
         * shadow and the stamps on it (0x6F748890); the bytes on both sides of
         * a piece's edge their average, so no seam shows (0x6F742F30).
         */
        shadeCells() {
            const gl = this.gl
            const [baked, shades] = [this.baked, this.shades]
            gl.deleteTexture(this.shadows)
            const {width: w, height: h} = shades?.cells ?? {width: 0, height: 0}
            const colors = new Uint32Array(Math.max(1, w * h))
            if (w * h) {
                const bytes = new Uint8Array(w * h)
                const shd = baked?.width === w && baked.height === h ? baked.data : null
                const {destructables, units} = this.casts
                for (let i = 0; i < w * h; i++) {
                    const c = shades.cells.data[i]
                    const n = (shd?.[i] ? 1 : 0) + (destructables ? c & 15 : 0) + (units ? c >> 4 : 0)
                    if (n) bytes[i] = Math.min((n + 2) * 32, 0xF0) & 0xE0
                }
                const even = (a, b) => { bytes[a] = bytes[b] = (bytes[a] + bytes[b]) >> 1 }
                for (let y = 16; y < h; y += 16) for (let x = 0; x < w; x++) even((y - 1) * w + x, y * w + x)
                for (let y = 0; y < h; y++) for (let x = 16; x < w; x += 16) even(y * w + x - 1, y * w + x)
                const fog = new Uint32Array(new Uint8Array(shades.fog.flat()).buffer)
                for (let i = 0; i < w * h; i++) if (bytes[i]) colors[i] = fog[bytes[i]]
            }
            this.shadows = dataTexture(gl, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, w || 1, h || 1, new Uint8Array(colors.buffer))
        }

        /** The buildings' splats on the ground, then the units' and items' shadows. */
        drawImages(mvp) {
            if (!this.casts.units) return
            this.drawLaid(mvp, true)
            if (this.showShadows) this.drawLaid(mvp, false)
        }

        drawLaid(mvp, splat) {
            const {textures, count, vao} = this.images[splat ? 1 : 0]
            if (!textures || !count) return
            const gl = this.gl
            const p = this.imageProgram
            const t = this.terrain
            gl.useProgram(p.program)
            gl.uniformMatrix4fv(p.uniforms.u_mvp, false, mvp)
            gl.uniform2i(p.uniforms.u_size, t.width, t.height)
            gl.uniform1i(p.uniforms.u_splat, splat ? 1 : 0)
            gl.uniform3fv(p.uniforms.u_light, LIGHT)
            this.bind(0, gl.TEXTURE_2D, t.textures.heights, p.uniforms.u_heights)
            this.bind(1, gl.TEXTURE_2D, t.textures.water, p.uniforms.u_water)
            this.bind(2, gl.TEXTURE_2D_ARRAY, textures, p.uniforms.u_images)
            this.bind(3, gl.TEXTURE_2D, t.textures.ground, p.uniforms.u_ground)
            this.bindLight(p)
            gl.bindVertexArray(vao)
            gl.enable(gl.BLEND)
            gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)
            gl.depthMask(false)
            // (Seen from far, 0.8 of a unit is less than the depth tells apart.)
            gl.enable(gl.POLYGON_OFFSET_FILL)
            gl.polygonOffset(-1, -1)
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, count)
            gl.disable(gl.POLYGON_OFFSET_FILL)
            gl.depthMask(true)
            gl.bindVertexArray(this.vao)
        }

        /** The light, the shadows (unit 8) and the camera's place for program `p`. */
        bindLight(p) {
            const gl = this.gl
            gl.uniform3fv(p.uniforms.u_eye, this.eye)
            gl.activeTexture(gl.TEXTURE8)
            gl.bindTexture(gl.TEXTURE_2D, this.shadows)
            gl.uniform1i(p.uniforms.u_shadows, 8)
            gl.uniform1i(p.uniforms.u_showShadows, this.showShadows ? 1 : 0)
            if (this.light) this.light.apply(gl, p.uniforms, 'terrain', this.hours)
            else {
                gl.uniform1i(p.uniforms.u_daylight, 0)
                gl.uniform1i(p.uniforms.u_lamps, 0)
            }
        }

        /** Binds the overlays' pictures (units 6, 7, 9 and 12) for program `p`. */
        bindOverlays(p) {
            const gl = this.gl
            gl.activeTexture(gl.TEXTURE6)
            gl.bindTexture(gl.TEXTURE_2D, this.pathing)
            gl.uniform1i(p.uniforms.u_pathing, 6)
            gl.activeTexture(gl.TEXTURE7)
            gl.bindTexture(gl.TEXTURE_2D, this.regions)
            gl.uniform1i(p.uniforms.u_regions, 7)
            gl.activeTexture(gl.TEXTURE9)
            gl.bindTexture(gl.TEXTURE_2D, this.destructables)
            gl.uniform1i(p.uniforms.u_destructables, 9)
            gl.activeTexture(gl.TEXTURE12)
            gl.bindTexture(gl.TEXTURE_2D, this.spotCells)
            gl.uniform1i(p.uniforms.u_spot, 12)
            gl.uniform1i(p.uniforms.u_showFootprints, this.spot ? 1 : 0)
            gl.uniform4i(p.uniforms.u_spotAt, this.spot?.x ?? 0, this.spot?.y ?? 0, this.spot?.why ? 0 : 1, 0)
            gl.uniform1i(p.uniforms.u_showDestructables, this.show.destructables ? 1 : 0)
            gl.uniform1i(p.uniforms.u_showPathing, this.show.pathing ? 1 : 0)
            gl.uniform1i(p.uniforms.u_showRegions, this.show.regions ? 1 : 0)
        }

        setTerrain(msg) {
            const gl = this.gl
            if (this.terrain) for (const t of Object.values(this.terrain.textures)) gl.deleteTexture(t)
            const {width: w, height: h} = msg
            this.terrain = {
                width: w,
                height: h,
                offset: msg.offset,
                data: msg,
                heights: msg.heights,
                // Made when it's asked for.
                pyramid: null,
                textures: {
                    heights: dataTexture(gl, gl.R32F, gl.RED, gl.FLOAT, w, h, msg.heights),
                    ground: dataTexture(gl, gl.R32F, gl.RED, gl.FLOAT, w, h, msg.ground),
                    water: dataTexture(gl, gl.R32F, gl.RED, gl.FLOAT, w, h, msg.water),
                    corners: dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, w, h, msg.corners),
                    tiles: dataTexture(gl, gl.RGBA32UI, gl.RGBA_INTEGER, gl.UNSIGNED_INT, w - 1, h - 1, msg.tiles),
                    tileFlags: dataTexture(gl, gl.R8UI, gl.RED_INTEGER, gl.UNSIGNED_BYTE, w - 1, h - 1, msg.tileFlags),
                },
            }
        }

        /** The part `p` of the terrain as it is now (`TerrainPart`), the rest as it was. */
        setTerrainPart(p) {
            const gl = this.gl
            const t = this.terrain
            gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
            const put = (name, format, type, less, n = 1) => {
                const [w, pw, ph] = [t.width - less, p.width - less, p.height - less]
                for (let y = 0; y < ph; y++) t.data[name].set(p[name].subarray(y * pw * n, (y + 1) * pw * n), ((p.y + y) * w + p.x) * n)
                gl.bindTexture(gl.TEXTURE_2D, t.textures[name])
                gl.texSubImage2D(gl.TEXTURE_2D, 0, p.x, p.y, pw, ph, format, type, p[name])
            }
            for (const name of ['heights', 'ground', 'water']) put(name, gl.RED, gl.FLOAT, 0)
            put('corners', gl.RED_INTEGER, gl.UNSIGNED_BYTE, 0)
            put('tiles', gl.RGBA_INTEGER, gl.UNSIGNED_INT, 1, 4)
            put('tileFlags', gl.RED_INTEGER, gl.UNSIGNED_BYTE, 1)
            t.pyramid = null
        }

        /**
         * The ground's height at `(x, y)` (cells) seen at scale `sigma`
         * (cells): the heights convolved with a Gaussian of that deviation,
         * from their pyramid (`HeightPyramid`). A function of the place and
         * the scale only, smooth in both: a cliff is a slope `sigma` wide.
         */
        smoothHeightAt(x, y, sigma) {
            const t = this.terrain
            if (!t) return 0
            t.pyramid ??= new HeightPyramid(t.heights, t.width, t.height)
            return t.pyramid.at(x, y, sigma)
        }

        /** The ground's height at `(x, y)` (cells), between its corners. */
        heightAt(x, y) {
            const t = this.terrain
            if (!t) return 0
            const cx = Math.max(0, Math.min(t.width - 1.001, x))
            const cy = Math.max(0, Math.min(t.height - 1.001, y))
            const ix = Math.floor(cx)
            const iy = Math.floor(cy)
            const fx = cx - ix
            const fy = cy - iy
            const at = (i, j) => t.heights[j * t.width + i]
            const bottom = at(ix, iy) * (1 - fx) + at(ix + 1, iy) * fx
            const top = at(ix, iy + 1) * (1 - fx) + at(ix + 1, iy + 1) * fx
            return bottom * (1 - fy) + top * fy
        }

        /** Where the ray from `origin` along `dir` meets the ground, for the brush's ring. */
        groundHit(origin, dir) {
            const t = this.terrain
            if (!t) return null
            for (let s = 0; s < 3000; s += 0.1) {
                const p = [origin[0] + dir[0] * s, origin[1] + dir[1] * s, origin[2] + dir[2] * s]
                const inside = p[0] >= 0 && p[1] >= 0 && p[0] <= t.width - 1 && p[1] <= t.height - 1
                if (inside && p[2] <= this.heightAt(p[0], p[1])) return p
            }
            return null
        }

        /** The drawn brush's cells (n by n bytes, rows from the south) for its outline on the ground. */
        setMask(n, cells) {
            this.maskN = n
            this.maskRows.fill(0)
            for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (cells[y * n + x]) this.maskRows[y] |= 1 << x
        }

        get ready() {
            return !!(this.terrain && this.layers)
        }

        bind(unit, target, texture, location) {
            const gl = this.gl
            gl.activeTexture(gl.TEXTURE0 + unit)
            gl.bindTexture(target, texture)
            gl.uniform1i(location, unit)
        }

        /** The ground's cells; `marks`: only what the editor shows where it's seen through. */
        drawGround(mvp, marks) {
            const gl = this.gl
            const t = this.terrain
            const bind = (...a) => this.bind(...a)
            const g = this.ground
            gl.useProgram(g.program)
            gl.uniformMatrix4fv(g.uniforms.u_mvp, false, mvp)
            gl.uniform2i(g.uniforms.u_size, t.width, t.height)
            gl.uniform1uiv(g.uniforms.u_first, this.first)
            gl.uniform3fv(g.uniforms.u_light, LIGHT)
            gl.uniform1i(g.uniforms.u_grid, this.grid ? 1 : 0)
            gl.uniform4fv(g.uniforms.u_brush, this.brush)
            gl.uniform4iv(g.uniforms.u_pathingBrush, this.pathingBrush)
            gl.uniform1uiv(g.uniforms.u_mask, this.maskRows)
            gl.uniform1i(g.uniforms.u_maskN, this.maskN)
            bind(0, gl.TEXTURE_2D, t.textures.heights, g.uniforms.u_heights)
            bind(1, gl.TEXTURE_2D, t.textures.ground, g.uniforms.u_ground)
            bind(2, gl.TEXTURE_2D, t.textures.tiles, g.uniforms.u_tiles)
            bind(3, gl.TEXTURE_2D, t.textures.corners, g.uniforms.u_corners)
            bind(4, gl.TEXTURE_2D_ARRAY, this.layers, g.uniforms.u_layers)
            bind(5, gl.TEXTURE_2D, t.textures.tileFlags, g.uniforms.u_tileFlags)
            this.bindOverlays(g)
            this.bindLight(g)
            gl.uniform1i(g.uniforms.u_marks, marks ? 1 : 0)
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, (t.width - 1) * (t.height - 1))
        }

        /** After what stands on the map: the grid, the brush, the pathing where the ground is seen through (they hide nothing under it). */
        drawMarks(mvp) {
            if (!this.ready || !this.hollow) return
            const gl = this.gl
            gl.bindVertexArray(this.vao)
            gl.enable(gl.DEPTH_TEST)
            gl.enable(gl.BLEND)
            gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
            gl.depthMask(false)
            this.drawGround(mvp, true)
            gl.depthMask(true)
            gl.disable(gl.BLEND)
        }

        /** Draws it with `mvp`; `time` in seconds animates the water. */
        draw(mvp, time) {
            if (!this.ready) return
            const gl = this.gl
            const t = this.terrain
            const tiles = (t.width - 1) * (t.height - 1)
            const bind = (...a) => this.bind(...a)
            gl.bindVertexArray(this.vao)
            gl.enable(gl.DEPTH_TEST)
            gl.enable(gl.BLEND)
            gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
            gl.depthMask(true)
            this.drawGround(mvp, false)

            if (this.cliffs.length && this.cliffTextures) {
                const c = this.cliffProgram
                gl.useProgram(c.program)
                gl.uniformMatrix4fv(c.uniforms.u_mvp, false, mvp)
                gl.uniform2i(c.uniforms.u_size, t.width, t.height)
                gl.uniform3fv(c.uniforms.u_light, LIGHT)
                gl.uniform4fv(c.uniforms.u_brush, this.brush)
                gl.uniform4iv(c.uniforms.u_pathingBrush, this.pathingBrush)
                gl.uniform1uiv(c.uniforms.u_mask, this.maskRows)
                gl.uniform1i(c.uniforms.u_maskN, this.maskN)
                bind(0, gl.TEXTURE_2D, t.textures.ground, c.uniforms.u_ground)
                bind(1, gl.TEXTURE_2D_ARRAY, this.cliffTextures, c.uniforms.u_cliffs)
                this.bindOverlays(c)
                this.bindLight(c)
                for (const m of this.cliffs) {
                    gl.bindVertexArray(m.vao)
                    gl.drawElementsInstanced(gl.TRIANGLES, m.count, gl.UNSIGNED_SHORT, 0, m.instances)
                }
                gl.bindVertexArray(this.vao)
            }

            this.drawImages(mvp)
            gl.disable(gl.BLEND)
            if (!this.water) return
            const wp = this.waterProgram
            gl.useProgram(wp.program)
            gl.enable(gl.BLEND)
            gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)
            gl.depthMask(false)
            gl.uniformMatrix4fv(wp.uniforms.u_mvp, false, mvp)
            gl.uniform2i(wp.uniforms.u_size, t.width, t.height)
            gl.uniform4fv(wp.uniforms.u_colors, this.water.colors)
            gl.uniform1i(wp.uniforms.u_textured, this.water.frames ? 1 : 0)
            gl.uniform1f(wp.uniforms.u_frame, this.water.count ? Math.floor(time * this.water.rate) % this.water.count : 0)
            bind(0, gl.TEXTURE_2D, t.textures.heights, wp.uniforms.u_heights)
            bind(1, gl.TEXTURE_2D, t.textures.water, wp.uniforms.u_water)
            bind(2, gl.TEXTURE_2D, t.textures.corners, wp.uniforms.u_corners)
            if (this.water.frames) bind(3, gl.TEXTURE_2D_ARRAY, this.water.frames, wp.uniforms.u_frames)
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, tiles)
            gl.depthMask(true)
        }
    }

    return {HeightPyramid, Terrain}
})()
