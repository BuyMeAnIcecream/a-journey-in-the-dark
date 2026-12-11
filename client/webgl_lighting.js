// The dungeon's light. The light everywhere is the base light; each light source (glowing
// fungus, an orc's red-hot armour, a fire, a dwarf's lamp) adds its colour on top, strongest at
// its centre. The edges of the view are darker, so the eye goes to the middle of the room. The
// result is worked out per block of BLOCK game pixels and rounded down to a few steps, so it falls
// off in visible steps like pixel art (docs/art/style-guide.md, "Darkness and light").
//
// Light can lift what it falls on above how it's drawn, so a torch brightens the stone around
// it. The page can only blend canvases, so the light comes in two layers over the game view
// (index.html), each a WebGL canvas drawn by the same shader:
//   - `dim` multiplies the view by the light, up to 1: white leaves a sprite as drawn, darker
//     dims it, blue tints it cold.
//   - `lift` is colour-dodged over that, which divides by 1 - lift. Holding 1 - 1/light, it
//     multiplies by the light above 1, and nothing is clipped before the light is applied.

// One art pixel: the art is drawn at 16 pixels per 32-pixel square
const BLOCK = 2;
// More lights than this in view are left out, those reaching least into the view first. The
// shader's uniforms must fit small GPUs, so it can't simply be raised.
const MAX_LIGHTS = 32;
// The most light can lift anything above how it's drawn
const BRIGHTEST = 1.4;

class WebGLLighting {
    constructor(dimCanvas, liftCanvas) {
        this.layers = [new LightLayer(dimCanvas, false), new LightLayer(liftCanvas, true)]
            .filter(layer => layer.gl);
        if (this.layers.length === 0) console.warn('[Lighting] WebGL not supported, lighting disabled');
    }

    // Draw the light. `base` is the base light as [r, g, b] from 0 to 1, `edgeDark` how much
    // darker the view's edges are (0 to 1); each light is { x, y, radius, intensity,
    // color: [r, g, b], decor }, in game pixels on the view.
    render(base, steps, edgeDark, lights) {
        if (this.layers.length === 0) return;
        const shown = this.nearest(lights, this.layers[0].canvas.height);
        for (const layer of this.layers) layer.render(base, steps, edgeDark, shown);
    }

    // The lights that reach furthest into the view, so any left out are at its edges and the same
    // ones stay in as the view moves. Characters and fires come before decor (fungus), so an orc
    // coming at you never loses its glow to a sprig.
    nearest(lights, size) {
        const reach = l => Math.hypot(l.x - size / 2, l.y - size / 2) - l.radius;
        return lights.slice().sort((a, b) => (a.decor - b.decor) || (reach(a) - reach(b))).slice(0, MAX_LIGHTS);
    }
}

// One of the two canvases the light is drawn into
class LightLayer {
    constructor(canvas, lift) {
        this.canvas = canvas;
        this.lift = lift;
        this.gl = canvas.getContext('webgl');
        if (!this.gl) return;
        this.program = this.createProgram();
        this.quad = this.createQuad();
        this.where = name => this.gl.getUniformLocation(this.program, name);
    }

    createProgram() {
        const gl = this.gl;
        const program = gl.createProgram();
        gl.attachShader(program, this.compile(gl.VERTEX_SHADER, `
            attribute vec2 a_position;
            void main() { gl_Position = vec4(a_position, 0.0, 1.0); }`));
        gl.attachShader(program, this.compile(gl.FRAGMENT_SHADER, `
            precision mediump float;
            uniform float u_height;
            uniform vec3 u_base;
            uniform float u_steps;
            uniform float u_edge_dark;
            uniform int u_count;
            uniform vec4 u_lights[${MAX_LIGHTS}];  // x, y, radius (game pixels), intensity
            uniform vec3 u_colors[${MAX_LIGHTS}];
            void main() {
                // The centre of this pixel's block, counted from the top like the game view
                vec2 at = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
                at = (floor(at / ${BLOCK}.0) + 0.5) * ${BLOCK}.0;
                vec3 light = u_base;
                for (int i = 0; i < ${MAX_LIGHTS}; i++) {
                    if (i >= u_count) break;
                    float f = max(0.0, 1.0 - distance(at, u_lights[i].xy) / u_lights[i].z);
                    light += u_colors[i] * f * f * u_lights[i].w;
                }
                // 0 in the middle of the view, 1 in its corners
                float edge = distance(at, vec2(u_height) * 0.5) / (u_height * 0.7071);
                light *= 1.0 - u_edge_dark * smoothstep(0.35, 1.0, edge);
                // Rounded down to steps of the light itself, so a light of exactly 1 is 1
                light = floor(min(light, vec3(${BRIGHTEST})) * u_steps + 0.001) / u_steps;
                ${this.lift
                    ? 'gl_FragColor = vec4(1.0 - 1.0 / max(light, vec3(1.0)), 1.0);'
                    : 'gl_FragColor = vec4(min(light, vec3(1.0)), 1.0);'}
            }`));
        gl.linkProgram(program);
        if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
            throw new Error('Lighting shader link error: ' + gl.getProgramInfoLog(program));
        }
        return program;
    }

    compile(type, source) {
        const gl = this.gl;
        const shader = gl.createShader(type);
        gl.shaderSource(shader, source);
        gl.compileShader(shader);
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
            throw new Error('Lighting shader compile error: ' + gl.getShaderInfoLog(shader));
        }
        return shader;
    }

    createQuad() {
        const gl = this.gl;
        const buffer = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
        return buffer;
    }

    render(base, steps, edgeDark, lights) {
        const gl = this.gl;
        const positions = new Float32Array(MAX_LIGHTS * 4);
        const colors = new Float32Array(MAX_LIGHTS * 3);
        lights.forEach((l, i) => {
            positions.set([l.x, l.y, l.radius, l.intensity], i * 4);
            colors.set(l.color, i * 3);
        });

        gl.viewport(0, 0, this.canvas.width, this.canvas.height);
        gl.useProgram(this.program);
        gl.uniform1f(this.where('u_height'), this.canvas.height);
        gl.uniform3fv(this.where('u_base'), base);
        gl.uniform1f(this.where('u_steps'), steps);
        gl.uniform1f(this.where('u_edge_dark'), edgeDark);
        gl.uniform1i(this.where('u_count'), lights.length);
        gl.uniform4fv(this.where('u_lights'), positions);
        gl.uniform3fv(this.where('u_colors'), colors);

        const position = gl.getAttribLocation(this.program, 'a_position');
        gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
        gl.enableVertexAttribArray(position);
        gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        gl.disableVertexAttribArray(position);
    }
}
