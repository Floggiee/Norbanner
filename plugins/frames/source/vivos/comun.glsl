#version 300 es
precision highp float;
uniform float T,PX,SIDE; uniform vec2 AT,M; uniform float K[16]; uniform int SS,CERO; out vec4 OUT;
#define PI 3.14159265
#define TAU 6.2831853
#define sat(x) clamp(x,0.,1.)
#define ss smoothstep
#define RANGO 1.8
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,s,-s,c);}
float h1(float n){return fract(sin(n*127.1+3.7)*43758.5453);}
float h2(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float h3(vec3 p){p=fract(p*.3183099+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n3(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);
 return mix(mix(mix(h3(i),h3(i+vec3(1,0,0)),f.x),mix(h3(i+vec3(0,1,0)),h3(i+vec3(1,1,0)),f.x),f.y),mix(mix(h3(i+vec3(0,0,1)),h3(i+vec3(1,0,1)),f.x),mix(h3(i+vec3(0,1,1)),h3(i+vec3(1,1,1)),f.x),f.y),f.z);}
float smin(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;}
float smax(float a,float b,float k){return -smin(-a,-b,k);}
float elip(vec3 p,vec3 r){float a=length(p/r),b=length(p/(r*r));return a*(a-1.)/b;}
/* Un cono de puntas redondas: de a (radio ra) a b (radio rb). */
float cono(vec3 p,vec3 a,vec3 b,float ra,float rb){vec3 v=b-a,w=p-a;float h=sat(dot(w,v)/dot(v,v));return length(w-v*h)-mix(ra,rb,h);}
float conoH(vec3 p,vec3 a,vec3 b,float ra,float rb,out float h){vec3 v=b-a,w=p-a;h=sat(dot(w,v)/dot(v,v));return length(w-v*h)-mix(ra,rb,h);}
float toro(vec3 p,float R,float r){return length(vec2(length(p.xy)-R,p.z))-r;}
/* Material del punto: color, brillo, luz propia, metal. */
struct Mat{vec3 c;float g;vec3 e;float m;};
vec3 cielo(vec3 d){float h=d.y*.5+.5;vec3 c=mix(vec3(.05,.05,.07),vec3(.55,.62,.75),h*h);c+=vec3(2.6,2.4,2.1)*ss(.72,.95,dot(d,normalize(vec3(-.5,.7,.6))));c+=vec3(.5,.7,1.1)*ss(.80,.97,dot(d,normalize(vec3(.9,-.1,.35))));return c;}
const vec3 SOL=vec3(-.46,.68,.57);
vec3 luzDe(Mat m,vec3 n,float ao,float som){
float di=sat(dot(n,SOL)),fr=pow(1.-sat(n.z),3.);vec3 rf=reflect(vec3(0,0,-1),n);
  vec3 luz=vec3(1.55,1.45,1.30)*di*mix(.25,1.,som)+mix(vec3(.16,.15,.19),vec3(.42,.48,.60),n.y*.5+.5)*ao;
  vec3 esp=cielo(rf)*mix(vec3(.045),m.c,m.m)*mix(.3,1.,ao)*(m.m>.5?1.:m.g*3.)*mix(.5,1.,som);
  vec3 borde=vec3(.55,.68,.95)*fr*(.30+.35*sat(n.y+.3)+.35*sat(n.x))*ao;
  return m.c*luz*(1.-m.m)+esp+borde*(.16+m.c)*(1.-m.m*.6)+m.e;}
/* Escamas que se montan unas sobre otras, con la punta hacia +y: x,y dentro de la escama, z su número, w el borde. */
vec4 escama(vec2 g){vec4 m=vec4(0,0,0,1);float y=floor(g.y);for(int i=CERO;i<3;i++){float f=y-float(i)+1.;float o=mod(f,2.)*.5;float x=floor(g.x+o);vec2 q=vec2(g.x+o-x-.5,g.y-f+.0);float l=length(q*vec2(1.25,.72)-vec2(0,-.05));if(l<.72&&q.y>-.9){m=vec4(q,h2(vec2(x,f)),l/.72);if(i>=0)break;}}return m;}
/* Tubo por una curva (a, tirando de b, hasta c), que cambia de grueso de ra a rc; h es por dónde va. */
float bezH(vec3 p,vec3 A,vec3 B,vec3 C,float ra,float rc,out float h){vec3 a=B-A,b=A-2.*B+C,c=a*2.,d=A-p;float kk=1./max(dot(b,b),1e-5),kx=kk*dot(a,b),ky=kk*(2.*dot(a,a)+dot(d,b))/3.,kz=kk*dot(d,a);
 float p1=ky-kx*kx,p3=p1*p1*p1,q=kx*(2.*kx*kx-3.*ky)+kz,hh=q*q+4.*p3;
 if(hh>=0.){hh=sqrt(hh);vec2 x=(vec2(hh,-hh)-q)*.5;vec2 uv=sign(x)*pow(abs(x),vec2(1./3.));h=sat(uv.x+uv.y-kx);}
 else{float z=sqrt(-p1),v=acos(clamp(q/(p1*z*2.),-1.,1.))/3.,m=cos(v),n=sin(v)*1.7320508;vec2 t=clamp(vec2(m+m,-n-m)*z-kx,0.,1.);vec3 u=d+(c+b*t.x)*t.x,w=d+(c+b*t.y)*t.y;h=dot(u,u)<dot(w,w)?t.x:t.y;}
 vec3 e=d+(c+b*h)*h;return length(e)-mix(ra,rc,h);}
float bez(vec3 p,vec3 A,vec3 B,vec3 C,float ra,float rc){float h;return bezH(p,A,B,C,ra,rc,h);}
/* Halo que se apaga del todo, sin borde, a distancia R. */
float halo(float l,float k,float R){float w=max(0.,1.-l/R);return k/(l+k)*w*w*w;}
float n1(float x,float s){float i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(h1(i+s*17.3),h1(i+1.+s*17.3),f);}
float quiebro(float x,float s){return (n1(x*3.,s)-.5)+(n1(x*8.,s+3.)-.5)*.5+(n1(x*21.,s+7.)-.5)*.25;}
/* Un rayo de a hasta b: cambia de forma varias veces por segundo. Da su luz. */
float chispazo(vec2 p,vec2 a,vec2 b,float s,float amp){vec2 e=b-a;float L=length(e)+1e-4;e/=L;vec2 q=p-a;float x=dot(q,e),t=x/L;if(t<-.15||t>1.15)return 0.;float y=dot(q,vec2(-e.y,e.x));float k=floor(T*16.);float S=s+mod(k,97.)*1.7;float am=amp*sqrt(max(0.,sin(PI*sat(t))));
 float d=abs(y-quiebro(x*1.7,S)*am);d=length(vec2(d,max(0.,max(-x,x-L))));float g=max(0.,.011/(d+.007)-.055);float d2=abs(y-quiebro(x*1.7,S+40.)*am*1.9);g+=max(0.,.004/(d2+.007)-.05)*step(0.,t)*step(t,1.)*.7;return g*(.7+.5*h1(k+s));}
/* Un rayo que corre por el aro, del ángulo u hasta u+w. */
float arcoR(vec2 p,float u,float w,float R,float s,float amp){float a=atan(p.x,p.y),t=mod(a-u,TAU)/w;if(t>1.)return 0.;float k=floor(T*14.);float y=length(p)-R;float m=sqrt(sin(PI*t));float d=abs(y-quiebro(t*w*2.2,s+mod(k,89.)*1.3)*amp*m);return max(0.,.010/(d+.006)-.06)*ss(0.,.05,t)*ss(1.,.95,t)*(.6+.6*h1(k+s*3.));}
/* Humo suave: capas giradas para que no se vea la cuadrícula del ruido. */
float humo(vec2 p,float t){mat2 m=mat2(.80,.60,-.60,.80);vec2 w=vec2(n3(vec3(p*.9,t)),n3(vec3(m*p*.9+5.,t+3.)))-.5;p=m*p+w*1.5;float s=0.,a=.5;for(int i=CERO;i<4;i++){s+=a*n3(vec3(p,t+float(i)*7.));p=m*p*2.07+3.1;a*=.5;}return s/.9375;}
