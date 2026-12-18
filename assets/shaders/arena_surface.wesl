import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var<uniform> params: vec4<f32>;
@group(1) @binding(1) var<uniform> base_color: vec4<f32>;
@group(1) @binding(2) var<uniform> accent_color: vec4<f32>;
@group(1) @binding(3) var<uniform> effect_data: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let time = params.x;
    let effect = params.y;
    let intensity = params.z;
    let event = params.w;
    var color = base_color.rgb;

    if effect > 4.5 {
        // Shrinking safe-zone cue: a persistent boundary plus fast dashes that
        // make the gameplay ring's inward movement easy to track on the mesh.
        let centered = uv - vec2<f32>(0.5, 0.5);
        let radial_distance = length(centered);
        let radius = effect_data.z;
        let ring = exp(-abs(radial_distance - radius) * 190.0);
        let angle = atan2(centered.y, centered.x);
        let dash_pattern = step(0.58, fract(angle * 7.0 - time * 0.75));
        let inner_warning = exp(-abs(radial_distance - max(radius - 0.018, 0.0)) * 120.0);
        let alpha = clamp((ring * (0.32 + dash_pattern * 0.48) + inner_warning * event * 0.24) * intensity, 0.0, 0.86);
        return vec4<f32>(accent_color.rgb, alpha);
    }

    // Shared fine grid gives the playfield a subtle arcade surface.
    let grid_uv = uv * 24.0;
    let grid = min(min(fract(grid_uv.x), fract(grid_uv.y)),
                   min(1.0 - fract(grid_uv.x), 1.0 - fract(grid_uv.y)));
    let grid_line = 1.0 - smoothstep(0.025, 0.075, grid);
    color += accent_color.rgb * grid_line * 0.045;

    if effect > 0.5 && effect < 1.5 {
        // Heat mechanic: a 5x5 thermal field, with slow molten movement in the gaps.
        let cell = floor(uv * 5.0);
        let local_uv = fract(uv * 5.0) - vec2<f32>(0.5, 0.5);
        let cell_noise = hash21(cell);
        let source = effect_data.xy;
        let distance_to_warning = length(uv - source);
        let heat = (0.18 + 0.82 * exp(-distance_to_warning * 7.0)) * (0.55 + 0.45 * sin(time * 2.4 + cell_noise * 6.283 + length(local_uv) * 4.0));
        let gap = 1.0 - smoothstep(0.39, 0.49, max(abs(local_uv.x), abs(local_uv.y)));
        color = mix(color, accent_color.rgb, (heat * intensity * 0.10 * event) + gap * heat * intensity * 0.24 * event);
    } else if effect > 1.5 && effect < 2.5 {
        // Paint mechanic: animated ink currents and a softly shifting territory edge.
        let flow = sin((uv.x + uv.y * 0.6) * 29.0 - time * 2.0);
        let edge = smoothstep(0.62, 0.94, abs(flow + sin(uv.y * 13.0 + time) * 0.2));
        let shimmer = 0.5 + 0.5 * sin(time * 3.2 + uv.x * 17.0 - uv.y * 11.0);
        color = mix(color, accent_color.rgb, edge * intensity * (0.06 + shimmer * 0.12) * (0.25 + event * 0.75));
    } else if effect > 2.5 && effect < 3.5 {
        // Security scan: a low-intensity radar ring centered on a live drone.
        let centered = uv - effect_data.xy;
        let ring = exp(-abs(length(centered) - fract(time * 0.38) * 0.48) * 85.0);
        color += accent_color.rgb * intensity * ring * 0.16 * effect_data.z;
    } else if effect > 3.5 {
        // Boss energy: radial core pulse. The pulse is deliberately restrained behind entities.
        let centered = uv - effect_data.xy;
        let radius = length(centered);
        let wave = exp(-abs(radius - (0.16 + 0.025 * sin(time * 2.0 + event * 6.283))) * 35.0);
        let core = exp(-radius * 10.0) * (0.5 + 0.5 * sin(time * 4.0));
        color += accent_color.rgb * intensity * (wave * 0.18 + core * (0.04 + event * 0.16));
    }

    let vignette = 1.0 - smoothstep(0.22, 0.82, length((uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 0.82)));
    color *= 0.78 + vignette * 0.22;
    return vec4<f32>(color, 1.0);
}
