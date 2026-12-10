// The dungeon's light. The canvas holds a light map, the colour of the light on every spot, and
// the page multiplies it over the game view (mix-blend-mode: multiply in index.html): white
// leaves a sprite as drawn, darker dims it, blue tints it cold.
//
// The light everywhere is the base light; each light source (glowing fungus, an orc's red-hot
// armour, a fire, a dwarf's lamp) adds its colour on top, strongest at its centre. The edges of
// the view are darker, so the eye goes to the middle of the room. The result is worked out per
// block of BLOCK game pixels and rounded down to a few steps, so it falls off in visible steps
// like pixel art (docs/art/style-guide.md, "Darkness and light").

// One art pixel: the art is drawn at 16 pixels per 32-pixel square
const BLOCK = 2;
// More lights than this in view are left out, the weakest first
const MAX_LIGHTS = 32;
// Light can make things brighter than drawn, up to this much, so a torch lifts the stone it
// falls on. Multiplying can only darken, so the view itself is drawn this much brighter and the
// light map holds the light divided by it.
const BRIGHTEST = 1.4;

class WebGLLighting {
    // `scene` is the canvas the light falls on
    constructor(canvas, scene) {
        this.canvas = canvas;
        this.gl = canvas.getContext('webgl');
        if (!this.gl) {
            console.warn('[Lighting] WebGL not supported, lighting disabled');
            return;
        }
        this.program = this.createProgram();
        this.quad = this.createQuad();
        this.where = name => this.gl.getUniformLocation(this.program, name);
        scene.style.filter = `brightness(${BRIGHTEST})`;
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
                light = floor(min(light / ${BRIGHTEST}, 1.0) * u_steps) / u_steps;
                gl_FragColor = vec4(light, 1.0);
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

    // Draw the light map. `base` is the base light as [r, g, b] from 0 to 1, `edgeDark` how much
    // darker the view's edges are (0 to 1); each light is { x, y, radius, intensity,
    // color: [r, g, b] }, in game pixels on the view.
    render(base, steps, edgeDark, lights) {
        if (!this.gl) return;
        const gl = this.gl;
        const shown = lights
            .slice()
            .sort((a, b) => b.intensity * b.radius - a.intensity * a.radius)
            .slice(0, MAX_LIGHTS);
        const positions = new Float32Array(MAX_LIGHTS * 4);
        const colors = new Float32Array(MAX_LIGHTS * 3);
        shown.forEach((l, i) => {
            positions.set([l.x, l.y, l.radius, l.intensity], i * 4);
            colors.set(l.color, i * 3);
        });

        gl.viewport(0, 0, this.canvas.width, this.canvas.height);
        gl.useProgram(this.program);
        gl.uniform1f(this.where('u_height'), this.canvas.height);
        gl.uniform3fv(this.where('u_base'), base);
        gl.uniform1f(this.where('u_steps'), steps);
        gl.uniform1f(this.where('u_edge_dark'), edgeDark);
        gl.uniform1i(this.where('u_count'), shown.length);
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
