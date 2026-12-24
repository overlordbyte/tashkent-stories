// Blood, dirt, soot and sweat painted in the materials, in bind space, so they stick to skin and clothes as they move.
// blood.on = false hides the stains on everybody at once; onHurt({ character, amount, region, direction }) is for blood outside the body (combat/)
const shown = { value: 1 };
export const blood = { onHurt: null, get on() { return shown.value > 0; }, set on(v) { shown.value = v ? 1 : 0; } };

export function woundable(T, meshes) {
  const MAX = 10, u = { uW: { value: Array.from({ length: MAX }, () => new T.Vector4(0, -9, 0, 0)) }, uDirt: { value: 0 }, uSoot: { value: 0 }, uSweat: { value: 0 }, uUnit: { value: 1 }, uHat: { value: new T.Vector4(0, 0, 0, -1) }, uBlood: shown };
  const add = (list) => list.forEach((m) => [].concat(m.material).forEach((mat) => { if (mat.userData.wound) return; mat.userData.wound = true;
    mat.onBeforeCompile = (s) => { Object.assign(s.uniforms, u);
      s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vBind;uniform float uUnit;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvBind=position*uUnit;');
      s.fragmentShader = s.fragmentShader.replace('#include <common>', `#include <common>
varying vec3 vBind;uniform vec4 uW[${MAX}],uHat;uniform float uDirt,uSoot,uSweat,uBlood;float gBlood;
float h3(vec3 p){p=fract(p*.3183+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n3(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x),mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x),f.y),mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x),mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x),f.y),f.z);}`)
        .replace('#include <map_fragment>', `if(dot(vec4(vBind,1.),uHat)>0.)discard; // hidden under a cap
#include <map_fragment>
{float a=n3(vBind*22.)*.6+n3(vBind*57.)*.4,b=0.;
for(int i=0;i<${MAX};i++){if(uW[i].w<=0.)continue;vec3 d=vBind-uW[i].xyz;d.y*=d.y<0.?.62:1.15;float r=length(d)/uW[i].w;b=max(b,smoothstep(1.,.45,r+(a-.5)*1.1));}
b*=uBlood;gBlood=b;vec3 bl=mix(vec3(.16,.008,.006),vec3(.05,.003,.003),smoothstep(.4,1.,b)*a);diffuseColor.rgb=mix(diffuseColor.rgb,bl,b*.93);
float dirt=uDirt*smoothstep(.42,.72,n3(vBind*9.)*.6+n3(vBind*31.)*.4+uDirt*.18);diffuseColor.rgb=mix(diffuseColor.rgb,vec3(.17,.135,.1),dirt*.62);
diffuseColor.rgb*=1.-uSoot*(.55+.4*n3(vBind*7.));}`)
        .replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor=mix(roughnessFactor,.32,gBlood*.8);' + (mat.name === 'head' ? 'roughnessFactor*=1.-uSweat*.45;' : '')); };
    mat.customProgramCacheKey = () => 'wound' + (mat.name === 'head'); mat.needsUpdate = true; }));
  add(meshes); let next = 0; const w = Array.from({ length: MAX }, () => ({ r: 0 }));
  return { add, uniforms: u,
    mark(p, r) { const i = next++ % MAX; u.uW.value[i].set(p.x, p.y, p.z, r * 0.35); w[i].r = r; },
    // fresh wounds spread for a few seconds; healing makes them shrink
    step(dt, heal) { for (let i = 0; i < MAX; i++) { if (!w[i].r) continue; w[i].r = Math.max(0, w[i].r - heal * dt); const v = u.uW.value[i]; v.w += (w[i].r - v.w) * Math.min(1, dt * 0.7); if (!w[i].r) v.w = 0; } },
    clear() { u.uW.value.forEach((v, i) => { v.w = 0; w[i].r = 0; }); u.uDirt.value = u.uSoot.value = u.uSweat.value = 0; } };
}
