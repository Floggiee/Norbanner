/* Dibuja un personaje (GLSL) en un lienzo; cada uno lleva su propia vida en mueve(). */
const Motor=(()=>{const cv=document.createElement('canvas');const g=cv.getContext('webgl2',{premultipliedAlpha:true,antialias:false,preserveDrawingBuffer:true});const hecho={},err={};
const VS='#version 300 es\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}';
const sh=(t,s)=>{const o=g.createShader(t);g.shaderSource(o,s);g.compileShader(o);return o};
const start=f=>{if(hecho[f.id])return hecho[f.id];const p=g.createProgram(),s=sh(g.FRAGMENT_SHADER,COMUN+f.glsl+FIN);g.attachShader(p,sh(g.VERTEX_SHADER,VS));g.attachShader(p,s);g.linkProgram(p);return hecho[f.id]={p,s}};
const par=g&&g.getExtension('KHR_parallel_shader_compile');let espera=false;
const ready=f=>{const o=start(f);if(o.u)return o;if(err[f.id])return null;if(espera&&par&&!g.getProgramParameter(o.p,par.COMPLETION_STATUS_KHR))return null;if(!g.getProgramParameter(o.p,g.LINK_STATUS)){err[f.id]=g.getShaderInfoLog(o.s)||g.getProgramInfoLog(o.p)||'?';return null}o.u=n=>o[n]??(o[n]=g.getUniformLocation(o.p,n));return o};
return{ok:!!g,err,ready,fondo(){espera=true},render(f,size,s){const o=ready(f);if(!o)return null;if(cv.width<size||cv.height<size)cv.width=cv.height=size;g.viewport(0,cv.height-size,size,size);g.enable(g.SCISSOR_TEST);g.scissor(0,cv.height-size,size,size);g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT);g.useProgram(o.p);
 g.uniform1f(o.u('T'),f.t);g.uniform1f(o.u('PX'),2*1.8/size);g.uniform1f(o.u('SIDE'),size);g.uniform2f(o.u('AT'),0,cv.height-size);g.uniform2f(o.u('M'),f.m[0],f.m[1]);g.uniform1fv(o.u('K'),f.K);g.uniform1i(o.u('SS'),s);g.drawArrays(g.TRIANGLES,0,3);return cv}}})();
const pinta=(x,f,s,o)=>{x.setTransform(1,0,0,1,0,0);x.clearRect(0,0,s,s);x.save();x.translate(s/2,s/2);x.scale(s/3.6,s/3.6);if(f&&f.foto)f.foto(x);x.beginPath();x.arc(0,0,.995,0,7);x.clip();o.pic(x);x.restore();if(f){const g=Motor.render(f,s,o.ss);if(g)x.drawImage(g,0,0,s,s,0,0,s,s)}};
const suave=(a,b,v,d)=>a+(b-a)*(1-Math.exp(-v*d)),paso=(a,b,x)=>{x=Math.min(1,Math.max(0,(x-a)/(b-a)));return x*x*(3-2*x)},mix=(a,b,t)=>a+(b-a)*t;
