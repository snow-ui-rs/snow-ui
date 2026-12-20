struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) fill_color: vec4<f32>,
    @location(1) local_position: vec2<f32>,
    @location(2) size: vec2<f32>,
    @location(3) corner_radius: f32,
    @location(4) border_width: f32,
    @location(5) border_color: vec4<f32>,
    @location(6) blur_radius: f32,
    @location(7) bevel_strength: f32,
}

@vertex
fn vs_main(
    @location(0) position: vec2<f32>,
    @location(1) fill_color: vec4<f32>,
    @location(2) local_position: vec2<f32>,
    @location(3) size: vec2<f32>,
    @location(4) corner_radius: f32,
    @location(5) border_width: f32,
    @location(6) border_color: vec4<f32>,
    @location(7) blur_radius: f32,
    @location(8) bevel_strength: f32,
) -> VertexOutput {
    var output: VertexOutput;
    output.position = vec4<f32>(position, 0.0, 1.0);
    output.fill_color = fill_color;
    output.local_position = local_position;
    output.size = size;
    output.corner_radius = corner_radius;
    output.border_width = border_width;
    output.border_color = border_color;
    output.blur_radius = blur_radius;
    output.bevel_strength = bevel_strength;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let half_size = input.size * 0.5;
    let radius = clamp(input.corner_radius, 0.0, min(half_size.x, half_size.y));
    let q = abs(input.local_position - half_size) - half_size + vec2<f32>(radius);
    let distance = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    if input.blur_radius > 0.0 {
        let shadow_coverage = 1.0 - smoothstep(0.0, input.blur_radius * 3.0, distance);
        var shadow = input.fill_color;
        shadow.a *= shadow_coverage;
        return shadow;
    }
    let bevel_strength = clamp(input.bevel_strength, 0.0, 1.0);
    let light_color = min(
        input.fill_color.rgb + vec3<f32>(bevel_strength),
        vec3<f32>(1.0),
    );
    let dark_color = input.fill_color.rgb * (1.0 - bevel_strength);
    let face_position = clamp(input.local_position.y / input.size.y, 0.0, 1.0);
    let fill_color = vec4<f32>(
        mix(light_color, dark_color, face_position),
        input.fill_color.a,
    );
    let antialias = max(fwidth(distance), 0.0001);
    let coverage = 1.0 - smoothstep(-antialias, antialias, distance);
    var color = fill_color;
    if input.border_width > 0.0 {
        let border_mix = smoothstep(
            -input.border_width - antialias,
            -input.border_width + antialias,
            distance,
        );
        color = mix(fill_color, input.border_color, border_mix);
    }
    color.a *= coverage;
    return color;
}
