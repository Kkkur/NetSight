// ct patch: the classic dither backdrop of claude tools (ct ClassicDither.tsx),
// its wave fragment shader and its dither effect in one pass. Every pixel samples
// the wave at its dither cell's corner, which is what ct's dither pass reads from
// the wave texture. The math follows the GLSL line by line; the plain Rust copy in
// crates/ct-app/src/backdrop/dither_math.rs is the reference for it.

cbuffer GlobalParams: register(b0) {
    float4 gamma_ratios;
    float2 global_viewport_size;
    float grayscale_enhanced_contrast;
    uint _pad;
};

struct Bounds {
    float2 origin;
    float2 size;
};

// Same layout as DitherBackdrop in scene.rs.
struct DitherBackdrop {
    Bounds bounds;
    Bounds content_mask;
    float time;
    float wave_speed;
    float wave_frequency;
    float wave_amplitude;
    float3 wave_color;
    float3 accent_color;
    float3 glow_color;
    float3 background_color;
    float zoom;
    float glow;
    float crest;
    float drift;
    float color_num;
    float pixel_size;
    float opacity;
};

StructuredBuffer<DitherBackdrop> dithers: register(t1);

struct DitherVertexOutput {
    float4 position: SV_Position;
    float4 clip_distance: SV_ClipDistance;
};

struct DitherFragmentInput {
    float4 position: SV_Position;
};

DitherVertexOutput dither_vertex(uint vertex_id: SV_VertexID, uint instance_id: SV_InstanceID) {
    float2 unit_vertex = float2(float(vertex_id & 1u), 0.5 * float(vertex_id & 2u));
    DitherBackdrop d = dithers[instance_id];
    float2 position = unit_vertex * d.bounds.size + d.bounds.origin;
    float2 device = position / global_viewport_size * float2(2.0, -2.0) + float2(-1.0, 1.0);
    float2 tl = position - d.content_mask.origin;
    float2 br = d.content_mask.origin + d.content_mask.size - position;

    DitherVertexOutput output;
    output.position = float4(device, 0.0, 1.0);
    output.clip_distance = float4(tl.x, br.x, tl.y, br.y);
    return output;
}

float4 mod289(float4 x) { return x - floor(x * (1.0f / 289.0f)) * 289.0f; }
float4 permute(float4 x) { return mod289(((x * 34.0f) + 1.0f) * x); }
float4 taylor_inv_sqrt(float4 r) { return 1.79284291400159f - 0.85373472095314f * r; }
float2 fade(float2 t) { return t * t * t * (t * (t * 6.0f - 15.0f) + 10.0f); }

float cnoise(float2 P) {
    float4 Pi = floor(P.xyxy) + float4(0.0, 0.0, 1.0, 1.0);
    float4 Pf = frac(P.xyxy) - float4(0.0, 0.0, 1.0, 1.0);
    Pi = mod289(Pi);
    float4 ix = Pi.xzxz;
    float4 iy = Pi.yyww;
    float4 fx = Pf.xzxz;
    float4 fy = Pf.yyww;
    float4 i = permute(permute(ix) + iy);
    float4 gx = frac(i * (1.0f / 41.0f)) * 2.0f - 1.0f;
    float4 gy = abs(gx) - 0.5f;
    float4 tx = floor(gx + 0.5f);
    gx = gx - tx;
    float2 g00 = float2(gx.x, gy.x);
    float2 g10 = float2(gx.y, gy.y);
    float2 g01 = float2(gx.z, gy.z);
    float2 g11 = float2(gx.w, gy.w);
    float4 norm = taylor_inv_sqrt(float4(dot(g00, g00), dot(g01, g01), dot(g10, g10), dot(g11, g11)));
    g00 *= norm.x;
    g01 *= norm.y;
    g10 *= norm.z;
    g11 *= norm.w;
    float n00 = dot(g00, float2(fx.x, fy.x));
    float n10 = dot(g10, float2(fx.y, fy.y));
    float n01 = dot(g01, float2(fx.z, fy.z));
    float n11 = dot(g11, float2(fx.w, fy.w));
    float2 fade_xy = fade(Pf.xy);
    float2 n_x = lerp(float2(n00, n01), float2(n10, n11), fade_xy.x);
    return 2.3f * lerp(n_x.x, n_x.y, fade_xy.y);
}

float fbm(float2 p, float frequency, float amplitude) {
    float value = 0.0;
    float amp = 1.0;
    float freq = frequency;
    [unroll] for (int i = 0; i < 4; i++) {
        value += amp * abs(cnoise(p));
        p *= freq;
        amp *= amplitude;
    }
    return value;
}

