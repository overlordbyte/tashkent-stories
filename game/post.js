// Final picture: contact shadows (ambient occlusion), glow, haze towards the sun, film tone curve. level 0 draws straight to the screen.
export function createPost({ THREE, renderer, level, uni }) {
  if (!level) return { target: null, render: (s, c) => renderer.render(s, c), lite() {}, smooth() {}, size() {}, rush() {}, warm() {}, dispose() {} };
  const cam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1), tri = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3)).setAttribute('uv', new THREE.Float32BufferAttribute([0, 0, 2, 0, 0, 2], 2))); tri.frustumCulled = false;
  const HDR = { type: THREE.HalfFloatType, depthBuffer: false }, main = new THREE.WebGLRenderTarget(1, 1, { type: THREE.HalfFloatType, samples: 4, stencilBuffer: true, resolveStencilBuffer: false }); main.depthTexture = new THREE.DepthTexture(1, 1, THREE.UnsignedInt248Type); main.depthTexture.format = THREE.DepthStencilFormat;
  const ao = [0, 1].map(() => new THREE.WebGLRenderTarget(1, 1, { ...HDR, type: THREE.UnsignedByteType })), mips = Array.from({ length: level > 1 ? 5 : 4 }, () => new THREE.WebGLRenderTarget(1, 1, HDR));
  const v = 'varying vec2 vUv; void main(){ vUv = uv; gl_Position = vec4(position.xy, 0., 1.); }';
  const mk = (u, f, o) => new THREE.ShaderMaterial({ uniforms: u, vertexShader: v, fragmentShader: 'varying vec2 vUv;\n' + f, depthTest: false, depthWrite: false, ...o }), U = (o) => Object.fromEntries(Object.entries(o).map(([k, x]) => [k, { value: x }]));
  const P = { inv: { value: new THREE.Matrix4() }, proj: { value: new THREE.Matrix4() }, camW: { value: new THREE.Matrix4() } };
  const POS = 'uniform sampler2D dep; uniform mat4 inv; vec3 pos(vec2 u){ vec4 p = inv * vec4(vec3(u, texture2D(dep, u).r) * 2. - 1., 1.); return p.xyz / p.w; }';
  const mAO = mk({ dep: { value: main.depthTexture }, px: { value: new THREE.Vector2() }, ...P }, `${POS} uniform vec2 px; uniform mat4 proj;
    void main(){ if (texture2D(dep, vUv).r > .99999) { gl_FragColor = vec4(1.); return; } vec3 p = pos(vUv), l = pos(vUv - vec2(px.x, 0.)), r = pos(vUv + vec2(px.x, 0.)), d = pos(vUv - vec2(0., px.y)), t = pos(vUv + vec2(0., px.y));
      vec3 dx = abs(l.z - p.z) < abs(r.z - p.z) ? p - l : r - p, dy = abs(d.z - p.z) < abs(t.z - p.z) ? p - d : t - p, n = normalize(cross(dx, dy)); float s = 0., rot = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))) * 6.2832, R = clamp(-p.z * .035, .55, 3.5), k = proj[1][1] * .5 / -p.z;
      const int N = ${level > 1 ? 14 : 8}; for (int i = 0; i < N; i++) { float a = rot + float(i) * 2.39996, q = sqrt((float(i) + .5) / float(N)) * R; vec2 o = vec2(cos(a) * px.y / px.x, sin(a)) * vec2(px.x / px.y * px.x / px.x, 1.) * q * k; o.x = cos(a) * q * k * px.x / px.y; vec3 e = pos(vUv + o) - p; float dd = dot(e, e); s += max(0., dot(n, e) - .03 - .0012 * -p.z) / (dd + .08) * smoothstep(R * R * 1.6, 0., dd) * R; }
      gl_FragColor = vec4(vec3(clamp(1. - s * 1.25 / float(N), 0., 1.)), 1.); }`);
  const mBlur = mk({ tex: { value: null }, dep: { value: main.depthTexture }, dir: { value: new THREE.Vector2() }, ...P }, `${POS} uniform sampler2D tex; uniform vec2 dir; void main(){ float z = pos(vUv).z, s = 0., w = 0.; for (int i = -3; i <= 3; i++) { vec2 u = vUv + dir * float(i); float k = exp(-float(i * i) * .16) * exp(-abs(pos(u).z - z) * 6. / (1. + abs(z) * .12)); s += texture2D(tex, u).r * k; w += k; } gl_FragColor = vec4(vec3(s / w), 1.); }`);
  const mDown = mk(U({ tex: null, px: new THREE.Vector2(), first: 0 }), `uniform sampler2D tex; uniform vec2 px; uniform float first; vec3 t(vec2 o){ vec3 c = min(texture2D(tex, vUv + o * px).rgb, vec3(24.)); return first > .5 ? c * smoothstep(.9, 2.2, max(c.r, max(c.g, c.b))) : c; } void main(){ gl_FragColor = vec4((t(vec2(-1.)) + t(vec2(1., -1.)) + t(vec2(-1., 1.)) + t(vec2(1.))) * .19 + t(vec2(0.)) * .24, 1.); }`);
  const mUp = mk(U({ tex: null, px: new THREE.Vector2() }), 'uniform sampler2D tex; uniform vec2 px; void main(){ vec3 c = vec3(0.); for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) c += texture2D(tex, vUv + vec2(i, j) * px * 1.2).rgb * (i == 0 ? 2. : 1.) * (j == 0 ? 2. : 1.); gl_FragColor = vec4(c / 16. * .75, 1.); }', { blending: THREE.AdditiveBlending, transparent: true });
  const mEnd = mk({ tex: { value: main.texture }, aoT: { value: ao[0].texture }, glow: { value: mips[0].texture }, dep: { value: main.depthTexture }, px: { value: new THREE.Vector2() }, sunDir: uni.sunDir, sunCol: uni.sunCol, night: uni.night, time: uni.time, wet: uni.wet, rush: { value: 0 }, ...P }, `${POS} uniform sampler2D tex, aoT, glow; uniform vec2 px; uniform mat4 camW, proj; uniform float wet, rush; uniform vec3 sunDir, sunCol; uniform float night, time;
    // what a wet street shows: the picture above it, found by following the mirrored ray over the screen
    
#ifdef WET
    float at0(vec2 u){ vec4 p = inv * vec4(vec3(u, textureLod(dep, u, 0.).r) * 2. - 1., 1.); return p.z / p.w; }
    vec3 mirror(vec3 p, vec3 up, float k, vec3 c){ vec3 v = normalize(p), n = normalize(up ), r = reflect(v, n); if (r.z > .55) return c; float jit = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(.06711056, .00583715)))), t = .4 + jit * .12, a = 0., f = .05 + .95 * pow(1. - max(dot(-v, n), 0.), 4.); vec2 u;
      for (int i = 0; i < ${level > 1 ? 20 : 13}; i++) { vec3 q = p + r * t; if (q.z > -.3) break; vec4 s = proj * vec4(q, 1.); u = s.xy / s.w * .5 + .5; if (u.x < 0. || u.x > 1. || u.y > 1. || u.y < 0.) break; float d = at0(u) - q.z;
        if (d > 0.) { float lo = a, hi = t; for (int j = 0; j < 4; j++) { float m = (lo + hi) * .5; q = p + r * m; s = proj * vec4(q, 1.); vec2 w = s.xy / s.w * .5 + .5; float e = at0(w) - q.z; if (e > 0.) { hi = m; u = w; d = e; } else lo = m; }
          if (d > .7 + hi * .12) { a = t; t *= ${level > 1 ? '1.3' : '1.46'}; continue; } // passed behind something
          vec2 e = smoothstep(vec2(0.), vec2(.12), u); float g = 1.5 + hi * .25; vec3 hit = vec3(0.); for (int j = -3; j <= 3; j++) hit += min(textureLod(tex, u + vec2(float((j + 6) % 3 - 1) * px.x, float(j) * px.y * g), 0.).rgb, vec3(6.)); // long and soft, like on real water
          return mix(c, hit / 7., clamp(k * f * 1.5, 0., .85) * e.x * smoothstep(0., .12, 1. - u.x) * smoothstep(0., .1, 1. - u.y)); }
        a = t; t *= ${level > 1 ? '1.3' : '1.46'}; } return c; }
#endif
    void main(){ float raw = texture2D(dep, vUv).r; vec3 p = pos(vUv); vec4 c4 = texture2D(tex, vUv); vec3 c = c4.rgb;
      if (rush > .01) { vec2 dir = (vUv - vec2(.5, .52)); float a = rush * smoothstep(.12, .75, length(dir)) * smoothstep(3., 9., -p.z); if (a > .004) for (int i = 1; i < 6; i++) { vec2 u = vUv - dir * a * float(i) * .022; c += textureLod(tex, u, 0.).rgb; } else c *= 6.; c /= 6.; } // speed smears the edges of the view
      
#ifdef WET
      if (wet > .01 && raw < .99999 && c4.a < .97) c = mirror(p, normalize((vec4(0., 1., 0., 0.) * camW).xyz), 1. - c4.a, c);
#endif
       float d = length(p), a = texture2D(aoT, vUv).r; a = mix(a, 1., smoothstep(180., 420., d)); c *= mix(vec3(1.), mix(vec3(.30, .28, .30), vec3(1.), a), raw > .99999 ? 0. : 1.);
      vec3 w = normalize((camW * vec4(p, 0.)).xyz); float m = max(dot(w, sunDir), 0.); c += sunCol * (pow(m, 5.) * .035 + pow(m, 24.) * .05) * (1. - exp(-min(d, 2500.) / 900.)) * (1. - night) * step(raw, .99999);
      c += texture2D(glow, vUv).rgb * mix(.11, .27, night);
      gl_FragColor = vec4(max(c, 0.), 1.);
      #include <tonemapping_fragment>
      #include <colorspace_fragment>
      vec3 o = gl_FragColor.rgb; float l = dot(o, vec3(.299, .587, .114)); o = mix(vec3(l), o, 1.1); o = mix(o, o * o * (3. - 2. * o), .4); o *= mix(vec3(.985, 1., 1.015), vec3(1.012, 1., .985), smoothstep(.1, .7, l)); // nearly neutral, like a camera in daylight
      vec2 q = vUv - .5; o *= 1. - dot(q, q) * .46; o += (fract(sin(dot(gl_FragCoord.xy + fract(time) * 60., vec2(12.9898, 78.233))) * 43758.5453) - .5) * .014; gl_FragColor.rgb = o; }`, { toneMapped: true, defines: { WET: 1 } });
  const mDry = mk(mEnd.uniforms, mEnd.fragmentShader.replace('varying vec2 vUv;\n', ''), { toneMapped: true }); // the mirror of a wet street costs half of the picture's time, even behind an `if`: a dry street gets a shader without it
  const pass = (m, t) => { tri.material = m; renderer.setRenderTarget(t); renderer.render(tri, cam); };
  let lite = false, white = false; const old = new THREE.Color();
  return {
    target: main,
    /** 0..1: how much speed blurs the edges */
    rush(v) { mEnd.uniforms.rush.value = v; },
    lite(on) { lite = on; white = false; }, // without contact shadows
    /** how many samples smooth the edges: four of them are the largest thing the game keeps in the card's memory */
    smooth(n) { if (main.samples !== n) { main.samples = n; main.dispose(); } },
    size(w, h, r) { white = false; const W = Math.max(2, Math.floor(w * r)), H = Math.max(2, Math.floor(h * r)); main.setSize(W, H); for (const t of ao) t.setSize(W >> 1, H >> 1); mips.forEach((t, i) => t.setSize(Math.max(2, W >> (i + 1)), Math.max(2, H >> (i + 1)))); mAO.uniforms.px.value.set(1 / W, 1 / H); mEnd.uniforms.px.value.set(1 / W, 1 / H); },
    render(scene, c) {
      const au = renderer.shadowMap.autoUpdate; renderer.setRenderTarget(main); renderer.render(scene, c); P.inv.value.copy(c.projectionMatrixInverse); P.proj.value.copy(c.projectionMatrix); P.camW.value.copy(c.matrixWorld);
      if (lite) { if (!white) { white = true; const a = renderer.getClearAlpha(); renderer.getClearColor(old); renderer.setClearColor('#fff', 1); renderer.setRenderTarget(ao[0]); renderer.clear(); renderer.setClearColor(old, a); } } else { pass(mAO, ao[0]); mBlur.uniforms.tex.value = ao[0].texture; mBlur.uniforms.dir.value.set(1 / ao[0].width, 0); pass(mBlur, ao[1]); mBlur.uniforms.tex.value = ao[1].texture; mBlur.uniforms.dir.value.set(0, 1 / ao[0].height); pass(mBlur, ao[0]); }
      let src = main; mips.forEach((t, i) => { mDown.uniforms.tex.value = src.texture; mDown.uniforms.px.value.set(1 / src.width, 1 / src.height); mDown.uniforms.first.value = i ? 0 : 1; pass(mDown, t); src = t; });
      const ac = renderer.autoClear; renderer.autoClear = false; for (let i = mips.length - 1; i > 0; i--) { mUp.uniforms.tex.value = mips[i].texture; mUp.uniforms.px.value.set(1 / mips[i].width, 1 / mips[i].height); pass(mUp, mips[i - 1]); } renderer.autoClear = ac;
      pass(uni.wet.value > 0.01 ? mEnd : mDry, null); renderer.shadowMap.autoUpdate = au;
    },
    /** both final shaders are made during loading, or the first rain would stop the game */
    warm() { const t = renderer.getRenderTarget(); renderer.setRenderTarget(null); for (const m of [mEnd, mDry]) { tri.material = m; renderer.compile(tri, cam); } renderer.setRenderTarget(t); },
    dispose() { main.dispose(); for (const t of [...ao, ...mips]) t.dispose(); for (const m of [mAO, mBlur, mDown, mUp, mEnd, mDry]) m.dispose(); tri.geometry.dispose(); },
  };
}
