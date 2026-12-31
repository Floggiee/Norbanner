#version 300 es
precision highp float;
uniform highp sampler2D NZ; uniform float T,PX; uniform vec2 AT; uniform float SIDE; out vec4 OUT;
#define PI 3.14159265
#define TAU 6.2831853
#define sat(x) clamp(x,0.,1.)
#define ss smoothstep
vec3 C=vec3(0); float A=0.;
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,s,-s,c);}
float h1(float n){return fract(sin(n*127.1+3.7)*43758.5453);}
float h2(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
vec2 h22(vec2 p){float n=h2(p);return vec2(n,h2(p+n+7.1));}
float h3(vec3 p){p=fract(p*.3183099+.1);p*=17.;return fract(p.x*p.y*p.z*(p.x+p.y+p.z));}
float n3(vec3 x){vec3 i=floor(x),f=fract(x);f=f*f*(3.-2.*f);vec2 u=i.xy+vec2(37.,239.)*i.z+f.xy;vec2 r=textureLod(NZ,(u+.5)/256.,0.).xy;return mix(r.x,r.y,f.z);}
float fbm(vec3 p){float s=0.,a=.5;for(int i=0;i<5;i++){s+=a*n3(p);p=p*2.03+vec3(1.7,9.2,3.1);a*=.5;}return s;}
float fb3(vec3 p){float s=0.,a=.55;for(int i=0;i<3;i++){s+=a*n3(p);p=p*2.1+vec3(1.7,9.2,3.1);a*=.5;}return s;}
float smin(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;}
float smax(float a,float b,float k){return -smin(-a,-b,k);}
float seg(vec2 p,vec2 a,vec2 b){vec2 q=p-a,d=b-a;return length(q-d*sat(dot(q,d)/dot(d,d)));}
void over(vec3 c,float a){a=sat(a);C=C*(1.-a)+c*a;A=A+(1.-A)*a;}
void glow(vec3 e){float k=1.-exp(-max(e.r,max(e.g,e.b))*1.1);C+=e*(1.-.35*A);A+=(1.-A)*k;}
/* un estudio con luces blandas y una que se mueve */
vec3 env(vec3 d){float t=T*.5;
 vec3 c=mix(vec3(.012,.014,.02),vec3(.20,.22,.27),ss(-.7,1.,d.y));
 c+=vec3(1.9,1.85,1.75)*ss(.45,.75,d.y)*ss(.95,.25,abs(d.x+.15));
 c+=vec3(.9,1.,1.2)*ss(.16,.03,abs(d.x-.72))*ss(-.8,.1,d.y);
 c+=vec3(1.1,.8,.55)*ss(.12,.02,abs(d.x+.82))*ss(-.9,-.1,d.y)*.7;
 c+=vec3(.25,.22,.2)*ss(-.55,-.8,d.y);
 vec3 L=normalize(vec3(sin(t)*1.1,.55+.35*cos(t*.8),.55));
 return c+vec3(1.,.96,.9)*(5.*pow(max(dot(d,L),0.),90.)+.7*pow(max(dot(d,L),0.),9.));}
vec3 refl(vec3 n){return reflect(vec3(0,0,-1),n);}
float fres(vec3 n){return pow(1.-sat(n.z),5.);}
vec3 metal(vec3 n,vec3 f0,float ao){vec3 r=refl(n);vec3 e=env(r);return e*mix(f0,vec3(1),fres(n)*.7)*ao;}
/* Todo es un aro perfecto: r es la distancia al centro, u la dirección, a el ángulo. */
float r,a;vec2 u;
float ed(float R,float w){return min(sat((w-abs(r-R))/PX+.5),min(1.,2.*w/PX));}
/* aro de sección redonda: x va de -1 a 1 a lo ancho */
vec3 tor(float R,float w,out float x){x=clamp((r-R)/w,-1.,1.);return normalize(vec3(u*x,sqrt(max(1.-x*x,0.))+.06));}
/* una línea nunca baja de un píxel de pantalla */
float fi(float w){return max(w,PX);}
void hilo(float R,float w,vec3 f0){w=fi(w);float x=clamp((r-R)/w,-1.,1.)*sat(w/PX-.6);float l=.30+.42*sat(dot(u,normalize(vec2(-.45,.9)))*.5+.5)+.45*pow(abs(cos(a-.9-T*.25)),14.);over(f0*l*(1.-.45*x*x),ed(R,w));}
/* metal torneado: la luz se abre en abanicos que giran */
float abanico(float t){return .16+1.25*pow(abs(cos(a-t)),16.)+.55*pow(abs(cos(a+1.15-t*.6)),34.)+.32*pow(abs(cos(a-.7+t*.35)),10.);}
/* brillo del vidrio que cubre un tubo */
void vidrio(float R,float w,float k){float x;vec3 n=tor(R,w,x);float e=ed(R,w);float up=dot(u,normalize(vec2(-.45,.9)));
 float h=ss(.17,.0,abs(x-(up>0.?.46:-.46)))*pow(sat(abs(up)),2.5)*(up>0.?1.:.38);glow(vec3(1.05,1.08,1.15)*h*k*e);
 glow(vec3(.75,.85,1.)*pow(abs(x),7.)*(.16+.30*sat(up*.5+.5))*k*e);}
float dan(float x,float y){return mod(x-y+PI,TAU)-PI;}
vec3 tm(vec3 x){float m=max(x.r,max(x.g,x.b));float k=m>.8?(.8+1.1*(1.-exp(-(m-.8)*.55)))/m:1.;x=mix(x*k,x,.12);x=(x*(2.51*x+.03))/(x*(2.43*x+.59)+.14);return pow(sat(x),vec3(1./2.2));}
/* en pequeño los filos se apagan para no tapar el dibujo */
float chico(){return ss(.012,.024,PX);}
void filo(float R,float w,vec3 f){vec3 c0=C;float a0=A;hilo(R,w,f);float k=1.-.62*chico();C=mix(c0,C,k);A=mix(a0,A,k);}
//BODY
void main(){vec2 p=((gl_FragCoord.xy-AT)/SIDE-.5)*3.;r=length(p);u=p/max(r,1e-4);a=atan(p.y,p.x);
 over(vec3(0),.42*ss(.86,1.,r)*step(r,1.004));frame(p);float e=ss(1.48,1.36,r);vec3 c=tm(C/max(A,1e-3));float al=sat(A)*e;OUT=vec4(c*al,al);}
