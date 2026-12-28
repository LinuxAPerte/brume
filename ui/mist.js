// The mist of the opening: a small fluid that a brush pushes. The brush comes from one side, writes the B of Brume and leaves
// by the other. `welcome.js` decides when.

const VERTEX = `#version 300 es
in vec2 corner;
out vec2 at;
void main() {
  at = corner * 0.5 + 0.5;
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

const COMMON = `#version 300 es
precision highp float;
in vec2 at;
out vec4 result;
uniform sampler2D fluid;
uniform vec2 grid;
uniform float time;
uniform float seed;
#define RATIO vec2(grid.x / grid.y, 1.0)

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float low = mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x);
  return mix(low, mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

float cloud(vec2 p) {
  float sum = 0.0, part = 0.5;
  for (int i = 0; i < 4; i++) {
    sum += part * noise(p);
    p = mat2(1.6, 1.2, -1.2, 1.6) * p + 7.0;
    part *= 0.5;
  }
  return sum;
}
`;

/** One step of the fluid. xy: speed, z: pressure, w: mist. Lengths are counted in heights of the window. */
const STEP = `${COMMON}
uniform vec4 brush;
uniform vec2 push;
uniform float ink, size, edges, burst, fade;

vec2 swirl(vec2 p) {
  const float E = 0.02;
  float up = cloud(p + vec2(0.0, E)), down = cloud(p - vec2(0.0, E));
  float right = cloud(p + vec2(E, 0.0)), left = cloud(p - vec2(E, 0.0));
  return vec2(up - down, left - right) / (2.0 * E);
}

void main() {
  const float DT = 1.0 / 60.0;
  vec2 one = 1.0 / grid, p = at * RATIO;
  vec2 air = swirl(p * 2.6 + vec2(seed, -time * 0.35)) * 0.10 + swirl(p * 7.0 + vec2(-time * 0.5, seed)) * 0.035;
  vec2 speed = texture(fluid, at).xy;
  vec4 f = texture(fluid, at - DT * (speed + air) / RATIO);
  vec4 r = texture(fluid, at + vec2(one.x, 0.0)), l = texture(fluid, at - vec2(one.x, 0.0));
  vec4 u = texture(fluid, at + vec2(0.0, one.y)), d = texture(fluid, at - vec2(0.0, one.y));
  f.z = clamp(f.z * 0.995 - (r.x - l.x + u.y - d.y) * 0.21, -1.5, 1.5);
  f.xy -= vec2(r.z - l.z, u.z - d.z) * 0.22;
  f.xy += (r.xy + l.xy + u.xy + d.xy - 4.0 * speed) * 0.06;
  float turn = (r.y - l.y - u.x + d.x) * 0.5;
  f.xy += vec2(u.x - d.x, l.y - r.y) * turn * 0.5;

  // The brush went from one point to another during this step.
  vec2 way = brush.zw - brush.xy, from = p - brush.xy;
  float far = length(from - way * clamp(dot(from, way) / max(dot(way, way), 1e-6), 0.0, 1.0)) / size;
  float touch = exp(-far * far);
  f.xy = mix(f.xy, push, touch * 0.5 * min(ink, 1.0));
  f.w += touch * ink * (0.16 + 0.29 * noise(p * 60.0 + time * 9.0));

  // The edges give mist, in tongues.
  vec2 side = p - RATIO * 0.5, rim = min(p, RATIO - p), away = normalize(side + 1e-4);
  float tongue = cloud(p * 3.2 + vec2(seed, time * 0.8));
  float gives = smoothstep(0.09, 0.0, min(rim.x, rim.y) - (tongue - 0.5) * 0.22) * edges;
  f.w += gives * 0.03;
  f.xy -= away * gives * 0.011 * (tongue + 0.4);
  // The page that appears pushes everything out.
  f.xy += away * burst * (0.35 + tongue) * smoothstep(1.1, 0.0, length(side));

  result = vec4(clamp(f.xy * 0.972, -2.5, 2.5), f.z, clamp(f.w * fade - 0.0012, 0.0, 2.2));
}`;

const SHOW = `${COMMON}
uniform sampler2D letter;
uniform vec3 place;
uniform float written, veil, hole, night, cells, glow;
const float[16] BAYER = float[16](0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
/** The colours of the hills, from the farthest one, by day and by night. */
const vec3[8] HILLS = vec3[8](
  vec3(0.918, 0.937, 0.980), vec3(0.745, 0.831, 1.0), vec3(0.420, 0.573, 1.0), vec3(0.122, 0.239, 0.941),
  vec3(0.031, 0.047, 0.122), vec3(0.102, 0.149, 0.431), vec3(0.122, 0.239, 0.941), vec3(0.498, 0.690, 1.0)
);

vec3 smooth_colour(float v) {
  int start = night > 0.5 ? 4 : 0;
  vec3 c = mix(HILLS[start], HILLS[start + 1], smoothstep(0.02, 0.32, v));
  c = mix(c, HILLS[start + 2], smoothstep(0.25, 0.62, v));
  c = mix(c, HILLS[start + 3], smoothstep(0.55, 0.98, v));
  return mix(c, night > 0.5 ? vec3(0.95, 0.975, 1.0) : vec3(0.05, 0.10, 0.55), smoothstep(0.95, 1.6, v));
}

void main() {
  vec2 one = 1.5 / grid, p = at * RATIO;
  vec4 f = texture(fluid, at);
  float right = texture(fluid, at + vec2(one.x, 0.0)).w, left = texture(fluid, at - vec2(one.x, 0.0)).w;
  float up = texture(fluid, at + vec2(0.0, one.y)).w, down = texture(fluid, at - vec2(0.0, one.y)).w;
  float light = clamp((down - up) * 0.9 + (right - left) * 0.55, -0.5, 0.5);
  float mist = f.w * (0.72 + 0.56 * cloud(p * 9.0 - f.xy * 0.25 - vec2(0.0, time * 0.4)));

  // The page appears through a torn hole, and the mist piles up around it.
  float torn = cloud(p * 3.0 + seed) * 0.62 + cloud(p * 10.0 - seed + time) * 0.2;
  float seen = smoothstep(-0.10, 0.12, hole * 1.9 - length(p - place.xy) - torn + 0.30);
  float cover = veil * (1.0 - seen);
  mist += 5.0 * seen * (1.0 - seen) * veil * (0.55 + 0.6 * torn);

  vec2 q = (p - place.xy) / place.z + 0.5;
  q.y = 1.0 - q.y;
  q += (vec2(noise(p * 9.0 + time), noise(p * 9.0 - time + 4.0)) - 0.5) * 0.05 * glow;
  vec2 mark = any(greaterThan(abs(q - 0.5), vec2(0.5))) ? vec2(0.0, 1.0) : texture(letter, q).rg;
  float is_there = mark.r * smoothstep(0.0, 0.035, written - mark.g - (noise(p * 40.0) - 0.5) * 0.02);
  float fresh = exp(-max(written - mark.g, 0.0) * 5.0);
  vec3 hot = night > 0.5 ? vec3(1.0) : vec3(0.05, 0.10, 0.55);

  if (cells > 0.5) {
    ivec2 cell = ivec2(gl_FragCoord.xy) & 3;
    float dots = (BAYER[cell.y * 4 + cell.x] + 0.5) / 16.0;
    float grain = (hash(floor(gl_FragCoord.xy) + 3.0) - 0.5) * 0.5;
    float v = clamp(mist + light * 0.35, 0.0, 1.6) * 2.4 + (dots - 0.5) * 0.55 + grain;
    int level = v > 2.5 ? 3 : v > 1.5 ? 2 : v > 0.6 ? 1 : 0;
    int start = night > 0.5 ? 4 : 0;
    vec3 c = HILLS[start + level];
    float alpha = max(step(dots, cover * 1.02), step(1.0, float(level)) * step(dots, veil));
    if (is_there > 0.5) {
      c = fresh > dots * 0.5 + 0.25 ? hot : HILLS[start + 3];
      alpha = 1.0;
    }
    result = vec4(c * alpha, alpha);
    return;
  }
  vec3 c = smooth_colour(mist + light * 0.55);
  c += night * vec3(0.05, 0.10, 0.35) * exp(-3.2 * length(p - place.xy)) * glow;
  c = mix(c, mix(night > 0.5 ? vec3(0.96, 0.98, 1.0) : HILLS[3], hot, fresh), is_there);
  float alpha = max(max(cover * 0.97, smoothstep(0.03, 0.5, mist) * min(veil * 1.2, 1.0)), is_there);
  result = vec4(c * alpha, alpha);
}`;

/** Side of the letter, in the cells of its drawing. */
const SIDE = 128;
/** The way of the brush in the letter: the stem, the two bowls, then the tail. */
const STROKE = [
  [38, 100], [38, 82], [40, 60], [43, 36], [52, 22], [67, 18], [84, 22], [95, 33], [89, 46], [72, 54],
  [56, 58], [76, 59], [98, 63], [106, 77], [99, 90], [78, 98], [52, 104], [30, 105], [8, 103],
];

/** Seconds: the brush enters, writes, leaves, is gone. Then the page opens. */
export const TIMES = { enter: 0.2, write: 0.75, leave: 1.95, gone: 2.4, open: 2.65, end: 3.75 };

const between = (start, end, time) => Math.min(Math.max((time - start) / (end - start), 0), 1);
const ease = (start, end, time) => between(start, end, time) ** 2 * (3 - 2 * between(start, end, time));

/** A smooth way through these points, as many close ones and how far each is from the start, from 0 to 1. */
function curve(points) {
  const spline = (a, b, c, d, t) =>
    b + 0.5 * t * (c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * b - a - 3 * c + d)));
  const way = points.slice(1).flatMap((next, index) => {
    const [before, here, after] = [points[Math.max(index - 1, 0)], points[index], points[index + 2] ?? next];
    return Array.from({ length: 12 }, (_, step) =>
      [0, 1].map((axis) => spline(before[axis], here[axis], next[axis], after[axis], step / 12)),
    );
  });
  way.push(points.at(-1));
  let total = 0;
  const far = way.map(([x, y], index) => (total += index && Math.hypot(x - way[index - 1][0], y - way[index - 1][1])));
  return { way, far: far.map((length) => length / total) };
}

function pointOf({ way, far }, part) {
  const next = Math.max(far.findIndex((length) => length >= part), 1);
  const rest = between(far[next - 1], far[next], part);
  return [0, 1].map((axis) => way[next - 1][axis] + (way[next][axis] - way[next - 1][axis]) * rest);
}

/** The letter, and when the brush reaches each of its cells. */
function letterMap(image) {
  const canvas = Object.assign(document.createElement("canvas"), { width: SIDE, height: SIDE });
  const pen = canvas.getContext("2d");
  pen.drawImage(image, 0, 0, SIDE, SIDE);
  const map = pen.getImageData(0, 0, SIDE, SIDE).data;
  const { way, far } = curve(STROKE);
  for (let cell = 0; cell < SIDE * SIDE; cell++) {
    let [closest, when] = [Infinity, 0];
    way.forEach(([x, y], index) => {
      const distance = (x - (cell % SIDE)) ** 2 + (y - Math.floor(cell / SIDE)) ** 2;
      if (distance < closest) [closest, when] = [distance, far[index]];
    });
    map.set([map[cell * 4 + 3], when * 235, 0, 255], cell * 4);
  }
  return new Uint8Array(map.buffer);
}

async function program(gl, fragment) {
  const one = gl.createProgram();
  for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, fragment]]) {
    const shader = gl.createShader(kind);
    gl.shaderSource(shader, text);
    gl.compileShader(shader);
    gl.attachShader(one, shader);
  }
  gl.bindAttribLocation(one, 0, "corner");
  gl.linkProgram(one);
  // The first time, the graphics card needs half a second: meanwhile the interface still answers.
  const parallel = gl.getExtension("KHR_parallel_shader_compile");
  while (parallel && !gl.isContextLost() && !gl.getProgramParameter(one, parallel.COMPLETION_STATUS_KHR)) {
    await new Promise((done) => setTimeout(done, 8));
  }
  /** Draws the whole target with these values. */
  const draw = (values) => {
    gl.useProgram(one);
    for (const [name, value] of Object.entries(values)) {
      const list = [value].flat();
      gl[`uniform${list.length}f`](gl.getUniformLocation(one, name), ...list);
    }
    gl.uniform1i(gl.getUniformLocation(one, "letter"), 1);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  return gl.getProgramParameter(one, gl.LINK_STATUS) ? draw : null;
}

function texture(gl, filter, ...content) {
  const one = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, one);
  gl.texImage2D(gl.TEXTURE_2D, 0, ...content);
  for (const name of ["MIN_FILTER", "MAG_FILTER"]) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], filter);
  for (const name of ["WRAP_S", "WRAP_T"]) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], gl.CLAMP_TO_EDGE);
  return one;
}

/** Prepares the graphics card to draw in `canvas`. Gives null when it cannot. */
export async function prepare(canvas) {
  const gl = canvas.getContext("webgl2", { antialias: false, failIfMajorPerformanceCaveat: true });
  /** Gives its memory back at once. */
  const end = () => gl?.getExtension("WEBGL_lose_context")?.loseContext();
  if (gl?.getExtension("EXT_color_buffer_float")) {
    const image = new Image();
    image.src = "art/trait-light.svg";
    const letter = image.decode().then(() => letterMap(image), () => null);
    const ready = await Promise.all([program(gl, STEP), program(gl, SHOW), letter]);
    if (ready.every(Boolean)) return { gl, step: ready[0], show: ready[1], letter: ready[2], end };
  }
  end();
  return null;
}

/**
 * The mist of a canvas that has its size, around the letter at `box`: its middle and its side, in pixels.
 * `cell` is the side of a cell, or null for a smooth mist.
 */
export function mist({ gl, step, show, letter }, box, cell, isNight) {
  const { canvas } = gl;
  const { clientWidth: width, clientHeight: height } = canvas;
  // A smooth mist does not need every pixel.
  const grid = [width, height].map((side) => Math.round(side * (cell ? 1 / cell : Math.min(1, 620 / height))));
  const sharp = Math.min(devicePixelRatio, 1.5, 1440 / height);
  [canvas.width, canvas.height] = cell ? grid : [width * sharp, height * sharp];

  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  const fluids = [0, 1].map(() => {
    const picture = texture(gl, gl.LINEAR, gl.RGBA16F, ...grid, 0, gl.RGBA, gl.HALF_FLOAT, null);
    const frame = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, picture, 0);
    return { picture, frame };
  });
  gl.activeTexture(gl.TEXTURE1);
  const filter = cell ? gl.NEAREST : gl.LINEAR;
  texture(gl, filter, gl.RGBA, SIDE, SIDE, 0, gl.RGBA, gl.UNSIGNED_BYTE, letter);
  gl.activeTexture(gl.TEXTURE0);

  const [ratio, size, x, y] = [width / height, box.side / height, box.x / height, 1 - box.y / height];
  const write = curve(STROKE.map(([a, b]) => [x + (a / SIDE - 0.5) * size, y - (b / SIDE - 0.5) * size]));
  const [first, last] = [write.way[0], write.way.at(-1)];
  const enter = curve([[ratio + 0.12, 0.62], [ratio * 0.86, 0.3], [ratio * 0.62, 0.12], [first[0] + 0.05, first[1] - 0.13], first]);
  const leave = curve([last, [last[0] - 0.16, last[1] + 0.02], [ratio * 0.14, last[1] + 0.2], [-0.15, 0.72]]);
  /** The hand is slower where it starts and where it turns. */
  const progress = (time) => {
    const part = between(TIMES.write, TIMES.leave, time);
    return part - 0.055 * Math.sin(part * Math.PI * 2);
  };
  const brush = (time) => {
    if (time < TIMES.write) return pointOf(enter, between(TIMES.enter, TIMES.write, time) ** 1.25);
    if (time < TIMES.leave) return pointOf(write, progress(time));
    return pointOf(leave, between(TIMES.leave, TIMES.gone, time) ** 0.9);
  };
  const seed = Math.random() * 50;

  return {
    time: 0,
    advance() {
      const before = brush(this.time);
      this.time += 1 / 60;
      const { time } = this;
      const after = brush(time);
      const isWriting = time > TIMES.write && time < TIMES.leave;
      const isTouching = time > TIMES.enter && time < TIMES.gone;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fluids[1].frame);
      gl.bindTexture(gl.TEXTURE_2D, fluids[0].picture);
      gl.viewport(0, 0, ...grid);
      step({
        grid, time, seed,
        brush: [...before, ...after],
        push: [0, 1].map((axis) => (after[axis] - before[axis]) * 19),
        ink: isWriting ? 0.5 : isTouching ? 0.95 : 0,
        size: isWriting ? size * 0.075 : 0.05,
        edges: ease(0, 0.6, time) * (1 - ease(TIMES.open, TIMES.open + 0.35, time)),
        burst: 0.075 * ease(TIMES.open - 0.1, TIMES.open + 0.15, time) * (1 - ease(TIMES.open + 0.3, TIMES.end, time)),
        fade: time > TIMES.open ? 0.962 : 0.98,
      });
      fluids.reverse();
    },
    /** Once the page opens, the letter is an element that goes to its place. */
    draw() {
      const { time } = this;
      const isWritten = time >= TIMES.write && time < TIMES.open;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, fluids[0].picture);
      gl.viewport(0, 0, canvas.width, canvas.height);
      show({
        grid, time, seed,
        place: [x, y, size],
        written: isWritten ? progress(time) * 0.94 + ease(TIMES.leave, TIMES.leave + 0.1, time) * 0.2 : -1,
        veil: ease(0, 0.35, time) * (1 - ease(TIMES.end - 0.3, TIMES.end, time)),
        hole: time < TIMES.open ? -1 : ease(TIMES.open, TIMES.end, time),
        glow: 1 - ease(TIMES.leave, TIMES.open, time),
        night: Number(isNight),
        cells: Number(cell !== null),
      });
    },
  };
}