float pattern(float2 p, DitherBackdrop d) {
    float2 p2 = p - d.time * d.wave_speed;
    return fbm(p + fbm(p2, d.wave_frequency, d.wave_amplitude), d.wave_frequency, d.wave_amplitude);
}

// ct's wave pass at one gl_FragCoord (origin bottom left).
float3 wave(float2 frag, float2 resolution, DitherBackdrop d) {
    float2 uv = frag / resolution;
    uv -= 0.5;
    uv.x *= resolution.x / resolution.y;
    uv *= 1.0 - d.zoom;
    float f = pattern(uv, d) * (1.0 + d.glow);
    float blend = smoothstep(-0.7, 0.7, cnoise(uv * 0.8 + d.time * d.drift));
    float3 wave_rgb = lerp(d.wave_color, d.accent_color, blend);
    float3 col = lerp(d.background_color, wave_rgb, clamp(f, 0.0, 1.0));
    col = lerp(col, d.glow_color, smoothstep(0.6, 1.05, f) * d.crest);
    return col;
}

static const float BAYER[64] = {
     0.0/64.0, 48.0/64.0, 12.0/64.0, 60.0/64.0,  3.0/64.0, 51.0/64.0, 15.0/64.0, 63.0/64.0,
    32.0/64.0, 16.0/64.0, 44.0/64.0, 28.0/64.0, 35.0/64.0, 19.0/64.0, 47.0/64.0, 31.0/64.0,
     8.0/64.0, 56.0/64.0,  4.0/64.0, 52.0/64.0, 11.0/64.0, 59.0/64.0,  7.0/64.0, 55.0/64.0,
    40.0/64.0, 24.0/64.0, 36.0/64.0, 20.0/64.0, 43.0/64.0, 27.0/64.0, 39.0/64.0, 23.0/64.0,
     2.0/64.0, 50.0/64.0, 14.0/64.0, 62.0/64.0,  1.0/64.0, 49.0/64.0, 13.0/64.0, 61.0/64.0,
    34.0/64.0, 18.0/64.0, 46.0/64.0, 30.0/64.0, 33.0/64.0, 17.0/64.0, 45.0/64.0, 29.0/64.0,
    10.0/64.0, 58.0/64.0,  6.0/64.0, 54.0/64.0,  9.0/64.0, 57.0/64.0,  5.0/64.0, 53.0/64.0,
    42.0/64.0, 26.0/64.0, 38.0/64.0, 22.0/64.0, 41.0/64.0, 25.0/64.0, 37.0/64.0, 21.0/64.0
};

// ct's dither effect for one cell (scaledCoord).
float3 dither(float2 cell, float3 color, float color_num) {
    int x = int(fmod(cell.x, 8.0));
    int y = int(fmod(cell.y, 8.0));
    float threshold = BAYER[y * 8 + x] - 0.25;
    float step_size = 1.0 / (color_num - 1.0);
    color += threshold * step_size;
    float luminance = dot(color, float3(0.2126, 0.7152, 0.0722));
    float bias = lerp(0.2, 0.0, smoothstep(0.45, 0.8, luminance));
    color = clamp(color - bias, 0.0, 1.0);
    return floor(color * (color_num - 1.0) + 0.5) / (color_num - 1.0);
}

// ct renders the wave into a HalfFloat target; round the same way (to nearest even).
float3 round_f16(float3 v) {
    uint3 bits = asuint(v);
    uint3 lsb = (bits >> 13) & 1u;
    return asfloat((bits + 0x0fffu + lsb) & ~0x1fffu);
}

// three.js sRGBTransferOETF, which postprocessing applies on its last pass.
float3 srgb_encode(float3 v) {
    float3 hi = pow(max(v, 0.0), 0.41666) * 1.055 - 0.055;
    float3 lo = v * 12.92;
    return float3(v.x <= 0.0031308 ? lo.x : hi.x,
                  v.y <= 0.0031308 ? lo.y : hi.y,
                  v.z <= 0.0031308 ? lo.z : hi.z);
}

float4 dither_fragment(DitherFragmentInput input): SV_Target {
    DitherBackdrop d = dithers[0];
    float2 local = input.position.xy - d.bounds.origin;
    float2 resolution = d.bounds.size;
    // GL counts rows from the bottom.
    float2 frag = float2(local.x, resolution.y - local.y);
    float2 cell = floor(frag / d.pixel_size);
    float3 color = wave(cell * d.pixel_size, resolution, d);
    color = dither(cell, round_f16(color), d.color_num);
    color = srgb_encode(color);
    // ct shows the canvas at an opacity over the page background.
    color = color * d.opacity + d.background_color * (1.0 - d.opacity);
    return float4(color, 1.0);
}
